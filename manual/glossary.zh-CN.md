# 中英文术语表

[English](glossary.md) · [手册首页](README.zh-CN.md) · [模块索引](modules/README.zh-CN.md) · [配置手册](configuration/README.zh-CN.md)

界面文字以简体中文为主。写 TOML 和命令时，使用[模块索引](modules/README.zh-CN.md)中的英文标识符，不随系统语言变化。

| English | 简体中文 | 在 SES 中的含义 |
| --- | --- | --- |
| Desktop shell | 桌面 Shell | 日常使用的顶栏、面板和可选的桌面服务 |
| Compositor | 合成器 | 放置窗口、处理全局快捷键的 Wayland 程序 |
| Output | 显示器 | 合成器提供的显示输出，配置时用它的完整名称 |
| Workspace | 工作区 | 由合成器管理的一组窗口 |
| Bar | 顶栏 | 位于屏幕顶部的一排控件 |
| Panel | 面板 | 通过顶栏、快捷键或命令行打开的界面 |
| Module | 模块 | 可单独配置的功能，可以有顶栏按钮、面板或后台服务 |
| Hub | 信息中心 | 点击时钟打开的面板，可显示日历、媒体和通知 |
| Control center | 控制中心 | 放置固定按钮并收纳顶栏未显示的控件 |
| Application launcher | 应用启动器 | 通过桌面条目查找并启动应用 |
| System tray | 系统托盘 | 显示应用的状态图标和菜单 |
| Clipboard | 剪贴板 | 当前复制的内容。SES 还可以记录复制历史。 |
| On-screen display (OSD) | 屏幕提示 | 音量、静音状态或亮度变化时短暂显示的提示 |
| Layer surface | 图层表面 | 用来显示顶栏、壁纸等桌面内容的 Wayland 表面 |
| Hot reload | 热重载 | 保存配置文件后，无需重启 SES 即可应用修改 |
| Configuration examples | 配置示例 | 可直接使用的文件，或可合并到现有配置的片段 |
| Troubleshooting | 故障排查 | 根据观察到的现象查找解决办法 |
| CLI | 命令行 | `ses` 命令及其子命令 |
| IPC | 进程间通信 | 命令行和其他客户端使用的本地通信接口 |
| Topic | 订阅主题 | 一类服务状态，例如 `ses subscribe audio` 中的 `audio` |
| Preset | 预设配色 | 通过 `theme.preset` 选择的内置配色 |
