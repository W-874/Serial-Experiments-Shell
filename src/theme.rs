//! Pure, offline theme inspection and export. No implicit lookup of user
//! files, daemon connection, asset decoding, subprocess or output path.
use crate::config::{CONFIG_LIMIT, Color, Config, Theme, local_bytes};
use std::{collections::BTreeMap, fmt::Write, path::Path};

const HELP: &str = "ses theme list | licenses
ses theme show | check [--preset NAME | --config FILE]
ses theme export [--preset NAME | --config FILE] [--format json|css | --template FILE]
Defaults to the built-in ses preset and JSON. Data goes to stdout and theme warnings to stderr.
Use {{accent}} for #RRGGBB and {{onAccent.hex}} for RRGGBB.
";

pub fn command(mut args: impl Iterator<Item = String>) -> Result<String, String> {
    let action = args.next().unwrap_or_default();
    let mut args = args.peekable();
    if args
        .peek()
        .is_some_and(|arg| matches!(arg.as_str(), "-h" | "--help"))
    {
        args.next();
        if args.next().is_some() {
            return Err("unexpected arguments after --help".into());
        }
        return Ok(HELP.into());
    }
    if !matches!(action.as_str(), "show" | "check" | "export") {
        if args.next().is_some() {
            return Err("unexpected theme arguments (see 'ses theme --help')".into());
        }
        return match action.as_str() {
            "list" => Ok(Theme::presets().collect::<Vec<_>>().join("\n") + "\n"),
            "licenses" => Ok(include_str!("config/theme/NOTICES.txt").into()),
            "" | "-h" | "--help" | "help" => Ok(HELP.into()),
            _ => Err("unknown theme command (see 'ses theme --help')".into()),
        };
    }

    let mut config = None;
    let mut preset = None;
    let mut template = None;
    let mut format = None;
    while let Some(flag) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| format!("{flag} expects an argument"))
        };
        match flag.as_str() {
            "--config" if config.is_none() && preset.is_none() => config = Some(value()?),
            "--preset" if preset.is_none() && config.is_none() => preset = Some(value()?),
            "--format" if action == "export" && format.is_none() => format = Some(value()?),
            "--template" if action == "export" && template.is_none() => template = Some(value()?),
            _ => {
                return Err(
                    "conflicting or unknown theme arguments (see 'ses theme --help')".into(),
                );
            }
        }
    }

    let theme = if let Some(path) = config {
        // Parse the same TOML as the daemon without opening covers, wallpapers,
        // fonts or extension snapshots. Reject misspelled top-level sections.
        let bytes = local_bytes(Path::new(&path), CONFIG_LIMIT)?;
        let source = std::str::from_utf8(&bytes).map_err(|_| "config must be UTF-8")?;
        // A TOML diagnostic can include the offending line and unrelated
        // private settings. Keep build/export logs free of configuration data.
        let cfg = Config::parse(source)
            .map_err(|_| "invalid SES config (run 'ses check-config --config FILE' for details)")?;
        // Limit diagnostics to sanitized, session-wide theme warnings.
        for warning in &cfg.resolved.warnings {
            if warning.starts_with("theme.") {
                eprintln!("warning: {warning}");
            }
        }
        cfg.theme
    } else {
        Theme::from_preset(preset.as_deref().unwrap_or("ses"))?
    };

    if action == "check" {
        return Ok(format!("OK {}\n", theme.preset));
    }
    let colors = theme.colors();
    if action == "show" {
        let mut output = format!(
            "version = 2\n\n[theme]\npreset = \"{}\"\n\n[theme.palette]\n",
            theme.preset
        );
        for (role, value) in colors {
            writeln!(output, "{role} = \"{value}\"").unwrap();
        }
        return Ok(output);
    }
    match (format.as_deref(), template) {
        (Some("json") | None, None) => {
            let data = serde_json::json!({"v": 1, "preset": theme.preset, "colors": colors});
            Ok(data.to_string() + "\n")
        }
        (Some("css"), None) => {
            let mut output = String::from(":root {\n");
            for (role, value) in colors {
                output.push_str("  --ses-");
                for c in role.chars() {
                    if c.is_ascii_uppercase() {
                        output.push('-');
                    }
                    output.push(c.to_ascii_lowercase());
                }
                writeln!(output, ": {value};").unwrap();
            }
            output.push_str("}\n");
            Ok(output)
        }
        (Some("template") | None, Some(path)) => {
            let bytes = local_bytes(Path::new(&path), 64 * 1024)?;
            fill(
                std::str::from_utf8(&bytes).map_err(|_| "template must be UTF-8")?,
                &colors,
            )
        }
        _ => Err("expected --format json, --format css or --template FILE".into()),
    }
}

fn fill(mut input: &str, colors: &BTreeMap<&str, Color>) -> Result<String, String> {
    let mut output = String::with_capacity(input.len());
    // One left-to-right pass. Only a whitelisted color key can replace text.
    // There is no evaluation, escaping step, nesting, file inclusion or hook.
    while let Some((prefix, tail)) = input.split_once("{{") {
        let (token, rest) = tail.split_once("}}").ok_or("unclosed theme placeholder")?;
        let key = token.trim();
        let bare = key.strip_suffix(".hex");
        let color = colors
            .get(bare.unwrap_or(key))
            .ok_or("unknown theme placeholder")?;
        output.push_str(prefix);
        if bare.is_some() {
            write!(output, "{:06x}", color.0).unwrap();
        } else {
            write!(output, "{color}").unwrap();
        }
        input = rest;
    }
    output.push_str(input);
    Ok(output)
}
