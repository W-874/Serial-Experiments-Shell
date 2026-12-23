//! A single verified file per scope. No links to originals or edits to TOML.
use crate::{
    config::{Config, Module, local_bytes},
    ipc::{self, Op, Request},
};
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
        Some(name) if !name.is_empty() && name.len() <= 125 => {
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
    let screen = output.map_or(cfg, |n| cfg.screen(n));
    if !screen.local(Module::Wallpaper) || !screen.wallpaper.enable {
        "disabled"
    } else if !cfg.resolved.declarative
        || if output.is_some() {
            screen.resolved.local_wall
        } else {
            cfg.resolved.fixed_wall
        }
    {
        "declarative"
    } else {
        "managed"
    }
}
pub fn command(mut args: impl Iterator<Item = String>) -> Result<String, String> {
    let usage = "usage: ses wallpaper set IMAGE | get | reset | reload [--output NAME]";
    let op = args.next().ok_or(usage)?;
    let mut source = None;
    let mut output = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--output" if output.is_none() => output = Some(args.next().ok_or(usage)?),
            _ if op == "set" && source.is_none() && !arg.starts_with("--") => {
                source = Some(PathBuf::from(arg))
            }
            _ => return Err(usage.into()),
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
            let bytes = local_bytes(source.as_deref().ok_or(usage)?, 32 * 1024 * 1024)?;
            crate::image::decode(&bytes,8192,32*1024*1024).ok_or("invalid or oversized wallpaper; use a PNG, JPEG or static WebP up to 8192 pixels per side and 32 megapixels")?;
            write(&path, &bytes).map_err(|e| format!("cannot store wallpaper: {e}"))?;
        }
        "reset" => match fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        },
        "get" | "reload" => {}
        _ => return Err(usage.into()),
    }
    let action = if op == "get" {
        Op::WallpaperInfo
    } else {
        Op::Wallpaper
    };
    let remote = ipc::send(Request::new(action, None, output.clone()));
    let state = match remote {
        Ok(v) => v["policy"].as_str().unwrap_or("unknown").to_string(),
        Err(e) => {
            if op == "reload" {
                return Err(format!("SES is not connected: {e}"));
            }
            eprintln!("SES is not connected. The choice is stored for the next session.");
            let cfg = Config::default_path()
                .map(|p| Config::read(&p, true, true))
                .transpose()?;
            policy(&cfg.unwrap_or_default(), output.as_deref()).into()
        }
    };
    match state.as_str() {
        "disabled" => {
            eprintln!("warning: wallpaper is disabled. Set modules.wallpaper.enable = true.")
        }
        "declarative" => {
            eprintln!("warning: the declared image or solid color overrides the managed file.")
        }
        _ => {}
    }
    if op == "reload" {
        return Ok("Wallpaper refresh requested.".into());
    }
    if op == "reset" {
        return Ok("Managed wallpaper cleared.".into());
    }
    Ok(if path.is_file() {
        path.display().to_string()
    } else {
        "No managed wallpaper set.".into()
    })
}
