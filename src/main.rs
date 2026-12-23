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
    let mut args = std::env::args().skip(1);
    let cmd = args.next().unwrap_or_else(|| "help".to_string());
    if cmd == "theme" {
        let text = ses::theme::command(args)?;
        return std::io::Write::write_all(&mut std::io::stdout().lock(), text.as_bytes())
            .map_err(|e| e.to_string());
    }
    let mut opt = preview::Options::default();
    let mut dest = None;
    let mut config = None;
    let mut subject = None;
    let mut output = None;
    let mut mock = false;
    let mut read_only = false;
    let mut fixed = false;
    let render = cmd == "render";
    let daemon = cmd == "daemon";
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| format!("{flag} expects an argument"))
        };
        match flag.as_str() {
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
            let reply = ipc::send(Request::new(op, subject, output))?;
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
            let cfg = Config::load(&path, optional)?;
            ses::render::load_cover(&cfg.theme)?;
            cfg.check_wallpaper_images()?;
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
  ses --version|-V
  ses daemon [--config FILE] [--mock] [--read-only] [--fixed-time] [--no-icons]
  ses open|toggle PANEL [--output NAME]
  ses close|reload|stats|quit
  ses get|subscribe TOPIC [--json]
  ses key KEY [--json]
  ses render [SCENE|all|review] [--out PATH] [--config FILE] [--output NAME] [--width N] [--height N] [--scale N] [--no-icons]
  ses check-config [--config FILE]
  ses theme list|licenses|show|check|export|--help

PANEL  {}
TOPIC  {}
KEY    {}
SCENE  {}

Use --read-only to inspect native services or --mock for simulated devices.",
                Module::panel_names().collect::<Vec<_>>().join(", "),
                ipc::topics().collect::<Vec<_>>().join(", "),
                Shortcut::names().collect::<Vec<_>>().join(", "),
                preview::SCENES.join(", ")
            );
            Ok(())
        }
        _ => Err(format!("unknown command: {cmd}")),
    }
}
