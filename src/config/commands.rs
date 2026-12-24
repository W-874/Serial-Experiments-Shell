//! Export the checked defaults and migrate without touching the source file.
mod presets;

use super::*;
use std::{fs, io::Write, os::unix::fs::OpenOptionsExt};
use toml::{Table, Value as V};
fn list(items: &[Module]) -> V {
    V::Array(items.iter().map(|m| V::from(m.id())).collect())
}
fn table(t: &mut Table, key: &str) -> Table {
    match t.remove(key) {
        Some(V::Table(t)) => t,
        _ => Table::new(),
    }
}
fn layout(c: &Config, bar: &Bar, cc: &[Module]) -> Table {
    let visible = |items: &[Module]| {
        list(
            &items
                .iter()
                .copied()
                .filter(|m| m.placeable() && c.local(*m))
                .collect::<Vec<_>>(),
        )
    };
    let hidden = Module::ALL
        .iter()
        .copied()
        .filter(|m| {
            m.placeable() && c.local(*m) && !cc.contains(m) && !bar.entries().any(|n| n == *m)
        })
        .collect::<Vec<_>>();
    let mut layout: Table = [
        ("enable", V::from(bar.enable)),
        ("height", V::from(i64::from(bar.height))),
        ("left", visible(&bar.left)),
        ("center", visible(&bar.center)),
        ("right", visible(&bar.right)),
        ("iconOnly", list(&bar.icon_only)),
        ("control-center", list(cc)),
        ("hidden", list(&hidden)),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    if c.resolved.declarative && c.control_center.auto_collect {
        layout.remove("control-center");
    }
    layout
}
fn legacy_controls(cfg: &Config, bar: &Bar) -> Vec<Module> {
    let c = &cfg.control_center;
    let mut cc = vec![];
    for &m in c.pinned.iter().chain(
        c.order
            .iter()
            .chain(Module::COLLECT)
            .filter(|m| c.auto_collect && !bar.entries().any(|n| n == **m)),
    ) {
        if m.control_item() && cfg.local(m) && !c.exclude.contains(&m) && !cc.contains(&m) {
            cc.push(m);
        }
    }
    cc
}
fn export(source: &str, cfg: &Config) -> Result<Table, String> {
    let mut doc = toml::from_str::<Table>(source).map_err(|_| "invalid document")?;
    let old = !cfg.resolved.declarative;
    let mut modules = table(&mut doc, "modules");
    let mut services = table(&mut doc, "services");
    for &m in Module::ALL {
        let mut data = if old {
            table(&mut doc, m.id())
        } else {
            table(&mut modules, m.id())
        };
        if old && m == Wallpaper {
            // v1 defaults to solid even with an image path. Preserve that
            // choice instead of opting into managed wallpapers on upgrade.
            data.insert(
                "mode".into(),
                V::from(format!("{:?}", cfg.wallpaper.mode).to_ascii_lowercase()),
            );
        }
        if m == Clock {
            data.insert("format".into(), V::from(cfg.clock_format()));
        }
        for (kind, field, target) in [
            (Audio, "volumeLimit", "volumeLimit"),
            (Bluetooth, "bluetoothAgent", "agent"),
            (Network, "networkAgent", "agent"),
        ] {
            if kind == m
                && let Some(v) = services.remove(field)
            {
                data.insert(target.into(), v);
            }
        }
        let active = cfg.local(m)
            && !matches!(m, Display | Keyboard)
            && (m != Wallpaper || cfg.wallpaper.enable);
        data.insert("enable".into(), V::Boolean(active));
        modules.insert(m.id().into(), V::Table(data));
    }
    doc.remove("bar");
    doc.remove("controlCenter");
    let cc = if old {
        legacy_controls(cfg, &cfg.bar)
    } else {
        cfg.control_center.pinned.clone()
    };
    doc.insert("version".into(), V::Integer(2));
    doc.insert("layout".into(), V::Table(layout(cfg, &cfg.bar, &cc)));
    doc.insert("modules".into(), V::Table(modules));
    if !services.is_empty() {
        doc.insert("services".into(), V::Table(services));
    }
    if old && let Some(V::Table(screens)) = doc.get_mut("outputs") {
        for (name, v) in screens {
            let bar = cfg.bar_for(name);
            let mut converted = Table::new();
            converted.insert(
                "layout".into(),
                V::Table(layout(cfg, &bar, &legacy_controls(cfg, &bar))),
            );
            let mut modules = Table::new();
            if let Some(o) = v.as_table_mut() {
                for k in ["wallpaper", "osd"] {
                    if let Some(mut value) = o.remove(k) {
                        if let Some(settings) = value.as_table_mut() {
                            if !cfg.local(Module::parse(k).unwrap()) {
                                settings.insert("enable".into(), V::Boolean(false));
                            }
                            if k == "wallpaper" {
                                // In v1 an output's color did not override an
                                // inherited image, and the mode was inherited too.
                                let mode = cfg.outputs[name]
                                    .wallpaper
                                    .as_ref()
                                    .and_then(|w| w.mode)
                                    .unwrap_or(cfg.wallpaper.mode);
                                settings.insert(
                                    "mode".into(),
                                    V::from(format!("{mode:?}").to_ascii_lowercase()),
                                );
                            } else if settings.get("enable").and_then(V::as_bool) == Some(true) {
                                settings.insert("output".into(), V::from(cfg.osd.output.as_str()));
                            }
                        }
                        modules.insert(k.into(), value);
                    }
                }
            }
            if !modules.is_empty() {
                converted.insert("modules".into(), V::Table(modules));
            }
            *v = V::Table(converted);
        }
    }
    Ok(doc)
}
fn output(t: &Table) -> Result<String, String> {
    let text = toml::to_string_pretty(t).map_err(|_| "cannot format configuration")?;
    Config::parse(&text)?;
    Ok(text)
}
pub fn defaults() -> Result<String, String> {
    Ok(presets::DEFAULT.to_owned())
}

const HELP: &str = "Usage:
  ses config presets
  ses config defaults [--preset NAME] [--format toml|nix|json] [--settings-only]
  ses config init [--config FILE]
  ses config show [--config FILE] [--output NAME] [--module ID]
  ses config migrate [--config FILE]

Defaults prints a preset to stdout. Nix output is a Home Manager module.
Use --format nix --settings-only for a programs.ses.settings attribute set.
Init creates a file without overwriting. Migrate writes version 2 TOML to stdout.
";

pub fn command(mut args: impl Iterator<Item = String>) -> Result<String, String> {
    let op = args.next().ok_or(HELP)?;
    match op.as_str() {
        "--help" | "-h" | "help" if args.next().is_none() => return Ok(HELP.into()),
        "presets" if args.next().is_none() => return Ok(presets::list()),
        "defaults" => return presets::export(args),
        "init" | "show" | "migrate" => {}
        _ => return Err(HELP.into()),
    }
    let mut path = None;
    let mut screen = None;
    let mut query = None;
    while let Some(flag) = args.next() {
        let value = args
            .next()
            .filter(|v| !v.is_empty() && !v.starts_with("--"))
            .ok_or("missing argument. See ses config --help")?;
        match flag.as_str() {
            "--config" if path.is_none() => path = Some(PathBuf::from(value)),
            "--config" => {
                return Err(
                    "duplicate --config. Specify a single file. See ses config --help".into(),
                );
            }
            "--output" if op == "show" && screen.is_none() => screen = Some(value),
            "--module" if op == "show" && query.is_none() => {
                query = Some(Module::parse(&value).ok_or_else(|| {
                    let names = Module::ALL
                        .iter()
                        .map(|m| m.id())
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("unknown module. Use --module with one of {names}")
                })?)
            }
            _ => return Err("unexpected or repeated option. See ses config --help".into()),
        }
    }
    if op == "init" {
        let path = path
            .or_else(Config::user_path)
            .ok_or("no user configuration directory")?;
        let data = defaults()?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?
        }
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        file.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
        return Ok(format!("Created {}\n", path.display()));
    }
    let optional = path.is_none() && op == "show";
    let path = path.or_else(Config::default_path).ok_or("no config path")?;
    let source = if optional && missing(&path) {
        defaults()?
    } else {
        String::from_utf8(
            read_limited(&path, CONFIG_LIMIT).map_err(|e| format!("{}: {e}", path.display()))?,
        )
        .map_err(|_| "expected UTF-8")?
    };
    let cfg = Config::parse(&source).map_err(|e| format!("{}: {e}", path.display()))?;
    if op == "migrate" && cfg.resolved.declarative {
        if !toml::from_str::<Table>(&source)
            .map_err(|_| "invalid document")?
            .contains_key("version")
        {
            return Ok(format!("version = 2\n{source}"));
        }
        return Ok(source);
    }
    // A v1 output override is stored separately, not in resolved.screens.
    // Resolve its migrated form before inspecting individual module flags.
    let migrated;
    let target = if let Some(name) = screen.as_deref() {
        if cfg.resolved.declarative {
            cfg.screen(name)
        } else {
            let text = toml::to_string(&export(&source, &cfg)?)
                .map_err(|_| "invalid legacy configuration")?;
            migrated = Config::parse(&text)?;
            migrated.screen(name)
        }
    } else {
        &cfg
    };
    if let Some(m) = query {
        let reason = target
            .resolved
            .reasons
            .get(&m)
            .map_or("legacy defaults", String::as_str);
        let mut status = String::new();
        if target.local(m)
            && m.info().observable
            && let Ok(stats) =
                crate::ipc::send(crate::ipc::Request::new(crate::ipc::Op::Stats, None, None))
        {
            status = match stats["services"][m.topic()]["status"].as_str() {
                Some("unsupported") => " (unsupported hardware)",
                Some("unavailable") => " (unavailable service)",
                Some("loading") => " (initializing)",
                _ => "",
            }
            .into();
        }
        return Ok(format!(
            "modules.{}.enable = {} # {reason}{status}\n",
            m.id(),
            target.local(m)
        ));
    }
    let mut doc = export(&source, &cfg)?;
    if let Some(name) = screen.as_deref() {
        let bar = &target.bar;
        let cc = &target.control_center.pinned;
        if let Some(mut patch) = table(&mut doc, "outputs")
            .remove(name)
            .and_then(|v| v.as_table().cloned())
        {
            patch.remove("enable");
            super::declarative::overlay(&mut doc, patch);
        }
        doc.insert("layout".into(), V::Table(layout(target, bar, cc)));
        for &m in Module::ALL {
            doc["modules"][m.id()]["enable"] = V::Boolean(target.local(m));
        }
    }
    if op == "show" {
        // Freezing the global flags must not turn off modules that only an
        // output layout inferred. Preserve each resolved screen as a patch.
        if let Some(V::Table(outputs)) = doc.get_mut("outputs") {
            for (name, scope) in &cfg.resolved.screens {
                let Some(V::Table(patch)) = outputs.get_mut(name) else {
                    continue;
                };
                patch.insert(
                    "layout".into(),
                    V::Table(layout(scope, &scope.bar, &scope.control_center.pinned)),
                );
                let mut modules = table(patch, "modules");
                for &m in Module::ALL {
                    if scope.local(m) != cfg.local(m) {
                        let mut data = table(&mut modules, m.id());
                        data.insert("enable".into(), V::Boolean(scope.local(m)));
                        modules.insert(m.id().into(), V::Table(data));
                    }
                }
                if !modules.is_empty() {
                    patch.insert("modules".into(), V::Table(modules));
                }
            }
        }
        // Resolve omitted module parameters from the checked standard example.
        // A preset provides its own palette. Never mix in another preset.
        let mut base =
            toml::from_str::<Table>(&defaults()?).map_err(|_| "invalid standard configuration")?;
        base.remove("theme");
        super::declarative::overlay(&mut base, doc);
        doc = base;
        if target.resolved.declarative && target.control_center.auto_collect {
            doc["layout"]
                .as_table_mut()
                .unwrap()
                .remove("control-center");
        }
        // An omitted calendar lets the clock open its local calendar.
        // Writing an explicit false would disable that click action.
        if target.clock_calendar() {
            doc["modules"].as_table_mut().unwrap().remove(Calendar.id());
        }
        if screen.is_none() {
            // An output-only opt-in must not acquire a global veto from the
            // expanded defaults. Neither its enable flag nor default settings
            // belong to the global scope (the latter would imply enable).
            for module in [Clipboard, Tray, Notifications] {
                if !cfg.local(module)
                    && cfg
                        .resolved
                        .screens
                        .values()
                        .any(|s| s.modules.get(&module) == Some(&true))
                {
                    doc["modules"].as_table_mut().unwrap().remove(module.id());
                }
            }
        }
        doc["modules"]["osd"]["output"] = V::from(target.osd.output.as_str());
        let mode = format!("{:?}", target.wallpaper.mode).to_ascii_lowercase();
        doc["modules"]["wallpaper"]["mode"] = V::from(mode);
        if target.wallpaper.image.is_none() {
            doc["modules"]["wallpaper"]
                .as_table_mut()
                .unwrap()
                .remove("image");
        }
    }
    let mut text = output(&doc)?;
    if op == "show" {
        for (m, reason) in &target.resolved.reasons {
            text.push_str(&format!("# {} — {reason}\n", m.id()));
        }
    }
    Ok(text)
}
