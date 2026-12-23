use super::{
    protocol::{Item, Layout},
    watcher::registration,
};
use crate::backend::native::radio::fixtures::value;
use dbus::{
    Message,
    arg::{PropMap, Variant},
};

fn message() -> Message {
    Message::new_signal("/Fixture", "org.example.Fixture", "Data").unwrap()
}

#[test]
fn normalize_registration_without_trusting_invalid_addresses() {
    assert_eq!(
        registration("org.example.Note", None),
        Some(("org.example.Note", "/StatusNotifierItem"))
    );
    assert_eq!(
        registration(":1.30/custom", None),
        Some((":1.30", "/custom"))
    );
    assert_eq!(
        registration("/custom", Some(":1.30")),
        Some((":1.30", "/custom"))
    );
    for value in [
        "/custom",
        "",
        "bad",
        "org.example.Note/../bad",
        "org.freedesktop.DBus",
        "invalid\0",
    ] {
        assert!(registration(value, None).is_none());
    }
}

#[test]
fn pixmaps_are_argb_premultiplied_bounded_and_attention_aware() {
    let map = PropMap::from([
        ("Id".into(), value("Application".to_owned())),
        ("IconName".into(), value("../private".to_owned())),
        ("Status".into(), value("NeedsAttention".to_owned())),
        (
            "IconPixmap".into(),
            value(vec![(1i32, 1i32, vec![255u8, 0, 255, 0])]),
        ),
        (
            "AttentionIconPixmap".into(),
            value(vec![
                (i32::MAX, i32::MAX, vec![]),
                (32, 32, vec![0u8]),
                (128, 64, [128u8, 255, 64, 0].repeat(128 * 64)),
            ]),
        ),
    ]);
    let item = Item::parse(&mut message().append1(map).iter_init()).unwrap();
    assert!(item.display.attention);
    assert!(item.display.icon_name.is_empty());
    assert_eq!(item.display.title, "Application");
    let pixels = item.display.icon.unwrap().0;
    assert_eq!((pixels.width(), pixels.height()), (64, 32));
    assert_eq!(&pixels.data()[..4], &[128, 32, 0, 128]);
}

type Row = Variant<(i32, PropMap, Vec<Variant<u32>>)>;

fn row(id: i32, label: &str, mut map: PropMap) -> Row {
    map.insert("label".into(), value(label.to_owned()));
    Variant((id, map, vec![]))
}

fn layout(rows: Vec<Row>) -> Option<Layout> {
    Layout::parse(
        &mut message()
            .append2(1u32, (0i32, PropMap::new(), rows))
            .iter_init(),
    )
}

#[test]
fn a_single_menu_page_preserves_ids_and_accessibility() {
    let rows = layout(vec![
        row(
            10,
            "_Resume__here",
            PropMap::from([
                ("toggle-type".into(), value("checkmark".to_owned())),
                ("toggle-state".into(), value(1i32)),
            ]),
        ),
        row(
            11,
            "hidden",
            PropMap::from([("visible".into(), value(false))]),
        ),
        row(
            12,
            "",
            PropMap::from([("type".into(), value("separator".to_owned()))]),
        ),
        row(
            13,
            "_More",
            PropMap::from([("children-display".into(), value("submenu".to_owned()))]),
        ),
        row(
            14,
            "disabled",
            PropMap::from([("enabled".into(), value(false))]),
        ),
        row(15, "", PropMap::new()),
    ])
    .unwrap()
    .rows;
    assert_eq!(
        rows.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
        [10, 12, 13, 14]
    );
    assert_eq!(rows[0].1.label, "Resume_here");
    assert_eq!(rows[0].1.checked, Some(true));
    assert!(!rows[1].1.enabled && rows[1].1.separator);
    assert!(rows[2].1.submenu && !rows[3].1.enabled);
    assert!(
        layout(vec![
            row(9, "A", PropMap::new()),
            row(9, "B", PropMap::new())
        ])
        .is_none()
    );
    assert!(layout(vec![row(0, "loop", PropMap::new())]).is_none());
    assert_eq!(
        layout(
            (1..=200)
                .map(|i| row(i, "visible", PropMap::new()))
                .collect()
        )
        .unwrap()
        .rows
        .len(),
        128
    );
}

#[test]
fn high_resolution_pixmaps_are_filtered_cached_and_bounded() {
    let parse = |side: i32, red| {
        let map = PropMap::from([
            ("Id".into(), value("large".to_string())),
            (
                "IconPixmap".into(),
                value(vec![(
                    side,
                    side,
                    [255u8, red, 0, 0, 255, 0, 0, 0].repeat(side as usize * side as usize / 2),
                )]),
            ),
        ]);
        Item::parse(&mut message().append1(map).iter_init())
            .unwrap()
            .display
            .icon
    };
    for side in [512, 1024] {
        let image = parse(side, 255).unwrap();
        assert_eq!(image.0.width(), 64);
        assert_eq!(&image.0.data()[..4], &[128, 0, 0, 255]);
        assert!(std::sync::Arc::ptr_eq(
            &image.0,
            &parse(side, 255).unwrap().0
        ));
        assert_ne!(image, parse(side, 0).unwrap());
    }
    assert!(parse(1026, 255).is_none());
}
