# Serial Experiments Shell

[English](README.md) · [中文 Wiki](https://github.com/W-874/Serial-Experiments-Shell/wiki/Home-zh-CN) · [安装](manual/getting-started/README.zh-CN.md) · [快速开始](manual/getting-started/tutorial.zh-CN.md) · [配置手册](manual/configuration/README.zh-CN.md) · [下载](https://github.com/W-874/Serial-Experiments-Shell/releases)

[可选的 Wayland 锁屏与 greetd 登录界面](manual/integration/authentication.zh-CN.md)

Serial Experiments Shell（SES）是一个轻量、模块化的 Linux Wayland 桌面 Shell。你可以把它用作日常桌面 Shell，也可以在顶栏只留一个时钟，或继续用 Waybar，按快捷键调出 SES 的音量面板。窗口布局、显示器排列和全局快捷键仍由合成器管理。

![Sway 下的 SES，点击顶栏时钟后展开日历](assets/screenshots/live-calendar.png)

[查看其他布局和面板](manual/gallery.zh-CN.md) · [浏览十套内置配色](manual/integration/palettes.zh-CN.md)

## 启动 SES

[安装 SES](manual/getting-started/README.zh-CN.md) 后，在 niri、Sway 等支持 layer-shell 的 Wayland 会话中打开终端，运行以下命令。

```sh
ses daemon
```

点击时钟打开日历，点击扬声器选择音频设备。按 Esc 关闭面板。SES 会占用当前终端，想退出时，在同一会话另开终端运行 `ses quit`。

启用 Nix flakes 后，可以直接试用本文介绍的开发版。

```sh
nix run github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability -- daemon
```

长期使用可参考 [NixOS 和 Home Manager](manual/integration/nix.zh-CN.md) 或 [Cargo 安装方法](manual/getting-started/README.zh-CN.md)。SES 用 Rust 编写，由 CPU 绘制界面，字体取自系统。面板文字目前以简体中文为主，除正文字体和图标字体外，还需要安装中文字体。

## 调整顶栏

本分支使用[新版声明式配置](manual/configuration/README.zh-CN.md)，正式版 v0.1.0 仍使用旧语法。把下面的内容保存到 `~/.config/ses/config.toml` 就能得到精简顶栏。

```toml
version = 2
[layout]
left = ["workspaces"]
center = ["clock"]
right = ["audio", "battery"]
```

需要完整桌面时，可以用 [daily.toml](examples/daily.toml)，也可以在 [Home Manager 模块](examples/nix/daily-shell/ses.nix)中选 `inputs.ses.presets.daily`。这套预设会接收通知和托盘图标，在内存中保留剪贴板历史，并记录应用启动次数。换壁纸直接运行 `ses wallpaper set ~/Pictures/lake.jpg` 即可。

![没有电池的电脑上，顶栏只显示工作区、时间和音量](assets/screenshots/live-minimal.png)

## 日常使用

- 让 SES [随桌面启动](manual/getting-started/autostart.zh-CN.md)，在 [niri 或 Sway 里绑定快捷键](manual/integration/compositors.zh-CN.md)。
- [启动应用](manual/modules/launcher.zh-CN.md)、[切换音频设备](manual/modules/audio.zh-CN.md)、[控制媒体播放](manual/modules/media.zh-CN.md)，或[连接 Wi-Fi 和蓝牙设备](manual/modules/radios.zh-CN.md)。
- [通知](manual/modules/notifications.zh-CN.md)、[系统托盘](manual/modules/tray.zh-CN.md)、[剪贴板历史](manual/modules/clipboard.zh-CN.md)、[壁纸和屏幕提示](manual/modules/display.zh-CN.md)、[电源模式](manual/modules/power.zh-CN.md)默认关闭。需要哪项就开哪项。
- 查阅 [TOML 字段](manual/configuration/fields.zh-CN.md)、[配置示例](manual/configuration/cookbook.zh-CN.md)、[命令行用法](manual/integration/cli.zh-CN.md)或[脚本与 IPC](manual/integration/ipc.zh-CN.md)。

[手册](manual/README.zh-CN.md)对应当前分支，公开 Wiki 可能仍在介绍旧版本。使用首个发布版时也可以查阅 [v0.1.0 随附手册](https://github.com/W-874/Serial-Experiments-Shell/blob/v0.1.0/manual/README.zh-CN.md)。遇到图标缺失、文字显示为方框或服务无法连接，见[故障排查](manual/getting-started/troubleshooting.zh-CN.md)。

## 参与项目

[开发指南](manual/development/README.zh-CN.md) · [参与贡献](CONTRIBUTING.zh-CN.md) · [更新日志](CHANGELOG.zh-CN.md) · [反馈问题](https://github.com/W-874/Serial-Experiments-Shell/issues)

SES 采用 [GPL-3.0-or-later](LICENSE) 许可证。配色、图标和截图的授权与署名见[第三方声明](THIRD_PARTY_NOTICES.md)。
