use ses::{
    backend::Shortcut,
    config::{Config, Module},
    ipc::{self, Op, Request},
    preview, wayland,
};
use std::{path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ses: {e}");
            ExitCode::FAILURE
        }
    }
}
fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1).peekable();
    let cmd = args.next().unwrap_or_else(|| "help".to_string());
    if cmd == "launcher" {
        return match (args.next().as_deref(), args.next()) {
            (Some("clear-history"), None) => ses::launcher::clear_history(),
            (Some("--help" | "-h"), None) => {
                println!("ses launcher clear-history    Remove SES application launch history");
                Ok(())
            }
            _ => Err("expected ses launcher clear-history".into()),
        };
    }
    if cmd == "wallpaper" {
        println!("{}", ses::wallpaper::command(args)?);
        return Ok(());
    }
    if cmd == "config" {
        print!("{}", ses::config::command(args)?);
        return Ok(());
    }
    if cmd == "theme" {
        let text = ses::theme::command(args)?;
        return std::io::Write::write_all(&mut std::io::stdout().lock(), text.as_bytes())
            .map_err(|e| e.to_string());
    }
    if args.len() == 1
        && let Some(arg) = args.peek()
    {
        match (cmd.as_str(), arg.as_str()) {
            ("daemon", "--help" | "-h") | ("help", "daemon") => {
                println!(
                    "ses daemon [--config FILE] [--read-only]
Run in the foreground on the current Wayland display.
  --config FILE  Read this file instead of searching the XDG config directories.
  --read-only    Browse panels without changing devices, switching workspaces,
                 starting applications or running session actions. Leave
                 notifications, the system tray and clipboard history off.

Run ses quit from the same session to stop SES."
                );
                return Ok(());
            }
            ("help", "development") | ("render", "--help" | "-h") => {
                println!("SES development options
  ses daemon [--config FILE] [--read-only] [--mock] [--fixed-time] [--no-icons]
  ses render [SCENE|all|review] [--out PATH] [--config FILE] [--output NAME] [--width N] [--height N] [--scale N] [--no-icons]

  --mock        Simulate devices and workspaces on a Wayland display.
  --fixed-time  Freeze the clock and playback timer. Device access is unchanged.
  --no-icons    Use short text labels in place of icon glyphs.

Rendering uses simulated data and a fixed clock without a Wayland connection.
The nearby panel requires an explicitly enabled local snapshot.

SCENE  {}", preview::SCENES.join(", "));
                return Ok(());
            }
            _ => {}
        }
    }
    let mut opt = preview::Options::default();
    let mut dest = None;
    let mut config = None;
    let mut subject = None;
    let mut output = None;
    let mut mock = false;
    let mut read_only = false;
    let mut fixed = false;
    let mut schema_only = false;
    let render = cmd == "render";
    let daemon = cmd == "daemon";
    let mut flags = std::collections::BTreeSet::new();
    while let Some(flag) = args.next() {
        if flag.starts_with("--") && !flags.insert(flag.clone()) {
            return Err(format!("duplicate argument: {flag}"));
        }
        let mut value = || {
            args.next()
                .filter(|v| !v.starts_with("--"))
                .ok_or_else(|| format!("{flag} expects an argument"))
        };
        match flag.as_str() {
            "--schema-only" if cmd == "check-config" => schema_only = true,
            "--out" if render => dest = Some(PathBuf::from(value()?)),
            "--config" if daemon || render || cmd == "check-config" => {
                config = Some(PathBuf::from(value()?))
            }
            "--width" if render => opt.w = value()?.parse().map_err(|_| "invalid width")?,
            "--height" if render => opt.h = value()?.parse().map_err(|_| "invalid height")?,
            "--scale" if render => opt.scale = value()?.parse().map_err(|_| "invalid scale")?,
            "--output" if render => opt.output = value()?,
            "--output" if matches!(cmd.as_str(), "open" | "toggle") => output = Some(value()?),
            "--json" if matches!(cmd.as_str(), "get" | "subscribe" | "key") => {}
            "--mock" if daemon => mock = true,
            "--read-only" if daemon => read_only = true,
            "--fixed-time" if daemon => fixed = true,
            "--no-icons" if render || daemon => opt.icons = false,
            s if matches!(
                cmd.as_str(),
                "render" | "open" | "toggle" | "get" | "subscribe" | "key"
            ) && !s.starts_with('-')
                && subject.is_none() =>
            {
                subject = Some(flag)
            }
            _ => return Err(format!("unexpected argument: {flag}")),
        }
    }
    match cmd.as_str() {
        "key" => ipc::shortcut(subject.ok_or("missing key")?),
        "get" | "subscribe" => ipc::observe(subject.ok_or("missing topic")?, cmd == "subscribe"),
        "daemon" => wayland::run(wayland::Options {
            config,
            mock,
            read_only,
            fixed,
            icons: opt.icons,
        }),
        "open" | "toggle" | "close" | "reload" | "stats" | "quit" => {
            let op = match cmd.as_str() {
                "open" => Op::Open,
                "toggle" => Op::Toggle,
                "close" => Op::Close,
                "reload" => Op::Reload,
                "quit" => Op::Quit,
                _ => Op::Stats,
            };
            let module = subject.clone().unwrap_or_default();
            let reply = ipc::send(Request::new(op, subject, output)).map_err(|code|match code.as_str(){
                "invalid-panel" => format!("{code}: expected a panel name. See ses --help for available panels."),
                "disabled"=>format!("{code}: {module} is disabled. Set modules.{module}.enable = true or add it to layout."),
                "output-unavailable"|"no-output"=>format!("{code}: requested display is not connected."),
                "unavailable"=>format!("{code}: {module} is unavailable. Check device, service ownership and read-only mode."),
                "read-only"=>format!("{code}: SES was started in read-only mode."),
                "permission-denied"=>format!("{code}: access denied by the system service."),
                _ if code.starts_with("SES IPC:")=>format!("{code}. Check that ses daemon is running in this Wayland session."),
                _=>code
            })?;
            println!("{reply}");
            Ok(())
        }
        "render" => {
            let name = subject.as_deref().unwrap_or("hub");
            let dest = dest.unwrap_or_else(|| {
                if matches!(name, "review" | "all") {
                    PathBuf::from("renders")
                } else {
                    format!("{name}.png").into()
                }
            });
            let cfg = config
                .as_ref()
                .map(|p| Config::load(p, false))
                .transpose()?
                .unwrap_or_default();
            preview::render(name, &cfg, &opt, &dest)
        }
        "check-config" => {
            let optional = config.is_none();
            let path = config
                .or_else(Config::default_path)
                .ok_or("no XDG_CONFIG_HOME or HOME")?;
            let cfg = Config::read(&path, optional, schema_only)?;
            cfg.warn();
            if optional && path.symlink_metadata().is_err() {
                println!("No configuration file found.\nUsing built-in defaults.");
                return Ok(());
            }
            if !cfg.resolved.declarative {
                eprintln!(
                    "Legacy configuration (v1). Preview the upgrade with ses config migrate --config FILE."
                );
            }
            if !schema_only {
                if let Err(e) = ses::render::load_cover(&cfg.theme) {
                    eprintln!("warning: {e}");
                }
                if let Err(e) = cfg.check_wallpaper_images() {
                    eprintln!("warning: wallpaper.image: {e}");
                }
            }
            println!("OK {}", path.display());
            Ok(())
        }
        "--version" | "-V" => {
            println!("ses {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "help" | "-h" | "--help" => {
            println!(
                "SES · Serial Experiments Shell
  ses daemon [--config FILE] [--read-only]    Start SES in this Wayland session
  ses open|toggle PANEL [--output NAME]       Show or toggle a panel
  ses close                                   Close the current panel
  ses reload                                  Reread the configuration
  ses quit                                    Stop SES

  ses wallpaper set IMAGE | get | reset | reload [--output NAME] [--json]
  ses launcher clear-history
  ses config init|show|migrate [--config FILE]
  ses config presets
  ses config defaults [--preset NAME] [--format toml|nix|json] [--settings-only]
  ses check-config [--schema-only] [--config FILE]
  ses theme list|licenses|show|check|export|--help
  ses get|subscribe TOPIC [--json]
  ses key KEY [--json]
  ses stats
  ses --version|-V

PANEL  {}
TOPIC  {}
KEY    {}

Run ses daemon --help for startup options or ses help development for developer tools.",
                Module::panel_names()
                    .filter(|&name| name != Module::Nearby.id())
                    .collect::<Vec<_>>()
                    .join(", "),
                ipc::topics().collect::<Vec<_>>().join(", "),
                Shortcut::names().collect::<Vec<_>>().join(", "),
            );
            Ok(())
        }
        _ => Err(format!("unknown command: {cmd}")),
    }
}
