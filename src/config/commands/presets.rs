//! Offline exports. Keep the data in the TOML files also read by nix/presets.nix.
use toml::Value;

pub(super) const DEFAULT: &str = include_str!("../../../examples/configs/defaults.toml");
const PRESETS: &[(&str, &str)] = &[
    ("default", DEFAULT),
    (
        "minimal",
        include_str!("../../../examples/configs/minimal.toml"),
    ),
    (
        "clock",
        include_str!("../../../examples/configs/clock.toml"),
    ),
    (
        "standalone",
        include_str!("../../../examples/standalone.toml"),
    ),
    ("daily", include_str!("../../../examples/daily.toml")),
    (
        "lowMemory",
        include_str!("../../../examples/configs/low-memory.toml"),
    ),
    (
        "multiMonitor",
        include_str!("../../../examples/configs/displays.toml"),
    ),
];

pub(super) fn list() -> String {
    PRESETS
        .iter()
        .map(|(name, _)| format!("{name}\n"))
        .collect()
}

pub(super) fn export(mut args: impl Iterator<Item = String>) -> Result<String, String> {
    let mut preset = None;
    let mut format = None;
    let mut settings_only = false;
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--preset" if preset.is_none() => {
                preset = Some(args.next().ok_or("missing preset name")?)
            }
            "--format" if format.is_none() => format = Some(args.next().ok_or("missing format")?),
            "--settings-only" if !settings_only => settings_only = true,
            _ => {
                return Err(
                    "unexpected or repeated option for defaults. See ses config --help".into(),
                );
            }
        }
    }
    let name = preset.as_deref().unwrap_or("default");
    let (_, source) = PRESETS
        .iter()
        .find(|(key, _)| *key == name)
        .ok_or("unknown preset. Run ses config presets to list the available names")?;
    let format = format.as_deref().unwrap_or("toml");
    if settings_only && format != "nix" {
        return Err("--settings-only requires --format nix".into());
    }
    if format == "toml" {
        return Ok((*source).to_owned());
    }
    let settings = toml::from_str::<Value>(source).map_err(|_| "invalid embedded preset")?;
    match format {
        "json" => serde_json::to_string_pretty(&settings)
            .map(|s| s + "\n")
            .map_err(|_| "cannot serialize preset as JSON".into()),
        "nix" if settings_only => Ok(nix(&settings, "") + "\n"),
        "nix" => {
            let body = nix(&settings, "    ");
            Ok(format!(
                "{{ ... }}:\n\n{{\n  programs.ses = {{\n    enable = true;\n    settings = {body};\n  }};\n}}\n"
            ))
        }
        _ => Err("--format expects toml, nix or json".into()),
    }
}

fn quote(s: &str) -> String {
    let mut text = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => text.push_str("\\\""),
            '\\' => text.push_str("\\\\"),
            '$' => text.push_str("\\$"),
            '\n' => text.push_str("\\n"),
            '\r' => text.push_str("\\r"),
            '\t' => text.push_str("\\t"),
            _ => text.push(ch),
        }
    }
    text.push('"');
    text
}

fn key(name: &str) -> String {
    let mut chars = name.bytes();
    if chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        && !matches!(
            name,
            "if" | "then" | "else" | "assert" | "with" | "let" | "in" | "rec" | "inherit" | "or"
        )
    {
        name.to_owned()
    } else {
        quote(name)
    }
}

fn nix(value: &Value, indent: &str) -> String {
    match value {
        Value::String(text) => quote(text),
        Value::Array(items) => {
            let mut out = String::from("[ ");
            for element in items {
                out.push_str(&nix(element, indent));
                out.push(' ');
            }
            out.push(']');
            out
        }
        Value::Table(table) => {
            let child = format!("{indent}  ");
            let mut out = String::from("{\n");
            for (name, field) in table {
                out.push_str(&child);
                out.push_str(&key(name));
                out.push_str(" = ");
                out.push_str(&nix(field, &child));
                out.push_str(";\n");
            }
            out.push_str(indent);
            out.push('}');
            out
        }
        Value::Datetime(date) => quote(&date.to_string()),
        _ => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nix_quotes_data_and_unusual_output_names() {
        assert_eq!(quote("屏幕 \"\\\n\r\t$"), r#""屏幕 \"\\\n\r\t\$""#);
        assert_eq!(key("DP-1"), "DP-1");
        assert_eq!(key("power-profiles"), "power-profiles");
        assert_eq!(key("in"), r#""in""#);
        assert_eq!(key("显示器.${name}"), r#""显示器.\${name}""#);
    }
}
