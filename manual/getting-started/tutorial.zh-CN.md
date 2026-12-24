# 快速开始

[English](tutorial.md) · [手册首页](../README.zh-CN.md) · [安装](README.zh-CN.md) · [保留 Waybar](#保留-waybar) · [故障排查](troubleshooting.zh-CN.md)

在 Wayland 桌面里打开终端。下文的命令适用于 sh、Bash、zsh 和 fish。桌面上已经有顶栏的话，可以直接跳到[保留 Waybar](#保留-waybar)，单独试用一个面板。

## 启动 SES

已经看到 SES 顶栏了？点击时钟打开日历，然后跳到[把顶栏调高一点](#把顶栏调高一点)。

[安装好 SES](README.zh-CN.md) 后，运行

```sh
ses daemon
```

启用 Nix flakes 后，也可以直接运行对应的开发版，无需安装。

```sh
nix run github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability -- daemon
```

SES 会在前台运行，先别关掉这个终端。没有配置文件时，屏幕顶部会出现默认顶栏。点击时间打开日历，按 Esc 关闭面板。点击扬声器可以打开音量面板。

![在 Sway 上点击顶栏时钟，日历显示在时钟下方](../../assets/screenshots/live-calendar.png)

没有电池和背光设备的台式机上，电量和亮度按钮都会隐藏。用 USB 网卡上网时，即使 Wi-Fi 关闭也能看到有线连接。面板文字目前以简体中文为主。

## 把顶栏调高一点

打开 `~/.config/ses/config.toml` 所在目录。如果目录还不存在，可以先运行

```sh
mkdir -p ~/.config/ses
```

想保留默认按钮，可以先用 `ses config init` 新建完整配置，再改 `[layout]` 下的 `height`。只想显示时钟的话，把下面的内容保存到 `~/.config/ses/config.toml` 即可。

```toml
version = 2
[layout]
height = 32
center = ["clock"]
```

保存后，32 个逻辑像素高的顶栏上只显示时钟。用 Home Manager 时，修改 `programs.ses.settings.layout.height` 并重新应用配置。

## 退出或随桌面启动

在同一桌面另开一个终端，运行

```sh
ses quit
```

如果刚才用 `nix run` 启动，其他命令也用同样的前缀。

```sh
nix run github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability -- quit
```

想每天使用 SES，可以让它[随桌面启动](autostart.zh-CN.md)。接下来还可以[调整顶栏布局](../modules/bar.zh-CN.md)、[换个配色](../integration/palettes.zh-CN.md)，或[绑定快捷键](../integration/compositors.zh-CN.md)。

## 保留 Waybar

已经在用 Waybar、DMS 或 Noctalia，可以保留原来的顶栏，单独用 SES 的面板。如果当前 Wayland 会话中已经运行了 SES，先退出这个实例。

还没[安装 SES](README.zh-CN.md) 的话，也可以用启用了 flakes 的 Nix。把两个终端里命令开头的 `ses` 都换成 `nix run github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability --`。

把下面的内容另存为 `~/.config/ses/panels.toml`。目录不存在时先创建。单独用一份文件，不会改动日常的顶栏布局。

```toml
version = 2
modules.audio.enable = true
layout.enable = false
```

用这份配置启动 SES。

```sh
ses daemon --read-only --config ~/.config/ses/panels.toml
```

此时桌面上不会多出顶栏。另开一个终端，试着打开音量面板。

```sh
ses open audio
```

按 Esc 关闭面板。要调节音量，先运行 `ses quit`，再去掉 `--read-only` 重新启动。想长期保留这套搭配，可以继续看[与其他桌面组件共用](migration.zh-CN.md)。
