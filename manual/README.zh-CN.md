# Serial Experiments Shell

[English](README.md) · [安装](getting-started/README.zh-CN.md) · [快速开始](getting-started/tutorial.zh-CN.md) · [配置手册](configuration/README.zh-CN.md) · [全部字段](configuration/fields.zh-CN.md)

[锁屏与登录](integration/authentication.zh-CN.md)

SES 是一个模块化的 Wayland 桌面 Shell。顶栏显示工作区、当前窗口和常用的系统控件。点击时钟可以查看日历、控制媒体播放。习惯用别的顶栏也没关系，SES 的面板可以单独用快捷键打开。

![Sway 上的默认顶栏与日历](../assets/screenshots/live-calendar.png)

[截图库](gallery.zh-CN.md) · [内置配色](integration/palettes.zh-CN.md) · [桌面兼容性与常见问题](overview.zh-CN.md)

## 试一试

[安装 SES](getting-started/README.zh-CN.md) 后，在 niri、Sway 等支持 layer-shell 的 Wayland 桌面里打开终端，运行 `ses daemon`。点击顶栏时钟打开日历，按 Esc 关闭。

启用 Nix flakes 后，可以直接运行这个开发分支。

```sh
nix run github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability -- daemon
```

[快速开始](getting-started/tutorial.zh-CN.md)介绍如何修改第一项配置和退出 SES。桌面上已有顶栏的用户可以直接看[保留 Waybar、DMS 或 Noctalia](getting-started/migration.zh-CN.md)。

## 配置桌面

- [编辑 config.toml](configuration/README.zh-CN.md) · [调整顶栏布局](modules/bar.zh-CN.md) · [使用面板](modules/panels.zh-CN.md) · [设置多显示器](modules/display.zh-CN.md)
- [查找功能](modules/README.zh-CN.md) · [设置自启动](getting-started/autostart.zh-CN.md) · [绑定快捷键](integration/compositors.zh-CN.md) · [使用 NixOS 和 Home Manager](integration/nix.zh-CN.md)
- [直接套用配置示例](configuration/cookbook.zh-CN.md) · [更换字体和配色](integration/themes.zh-CN.md) · [查阅 TOML 字段](configuration/fields.zh-CN.md)
- [命令行](integration/cli.zh-CN.md) · [IPC 与脚本](integration/ipc.zh-CN.md) · [环境变量](integration/environment.zh-CN.md)

## 帮助与项目资料

[故障排查](getting-started/troubleshooting.zh-CN.md) · [隐私](security.zh-CN.md) · [中英文术语表](glossary.zh-CN.md) · [开发指南](development/README.zh-CN.md) · [更新日志](../CHANGELOG.zh-CN.md) · [许可与署名](development/provenance.zh-CN.md)

本手册对应当前源码。首个发布版的文档见 [v0.1.0 手册](https://github.com/W-874/Serial-Experiments-Shell/blob/v0.1.0/manual/README.zh-CN.md)。
