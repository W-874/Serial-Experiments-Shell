# Glossary

[简体中文](glossary.zh-CN.md) · [Manual](README.md) · [Features](modules/README.md) · [Configuration](configuration/README.md)

The interface uses Simplified Chinese for most labels. Use the English IDs in the [module index](modules/README.md) for TOML and commands, regardless of your locale.

| English | 简体中文 | Meaning in SES |
| --- | --- | --- |
| Desktop shell | 桌面 Shell | The bar, panels and optional desktop services you interact with |
| Compositor | 合成器 | The Wayland program that places windows and handles global shortcuts |
| Output | 显示器 | A display advertised by the compositor, identified by its exact output name |
| Workspace | 工作区 | A group of windows managed by the compositor |
| Bar | 顶栏 | The row along the top edge of an output |
| Panel | 面板 | A view opened from the bar, a shortcut or the CLI |
| Module | 模块 | A configurable feature, which may have a button, a panel or a background role |
| Hub | 信息中心 | The clock panel with the calendar, media and notifications |
| Control center | 控制中心 | A panel with pinned buttons and controls that do not appear on the bar |
| Application launcher | 应用启动器 | Search and start applications from desktop entries |
| System tray | 系统托盘 | Application status icons and their menus |
| Clipboard | 剪贴板 | The current selection. SES can optionally keep a history of copies. |
| On-screen display (OSD) | 屏幕提示 | A brief indicator for a volume, mute or brightness change |
| Layer surface | 图层表面 | A Wayland surface for desktop content such as the bar or wallpaper |
| Hot reload | 热重载 | Applying a saved configuration while SES keeps running |
| Configuration examples | 配置示例 | Complete files or snippets you can merge into your own settings |
| Troubleshooting | 故障排查 | Help organized by the symptom you see |
| CLI | 命令行 | The `ses` command and its subcommands |
| IPC | 进程间通信 | The local interface used by the CLI and other clients |
| Topic | 主题名 | A named stream of service state, such as `audio` in `ses subscribe audio` |
| Preset | 预设配色 | A built-in color scheme selected by `theme.preset` |
