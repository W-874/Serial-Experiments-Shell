//! Keep the values shown in the generated reference in step with the parser.
use serde::de::{
    Deserialize, Deserializer, IntoDeserializer, Visitor,
    value::{Error, MapDeserializer},
};
use ses::config::{Config, Module};
use std::collections::BTreeSet;

#[test]
fn expanded_defaults_match_omitted_settings() {
    let source = include_str!("../examples/configs/defaults.toml");
    let defaults = Config::parse(source).unwrap();
    assert_eq!(
        Config::parse(include_str!("fixtures/defaults-v1.toml")).unwrap(),
        Config::default()
    );
    assert_eq!(
        Config::load(
            std::path::Path::new("tests/fixtures/no-such-config.toml"),
            true
        )
        .unwrap(),
        defaults
    );
    assert_eq!(ses::config::defaults().unwrap(), source);
    assert_eq!(include_str!("../examples/declarative/default.toml"), source);
    assert!(!Config::parse("").unwrap().bar.enable);
    assert!(defaults.theme.media_cover.is_none());
    assert!(defaults.wallpaper.image.is_none());
    assert!(defaults.extensions.nearby.snapshot.is_none());
    assert!(!defaults.enabled(Module::Nearby));
}

// Ask the compiled Serde implementation which names it accepts at one path.
// Stop as soon as we reach that record. No defaults, assets or valid sibling
// values are needed to inspect the next level.
struct Probe<'a> {
    path: &'a [&'static str],
    fields: &'a mut Vec<&'static str>,
}

impl<'de> IntoDeserializer<'de, Error> for Probe<'_> {
    type Deserializer = Self;
    fn into_deserializer(self) -> Self {
        self
    }
}

impl<'de> Deserializer<'de> for Probe<'_> {
    type Error = Error;

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        if self.path.is_empty() {
            self.fields.extend_from_slice(fields);
            return self.deserialize_any(visitor);
        }
        self.deserialize_map(visitor)
    }

    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        let Some((&key, path)) = self.path.split_first() else {
            return self.deserialize_any(visitor);
        };
        let value = Probe {
            path,
            fields: self.fields,
        };
        visitor.visit_map(MapDeserializer::new(std::iter::once((key, value))))
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_some(self)
    }

    fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Error> {
        Err(serde::de::Error::custom("end of probe"))
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 char str string bytes
        byte_buf unit unit_struct newtype_struct seq tuple tuple_struct enum
        identifier ignored_any
    }
}

fn collect_fields(path: &mut Vec<&'static str>, paths: &mut BTreeSet<String>) {
    let mut fields = Vec::new();
    match path.as_slice() {
        // Maps take dynamic keys instead of a fixed list of struct fields.
        ["modules"] => fields.extend(Module::ALL.iter().map(|m| m.id())),
        ["outputs"] => fields.push("<name>"),
        _ => {
            let _ = Config::deserialize(Probe {
                path,
                fields: &mut fields,
            });
        }
    }
    if fields.is_empty() {
        paths.insert(path.join("."));
    }
    for field in fields {
        path.push(field);
        collect_fields(path, paths);
        path.pop();
    }
}

#[test]
fn both_references_cover_exactly_the_compiled_fields() {
    let mut expected = BTreeSet::new();
    collect_fields(&mut Vec::new(), &mut expected);
    // Expose the default module flag independently of Nearby's second gate.
    let mut config = Config::default();
    config.extensions.nearby.enable = true;
    for page in [
        include_str!("../manual/configuration/fields.md"),
        include_str!("../manual/configuration/fields.zh-CN.md"),
    ] {
        let mut found = BTreeSet::new();
        for row in page.lines().filter_map(|line| line.strip_prefix("| `")) {
            let (path, rest) = row.split_once('`').unwrap();
            assert!(
                found.insert(path.to_owned()),
                "duplicate reference to {path}"
            );
            if let Some(id) = path.strip_prefix("modules.") {
                let enabled = config.enabled(Module::parse(id).unwrap());
                assert!(
                    rest.starts_with(&format!(" | `bool` | `{enabled}` |")),
                    "{path}"
                );
            }
        }
        assert_eq!(found, expected);
    }
}

#[test]
fn all_cookbook_recipes_load() {
    let mut count = 0;
    for entry in std::fs::read_dir("examples/configs").unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "toml") {
            Config::load(&path, false).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
            count += 1;
        }
    }
    assert!(count >= 13);
}

#[test]
fn clock_recipe_only_keeps_the_clock_and_its_calendar() {
    let config = Config::parse(include_str!("../examples/configs/clock.toml")).unwrap();
    assert!(config.clock_calendar());
    for &module in Module::ALL {
        assert_eq!(
            config.enabled(module),
            module == Module::Clock,
            "{}",
            module.id()
        );
    }
}

fn cli<const N: usize>(args: [&str; N]) -> Result<String, String> {
    ses::config::command(args.map(str::to_owned).into_iter())
}

#[test]
fn offline_presets_export_the_same_settings() {
    let names = cli(["presets"]).unwrap();
    assert_eq!(
        names.lines().collect::<Vec<_>>(),
        [
            "default",
            "minimal",
            "clock",
            "standalone",
            "daily",
            "lowMemory",
            "multiMonitor"
        ]
    );
    for name in names.lines() {
        let text = cli(["defaults", "--preset", name]).unwrap();
        assert_eq!(
            text,
            cli(["defaults", "--format", "toml", "--preset", name]).unwrap()
        );
        let cfg = Config::parse(&text).unwrap();
        assert!(cfg.resolved.declarative);
        let doc = toml::from_str::<toml::Table>(&text).unwrap();
        assert_eq!(doc["version"].as_integer(), Some(2));
        let json = cli(["defaults", "--preset", name, "--format", "json"]).unwrap();
        let settings = serde_json::from_str::<toml::Table>(&json).unwrap();
        assert_eq!(doc, settings, "{name}");
        assert_eq!(
            Config::parse(&toml::to_string(&settings).unwrap()).unwrap(),
            cfg
        );
        let nix = cli(["defaults", "--preset", name, "--format", "nix"]).unwrap();
        let attrs = cli([
            "defaults",
            "--preset",
            name,
            "--format",
            "nix",
            "--settings-only",
        ])
        .unwrap();
        assert!(nix.starts_with("{ ... }:\n") && nix.contains("programs.ses = {"));
        assert!(attrs.starts_with("{\n") && !attrs.contains("programs.ses"));
        let tokens = |s: &str| s.split_whitespace().collect::<String>();
        assert!(tokens(&nix).contains(&format!("settings={};", tokens(&attrs))));
    }
    assert_eq!(
        cli(["defaults"]).unwrap(),
        cli(["defaults", "--preset", "default"]).unwrap()
    );
}

#[test]
fn exports_reject_ambiguous_flags() {
    assert!(cli(["--help"]).unwrap().contains("--settings-only"));
    assert!(
        cli(["show", "--module", "nonexistent"])
            .unwrap_err()
            .contains("clipboard")
    );
    assert!(cli(["show", "--config", "--config"]).is_err());
    assert!(cli(["defaults", "--preset", "other"]).is_err());
    assert!(cli(["defaults", "--format", "yaml"]).is_err());
    assert!(cli(["defaults", "--format", "toml", "--settings-only"]).is_err());
    assert!(cli(["defaults", "--format", "nix", "--format", "json"]).is_err());
    assert!(cli(["defaults", "--preset", "minimal", "--preset", "daily"]).is_err());
    assert!(
        cli(["show", "--config", "a", "--config", "b"])
            .unwrap_err()
            .contains("duplicate")
    );
}
