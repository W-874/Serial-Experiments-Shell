//! All external inputs are test-local. No fonts, covers or snapshots are installed.
use ses::{
    backend::{
        Mock,
        compositor::{Compositor, MockDesktop},
    },
    config::{Config, Module},
    preview,
    render::load_cover,
    ui::Shell,
};
use std::{fs, path::PathBuf, time::Instant};
use tiny_skia::Pixmap;

struct Temp(PathBuf);
impl Temp {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("ses-{name}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn config(&self, text: &str) -> Result<Config, String> {
        let file = self.0.join("ses.toml");
        fs::write(&file, text).unwrap();
        Config::load(&file, false)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn declared_snapshot_is_relative_to_config_and_reloading_revokes_old_actions() {
    let dir = Temp::new("external-snapshot");
    assert!(
        dir.config("[extensions.nearby]\nenable=true")
            .unwrap_err()
            .contains("snapshot")
    );
    let config = "[extensions.nearby]\nenable=true\nsnapshot='data.json'";
    let file = dir.0.join("data.json");
    assert!(dir.config(config).is_err());
    fs::write(&file, b"{}").unwrap();
    assert!(
        dir.config(config)
            .unwrap_err()
            .contains("invalid nearby snapshot")
    );
    fs::write(&file, vec![b' '; ses_components::MAX_FRAME + 1]).unwrap();
    assert!(dir.config(config).is_err());
    let sample = fs::read_to_string("fixtures/nearby.json").unwrap();
    fs::write(&file, &sample).unwrap();
    let mut shell = Shell::new(
        dir.config(config).unwrap(),
        Mock::default(),
        preview::time(),
    );
    let screen = "screen";
    let desktop = MockDesktop::default().desktop(screen);
    let layout = shell.layout(screen, 1366, &desktop);
    let panel = |s: &Shell| s.panel_frame(&layout, 1366, 768, None).unwrap();
    assert!(shell.open(screen, Module::Nearby, false));
    let stale = panel(&shell).targets[1].action.clone();
    fs::write(&file, sample.replace("Xiaomi 15", "测试手机")).unwrap();
    shell.reload(dir.config(config).unwrap());
    assert!(shell.open(screen, Module::Nearby, false));
    let new = panel(&shell);
    assert!(new.targets[1].name.contains("测试手机"));
    assert_ne!(stale, new.targets[1].action);
    shell.activate(screen, stale, None, Instant::now());
    assert!(shell.nearby.as_ref().unwrap().pending().is_none());
    shell.activate(screen, new.targets[1].action.clone(), None, Instant::now());
    assert!(shell.nearby.as_ref().unwrap().pending().is_some());
}

#[test]
fn cover_is_optional_local_bounded_and_ignored_when_media_is_disabled() {
    let dir = Temp::new("optional-cover");
    let path = dir.0.join("local.png");
    let source = "[theme]\nmediaCover='local.png'";
    let cfg = dir.config(source).unwrap();
    assert_eq!(cfg.theme.media_cover.as_ref(), Some(&path));
    assert!(load_cover(&cfg.theme).is_err());
    fs::write(&path, b"not a PNG").unwrap();
    assert!(load_cover(&cfg.theme).is_err());
    let mut pixels = Pixmap::new(4, 2).unwrap();
    pixels.fill(tiny_skia::Color::from_rgba8(24, 36, 52, 255));
    pixels.save_png(&path).unwrap();
    assert!(load_cover(&cfg.theme).unwrap().as_ref() == Some(&pixels));
    let mut large = pixels.encode_png().unwrap();
    large[16..20].copy_from_slice(&2049u32.to_be_bytes());
    fs::write(&path, large).unwrap();
    assert!(load_cover(&cfg.theme).unwrap_err().contains("2048"));
    let cfg = dir
        .config(&format!("{source}\n[modules]\nmedia=false"))
        .unwrap();
    assert!(load_cover(&cfg.theme).unwrap().is_none());
    let cfg = dir.config("").unwrap();
    assert!(cfg.theme.media_cover.is_none());
    assert!(!cfg.enabled(Module::Nearby));
}
