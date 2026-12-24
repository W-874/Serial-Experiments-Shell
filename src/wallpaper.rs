//! A single verified file per scope. No links to originals or edits to TOML.
use crate::{
    config::{Config, local_bytes},
    ipc::{self, Op, Request},
};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

pub(crate) fn managed(output: Option<&str>) -> Option<PathBuf> {
    let base = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(|p| PathBuf::from(p).join(".local/share"))
                .filter(|p| p.is_absolute())
        })?
        .join("ses/wallpapers");
    match output {
        None => Some(base.join("current")),
        Some(name)
            if !name.trim().is_empty()
                && name.len() <= 125
                && !name.chars().any(char::is_control) =>
        {
            let key = name.bytes().map(|b| format!("{b:02x}")).collect::<String>();
            Some(base.join("outputs").join(key))
        }
        _ => None,
    }
}
fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path.parent().unwrap();
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(parent)?;
    let tmp = parent.join(format!(
        ".incoming-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, path)?;
        fs::File::open(parent)?.sync_all()
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
pub(crate) fn policy(cfg: &Config, output: Option<&str>) -> &'static str {
    if cfg.wallpaper_for(output.unwrap_or_default()).is_none() {
        "disabled"
    } else if !cfg.resolved.declarative
        || output.map_or(cfg.resolved.fixed_wall, |n| {
            cfg.screen(n).resolved.local_wall
        })
    {
        "declarative"
    } else {
        "managed"
    }
}
const USAGE: &str =
    "usage: ses wallpaper set IMAGE | get | reset | reload [--output NAME] [--json]";

fn explain(op: &str, status: &Value) {
    if op == "set" {
        eprintln!("Saved a verified copy. Changes to the desktop are asynchronous.");
    }
    if status["running"] != true {
        eprintln!("SES is not connected. No desktop change was confirmed.");
        if op == "set" {
            match status["policy"].as_str() {
                Some("disabled") => {
                    eprintln!("Wallpaper is disabled in the default configuration.")
                }
                Some("declarative") => {
                    eprintln!("The default configuration overrides this choice.")
                }
                _ => {}
            }
        }
        return;
    }
    let Some(outputs) = status["outputs"].as_array() else {
        eprintln!("This SES version does not report the displayed wallpaper.");
        return;
    };
    if outputs.is_empty() {
        eprintln!("No matching output is connected. No desktop change was confirmed.");
    }
    for item in outputs {
        let name = &item["name"];
        let source = item["source"].as_str().unwrap_or("unknown");
        let state = item["state"].as_str().unwrap_or("unknown");
        let detail = if item["image"].is_string() {
            &item["image"]
        } else {
            &item["color"]
        };
        if source == "disabled" {
            eprintln!("{name}: wallpaper is disabled. Check modules.wallpaper.enable and outputs.");
            continue;
        }
        eprintln!("{name}: {source} {detail} ({state})");
        if op == "set" {
            match item["policy"].as_str() {
                Some("declarative") => {
                    eprintln!("{name}: the configured image or solid color overrides this choice.")
                }
                Some("output-managed") => {
                    eprintln!("{name}: a saved per-output image overrides this choice.")
                }
                _ => {
                    eprintln!("{name}: refresh requested. Check the result with ses wallpaper get.")
                }
            }
        }
    }
}

pub fn command(mut args: impl Iterator<Item = String>) -> Result<String, String> {
    let op = args.next().ok_or(USAGE)?;
    if matches!(op.as_str(), "-h" | "--help" | "help") && args.next().is_none() {
        return Ok(format!(
            "{USAGE}

  set IMAGE  Verify and save a PNG, JPEG or static WebP, then request a refresh.
  get        Show the saved file and the current background on each output.
  reset      Remove only the saved copy for this scope.
  reload     Ask the running SES session to read the images again.

  --output NAME  Select one monitor instead of the global choice.
  --json         Print saved and displayed states in a single JSON object.

For runtime changes use modules.wallpaper.enable = true and mode = \"fill\" without an image.
A declared picture or solid color takes precedence at the same scope."
        ));
    }
    let mut machine = false;
    let mut source = None;
    let mut output = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" if !machine => machine = true,
            "--output" if output.is_none() => {
                output = Some(args.next().filter(|v| !v.starts_with("--")).ok_or(USAGE)?)
            }
            _ if op == "set" && source.is_none() && !arg.starts_with("--") => {
                source = Some(PathBuf::from(arg))
            }
            _ => return Err(USAGE.into()),
        }
    }
    let path = managed(output.as_deref()).ok_or("invalid output name or data directory")?;
    for dir in path
        .ancestors()
        .skip(1)
        .take(if output.is_some() { 3 } else { 2 })
    {
        if dir.is_symlink() {
            return Err("refusing a symlink in the managed wallpaper directory".into());
        }
    }
    match op.as_str() {
        "set" => {
            let bytes = local_bytes(source.as_deref().ok_or(USAGE)?, 32 * 1024 * 1024)?;
            crate::image::decode(&bytes, 8192, 32 * 1024 * 1024)
                .ok_or("invalid or oversized wallpaper. Use PNG, JPEG or static WebP up to 8192 pixels per side and 32 megapixels.")?;
            write(&path, &bytes).map_err(|e| format!("cannot store wallpaper: {e}"))?;
        }
        "reset" => match fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        },
        "get" | "reload" => {}
        _ => return Err(USAGE.into()),
    }
    let action = if op == "get" {
        Op::WallpaperInfo
    } else {
        Op::Wallpaper
    };
    let mut status = match ipc::send(Request::new(action, None, output.clone())) {
        Ok(snapshot) => snapshot,
        Err(e) if op == "reload" => return Err(format!("SES is not connected: {e}")),
        Err(_) => {
            // There is no live policy to query. A malformed on-disk config
            // must not turn a completed save into a reported write failure.
            let cfg = Config::default_path().and_then(|p| Config::read(&p, true, true).ok());
            json!({"running":false, "policy":cfg.map(|cfg| policy(&cfg,output.as_deref())), "outputs":[]})
        }
    };
    if status["running"].is_null() {
        status["running"] = json!(true);
    }
    status["saved"] = json!(path.is_file().then(|| path.to_string_lossy()));
    if machine {
        return Ok(status.to_string());
    }
    // Preserve the original stdout path for shell pipelines.
    explain(&op, &status);
    Ok(match op.as_str() {
        "reload" => "Wallpaper refresh requested.".into(),
        "reset" => "Managed wallpaper cleared.".into(),
        _ => status["saved"]
            .as_str()
            .unwrap_or("No managed wallpaper set.")
            .into(),
    })
}

/// Share precedence between watched shell paths and a new lock client.
pub fn effective(
    cfg: &Config,
    name: &str,
    exists: impl Fn(&Path) -> bool,
) -> Option<crate::config::WallpaperConfig> {
    use crate::config::WallpaperMode;
    let mut style = cfg.wallpaper_for(name)?;
    if cfg.resolved.declarative && !cfg.screen(name).resolved.local_wall {
        if let Some(p) = managed(Some(name)).filter(|p| exists(p)) {
            style.image = Some(p);
            if style.mode == WallpaperMode::Solid {
                style.mode = WallpaperMode::Fill;
            }
        } else if !cfg.resolved.fixed_wall {
            style.image = managed(None).filter(|p| exists(p));
        }
    }
    if style.mode == WallpaperMode::Solid {
        style.image = None;
    }
    Some(style)
}

/// Bounded local decoder shared with the lock and login appearance worker.
pub fn decode(path: &Path) -> Option<tiny_skia::Pixmap> {
    let bytes = local_bytes(path, 32 * 1024 * 1024).ok()?;
    crate::image::decode(&bytes, 8192, 20 * 1024 * 1024)
}
