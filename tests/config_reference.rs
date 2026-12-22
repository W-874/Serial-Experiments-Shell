//! Keep the values shown in the generated reference in step with the parser.
use ses::config::{Config, Module};

#[test]
fn expanded_defaults_match_omitted_settings() {
    let source = include_str!("../examples/configs/defaults.toml");
    assert_eq!(Config::parse(source).unwrap(), Config::default());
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
    for &module in Module::ALL {
        assert_eq!(
            config.enabled(module),
            matches!(module, Module::Clock | Module::Calendar),
            "{}",
            module.id()
        );
    }
}
