use super::{
    desktop::{fixture, locales},
    exec::{Target, argv},
    *,
};

const APP: &str = "[Desktop Entry]\nType=Application\nName=Editor\nExec=writer\n";

#[test]
fn localization_visibility_and_explicit_actions() {
    assert_eq!(
        locales("sr_RS.UTF-8@latin"),
        ["sr_RS@latin", "sr_RS", "sr@latin", "sr"]
    );
    assert!(locales("C.UTF-8").is_empty());
    let item = fixture(&format!(
        "{APP}{}",
        r#"Name[zh]=编辑器
Name[zh_CN]=编辑器\s测试
Comment=Write
Comment[zh]=简体中文
Icon=editor
OnlyShowIn=lab;
NotShowIn=other;
Actions=Write;Missing;Empty;Broken;
[Desktop Action Write]
Name=New
Name[zh]=新建
Exec=writer --new %c
[Desktop Action Empty]
Exec=writer --empty
[Desktop Action Broken]
Name=Broken
Exec=writer %Q
[Desktop Action Ignored]
Name=Ignored
Exec=writer --ignored
"#
    ))
    .unwrap();
    assert_eq!(item.name, "编辑器 测试");
    assert_eq!(item.description, "简体中文");
    assert_eq!(item.icon.as_deref(), Some("editor"));
    assert_eq!(item.actions.len(), 1);
    assert_eq!(item.actions[0].name, "新建");
    let Target::Direct { args, .. } = &item.actions[0].target else {
        panic!()
    };
    assert_eq!(args.as_slice(), ["writer", "--new", "编辑器 测试"]);
    assert!(fixture(&format!("{APP}OnlyShowIn=other;")).is_some());
    for invalid in [
        "Hidden=true",
        "NoDisplay=true",
        "NotShowIn=lab;",
        "OnlyShowIn=elsewhere;",
        "Name=Duplicate",
        "Terminal=maybe",
        "Path=relative",
        "[Desktop Entry]",
    ] {
        assert!(fixture(&format!("{APP}{invalid}")).is_none(), "{invalid}");
    }
}

#[test]
fn dbus_activation_prefers_action_id_and_keeps_only_its_valid_exec() {
    let item = fixture(
        "[Desktop Entry]\nType=Application\nName=Test\nDBusActivatable=true\n\
        Actions=Foo;\n[Desktop Action Foo]\nName=Label\nExec=fallback\n",
    )
    .unwrap();
    assert!(matches!(
        item.target,
        Target::Bus {
            action: None,
            fallback: None,
            ..
        }
    ));
    assert!(matches!(&item.actions[0].target,
        Target::Bus { destination, action: Some(key), fallback: Some(command) }
        if destination == "org.test.Sample" && key == "Foo"
            && matches!(&**command, Target::Direct { args, .. } if args.as_slice() == ["fallback"])));
}

#[test]
fn exec_is_argv_with_single_pass_expansion_and_no_files() {
    let path = Path::new("/fixture/some app.desktop");
    let args = argv(
        r#""/app path/tool" "a b" "" --name=%c %% %i %k %U %d"#,
        "张 %k ; $(fake)",
        Some("icon name"),
        path,
    )
    .unwrap();
    assert_eq!(
        args,
        [
            "/app path/tool",
            "a b",
            "",
            "--name=张 %k ; $(fake)",
            "%",
            "--icon",
            "icon name",
            "/fixture/some app.desktop",
        ]
    );
    for code in ["%f", "%F", "%u", "%U", "%v", "%m", "%N", "%i"] {
        assert_eq!(
            argv(&format!("run {code}"), "名", None, path).unwrap(),
            ["run"]
        );
    }
    for invalid in [
        "",
        "%c",
        "env=bad x",
        "./exec",
        "run %Z",
        "run %",
        "run %f %U",
        "run x%i",
        "run --open=%F",
        "run \"%U\"",
        "run \"oops",
        "run x;y",
        "run a | other",
        "run $(other)",
        "run >target",
    ] {
        assert!(argv(invalid, "Editor", None, path).is_none(), "{invalid}");
    }
}

#[test]
fn exact_name_then_alias_then_frequency_and_multi_term_search() {
    let entries = [
        format!("{APP}Keywords=studio;书写;"),
        APP.replace("Editor", "Studio"),
        APP.replace("Editor", "Video Studio"),
    ]
    .iter()
    .map(|e| fixture(e).unwrap())
    .collect();
    let index = Index {
        entries,
        changes: None,
        settings: Settings::default(),
        busy: Arc::default(),
    };
    assert_eq!(index.search("studio")[0], 1);
    assert_eq!(index.search("书写 ed"), [0]);
    assert_eq!(index.search("vstu"), [2]);
    assert!(index.search("unavailable").is_empty());
    assert_eq!(index.search(""), [0, 1, 2]);
}
