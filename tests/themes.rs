//! No font discovery, compositor or native services required.
use ses::config::{Color, Config, Theme};

#[test]
fn all_presets_resolve_and_only_change_colors() {
    let expected = [
        ("ses", 0x000000, 0x7dcfff),
        ("material-3", 0x141218, 0xd0bcff),
        ("catppuccin-latte", 0xeff1f5, 0x8839ef),
        ("catppuccin-frappe", 0x303446, 0x8caaee),
        ("catppuccin-macchiato", 0x24273a, 0x8aadf4),
        ("catppuccin-mocha", 0x1e1e2e, 0x89b4fa),
        ("tokyo-night", 0x1a1b26, 0x7aa2f7),
        ("tokyo-night-storm", 0x24283b, 0x7aa2f7),
        ("tokyo-night-moon", 0x222436, 0x82aaff),
        ("tokyo-night-day", 0xe1e2e7, 0x3760bf),
    ];
    assert_eq!(Theme::presets().collect::<Vec<_>>(), expected.map(|e| e.0));
    let original = Theme::default();
    assert_eq!(original, Theme::from_preset("ses").unwrap());
    for (id, base, accent) in expected {
        let t = Theme::from_preset(id).unwrap();
        assert_eq!(t.preset, id);
        assert_eq!(t.background, Color(base));
        assert_eq!(t.accent, Color(accent));
        assert_eq!(t.font, original.font);
        assert_eq!(t.icon_font, original.icon_font);
        assert_eq!(t.cjk_font, original.cjk_font);
        assert_eq!(t.media_cover, None);
        assert_eq!(t.radius, 0);
        assert_eq!(t.colors().len(), 13);
        let mut cfg = Config::parse(&format!("[theme]\npreset = '{id}'")).unwrap();
        assert_eq!(cfg.theme, t);
        cfg.theme = original.clone();
        assert_eq!(cfg, Config::default());
    }
}

#[test]
fn explicit_flat_values_override_palette_even_when_equal_to_ses_defaults() {
    let cfg = Config::parse(
        r##"
        [theme]
        preset = "catppuccin-mocha"
        background = "#000000"
        accent = "#7DCFFF"
        onAccent = "#000000"
        font = "Example"
        [theme.palette]
        accent = "#000000"
        surface = "#010203"
        onAccent = "#FFFFFF"
        success = "#90ff90"
    "##,
    )
    .unwrap();
    let t = cfg.theme;
    assert_eq!(t.font, "Example");
    assert_eq!(t.background, Color(0));
    assert_eq!(t.accent, Theme::default().accent);
    assert_eq!(t.on_accent, Color(0));
    assert_eq!(t.surface, Color(0x010203));
    assert_eq!(t.success, Color(0x90ff90));
    assert_eq!(t.foreground, Color(0xcdd6f4));
    assert_eq!(t.colors()["onAccent"].to_string(), "#000000");
    assert_eq!(t.accent.to_string(), "#7dcfff");
}

#[test]
fn old_light_config_inherits_new_roles_without_carrying_black_surfaces() {
    let cfg = Config::parse(
        r##"
        [theme]
        background = "#ffffff"
        foreground = "#111111"
        secondary = "#555555"
        hover = "#eeeeee"
        track = "#aaaaaa"
        accent = "#1244a5"
        onAccent = "#ffffff"
        danger = "#9f2121"
    "##,
    )
    .unwrap();
    let t = cfg.theme;
    assert_eq!(t.surface, t.background);
    assert_eq!(t.border, t.track);
    assert_eq!(t.success, t.accent);
    assert_eq!(t.warning, t.danger);
}

#[test]
fn reject_invalid_patches_and_low_contrast_after_resolution() {
    for (source, detail) in [
        ("preset = 'typo'", "theme.preset"),
        ("preset = ''", "theme.preset"),
        ("palette.acent = '#0055ff'", "acent"),
        ("palette.font = 'x'", "font"),
        ("palette.accent = '#ABC'", "expected #RRGGBB"),
        ("palette.foreground = '#abcdff00'", "expected #RRGGBB"),
        ("palette.warning = '#151515'", "warning/background"),
        ("palette.surface = '#ffffff'", "foreground/surface"),
        (
            "preset = 'tokyo-night'\nonAccent = '#dddddd'",
            "accent/onAccent",
        ),
        (
            "preset = 'material-3'\nhover = '#ffffff'",
            "foreground/hover",
        ),
        (
            "preset = 'catppuccin-latte'\naccent = '#eeeeee'",
            "accent/onAccent",
        ),
        ("preset = 'tokyo-night-day'\niconFont = ''", "iconFont"),
        ("preset = 'material-3'\nradius = 4", "theme.radius"),
    ] {
        let err = Config::parse(&format!("[theme]\n{source}")).unwrap_err();
        assert!(err.contains(detail), "Expected {detail}: {err}");
    }
}
