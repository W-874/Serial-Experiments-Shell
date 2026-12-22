//! Deterministic test scenes. Only compositor-owned space uses a neutral matte.
//! No reference image, wallpaper or screen capture enters the renderer.
use crate::{
    backend::{
        Mock,
        compositor::{Compositor, MockDesktop},
    },
    config::{Color, Config, Module, Module::*},
    layout::Layout,
    render::{Renderer, Scene},
    ui::{Key, Shell},
};
use chrono::{NaiveDate, NaiveDateTime};
use std::{path::Path, time::Instant};
use tiny_skia::{Pixmap, PixmapPaint, Transform};

pub const SCENES: &[&str] = &[
    "bar",
    "hub",
    "control-center",
    "collected",
    "network",
    "bluetooth",
    "audio",
    "brightness",
    "battery",
    "power",
    "nearby",
    "nearby-select",
    "nearby-timeout",
    "nearby-invalid",
    "network-focus",
    "long-ssid",
    "no-media",
    "no-notifications",
    "no-battery",
    "network-off",
    "bluetooth-off",
    "power-confirm",
    "six-weeks",
];
const MATTE: Color = Color(0x232f49);

pub fn time() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, 21)
        .unwrap()
        .and_hms_opt(2, 41, 0)
        .unwrap()
}

// Only an explicitly requested offline preview may read a project fixture.
// The installed daemon never looks in the current working directory.
fn nearby_preview(cfg: &mut Config) -> Result<(), String> {
    let ext = &mut cfg.extensions.nearby;
    ext.enable = true;
    if ext.initial.is_empty() {
        let path = ext
            .snapshot
            .clone()
            .unwrap_or_else(|| "fixtures/nearby.json".into());
        ext.read_snapshot(&path).map_err(|e| {
            format!("{e}. Run at the project root or set extensions.nearby.snapshot in --config")
        })?;
    }
    Ok(())
}

pub fn sample(name: &str, mut cfg: Config) -> Result<(Shell, Option<Module>), String> {
    // Offline fixtures opt into the optional panels they demonstrate.
    // An explicit user choice always wins, even when rendering a fixture.
    cfg.modules.entry(Notifications).or_insert(true);
    cfg.modules.entry(PowerProfiles).or_insert(true);
    let mut mock = Mock::default();
    let mut date = time();
    let panel = match name {
        "bar" => None,
        "no-media" => {
            mock.0.media.track = None;
            Some(Clock)
        }
        "no-notifications" => {
            mock.0.notices.items.clear();
            Some(Clock)
        }
        "no-battery" => {
            mock.0.battery = Default::default();
            mock.report(
                crate::backend::Provider::Battery,
                crate::backend::Status::Unsupported,
                crate::backend::Feedback::Idle,
            );
            None
        }
        "six-weeks" => {
            date = NaiveDate::from_ymd_opt(2026, 11, 1)
                .unwrap()
                .and_hms_opt(2, 41, 0)
                .unwrap();
            Some(Clock)
        }
        "network-off" => {
            mock.0.wifi.wifi_on = false;
            mock.0.wifi.connected = None;
            mock.0.wifi.online = false;
            Some(Network)
        }
        "bluetooth-off" => {
            mock.0.bluetooth.bluetooth_on = false;
            for d in &mut mock.0.bluetooth.devices {
                d.connected = false;
            }
            Some(Bluetooth)
        }
        "long-ssid" => {
            mock.0.wifi.networks[0].name = "串行实验 · serial port 874 · 很长的家庭网络名称".into();
            Some(Network)
        }
        "collected" => {
            cfg.bar
                .right
                .retain(|m| !matches!(m, Bluetooth | Brightness));
            Some(Controls)
        }
        "nearby" | "nearby-select" | "nearby-invalid" | "nearby-timeout" => {
            nearby_preview(&mut cfg)?;
            Some(Nearby)
        }
        "network-focus" => Some(Network),
        "power-confirm" => Some(Power),
        _ => Some(Module::from_panel(name).ok_or_else(|| format!("unknown scene: {name}"))?),
    };
    Ok((Shell::new(cfg, mock, date), panel))
}

fn scenario(shell: &mut Shell, layout: &Layout, output: &str, w: i32, h: i32, name: &str) {
    let now = Instant::now();
    let Some(frame) = shell.panel_frame(layout, w, h, None) else {
        return;
    };
    match name {
        "network-focus" => {
            for _ in 0..4 {
                shell.key(&frame, Key::Next, now);
            }
        }
        "nearby-select" | "nearby-timeout" => {
            shell.key(&frame, Key::Next, now);
            shell.key(&frame, Key::Next, now);
            shell.key(&frame, Key::Enter, now);
            if name == "nearby-timeout" {
                shell.expire(now + ses_components::TIMEOUT);
            }
        }
        "nearby-invalid" => {
            if let Some(session) = &mut shell.nearby {
                let _ = session.receive(session.generation(), b"bad");
            }
        }
        "power-confirm" => {
            if let Some(target) = frame.targets.last() {
                shell.activate(output, target.action.clone(), None, now);
            }
        }
        _ => {}
    }
}

