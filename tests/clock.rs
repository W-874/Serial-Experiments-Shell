use ses::{
    backend::{Mock, compositor::Desktop},
    config::{Config, Module},
    preview,
    ui::{Action, Shell},
};

#[test]
fn expanded_date_gets_its_own_hit_area_after_a_format_change() {
    let cfg = Config::parse("version=2\nlayout.center=['clock']").unwrap();
    let mut shell = Shell::new(cfg, Mock::default(), preview::time());
    let desktop = Desktop::default();
    let clock = |s: &Shell| {
        let layout = s.layout("A", 1024, &desktop);
        let rect = layout.slot(Module::Clock).unwrap();
        let frame = s.bar("A", 1024, &desktop, &layout, None);
        assert_eq!(
            frame.find(&Action::Entry(Module::Clock)).unwrap().rect,
            rect
        );
        assert!((rect.cx() - 512).abs() <= 1);
        rect.w
    };
    let short = clock(&shell);
    shell.reload(Config::parse("version=2\nmodules.clock.format='%F %a %H:%M:%S'").unwrap());
    assert!(clock(&shell) > short);
}