pub fn scene(name: &str, cfg: Config, w: i32, h: i32, output: &str) -> Result<Scene, String> {
    if !(160..=16384).contains(&w) || !(80..=8192).contains(&h) {
        return Err("invalid logical output size".into());
    }
    let (mut shell, panel) = sample(name, cfg)?;
    let desktop = MockDesktop::default().desktop(output);
    let layout = shell.layout(output, w, &desktop);
    let mut result = Scene::new(w, h, MATTE);
    if let Some(module) = panel {
        if !shell.open(output, module, false) {
            return Err(format!("{} disabled or unavailable", module.id()));
        }
        scenario(&mut shell, &layout, output, w, h, name);
    }
    if let Some(frame) = shell.panel_frame(&layout, w, h, None) {
        let r = layout.panel_rect(panel.unwrap(), w, (frame.scene.w, frame.scene.h));
        result.append(&frame.scene, r.x, r.y);
    }
    // Clip scrolled content at the panel's top edge just like the two
    // independent Wayland surfaces. The Bar is opaque across the whole width.
    if layout.height > 0 {
        let bar = shell.bar(output, w, &desktop, &layout, None);
        result.append(&bar.scene, 0, 0);
    }
    Ok(result)
}

fn save(image: &Pixmap, path: &Path) -> Result<(), String> {
    image
        .save_png(path)
        .map_err(|e| format!("{}: {e}", path.display()))
}

pub struct Options {
    pub w: i32,
    pub h: i32,
    pub scale: f32,
    pub output: String,
    pub icons: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            w: 1366,
            h: 768,
            scale: 1.,
            output: "eDP-1".into(),
            icons: true,
        }
    }
}

pub fn render(name: &str, cfg: &Config, opt: &Options, dest: &Path) -> Result<(), String> {
    let mut renderer = Renderer::new(&cfg.theme, opt.icons)?;
    if name == "review" || name == "all" {
        std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
        if name == "review" {
            return review(&mut renderer, cfg, dest);
        }
        for &name in SCENES {
            let frame = scene(name, cfg.clone(), opt.w, opt.h, &opt.output)?;
            save(
                &renderer.draw(&frame, opt.scale)?,
                &dest.join(format!("{name}.png")),
            )?;
        }
        return Ok(());
    }
    let frame = scene(name, cfg.clone(), opt.w, opt.h, &opt.output)?;
    save(&renderer.draw(&frame, opt.scale)?, dest)
}

/// Recreate the six handoff page viewports, including 1.5× export and gutters.
/// Crop complete frames rather than maintaining a separate panel renderer.
fn review(renderer: &mut Renderer, cfg: &Config, dir: &Path) -> Result<(), String> {
    type Page<'a> = (u32, u32, &'a [(&'a str, i32)]);
    let pages: &[Page<'_>] = &[
        (2049, 1152, &[("hub", 0)]),
        (1140, 519, &[("hub", 0)]),
        (
            615,
            956,
            &[("control-center", 0), ("collected", 210), ("network", 548)],
        ),
        (615, 882, &[("bluetooth", 0), ("audio", 438)]),
        (
            615,
            873,
            &[("brightness", 0), ("battery", 264), ("power", 645)],
        ),
        (2049, 1152, &[("network", 0)]),
    ];
    for (index, &(w, h, samples)) in pages.iter().enumerate() {
        let mut page = Pixmap::new(w, h).unwrap();
        for &(name, y) in samples {
            let scene = scene(name, cfg.clone(), 1366, 768, "eDP-1")?;
            let frame = renderer.draw(&scene, 1.5)?;
            let x = if index == 1 { -455 } else { w as i32 - 2049 };
            page.draw_pixmap(
                x,
                y,
                frame.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
            if y > 0 {
                for pixel in page.data_mut()
                    [((y - 30) as u32 * w * 4) as usize..(y as u32 * w * 4) as usize]
                    .as_chunks_mut::<4>()
                    .0
                {
                    pixel.copy_from_slice(&[17, 21, 38, 255]);
                }
            }
        }
        save(&page, &dir.join(format!("ses-04-{:02}.png", index + 1)))?;
    }
    Ok(())
}
