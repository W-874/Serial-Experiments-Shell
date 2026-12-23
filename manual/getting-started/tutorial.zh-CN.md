# 快速开始

[English](tutorial.md) · [手册首页](../README.zh-CN.md) · [安装](README.zh-CN.md) · [保留 Waybar](#保留-waybar) · [故障排查](troubleshooting.zh-CN.md)

在 Wayland 桌面里打开终端。下文的命令适用于 sh、Bash、zsh 和 fish。桌面上已经有顶栏的话，可以直接跳到[保留 Waybar](#保留-waybar)，单独试用一个面板。

## 启动 SES

已经看到 SES 顶栏了？点击时钟打开日历，然后跳到[把顶栏调高一点](#把顶栏调高一点)。

[安装好 SES](README.zh-CN.md) 后，运行

```sh
ses daemon
```

如果用的是 Nix，开启 flakes 后也可以直接运行发布版，省去安装这一步。

```sh
nix run github:W-874/Serial-Experiments-Shell/feat/m6-2-declarative-configuration -- daemon
```

SES 会在前台运行，先别关掉这个终端。没有配置文件时，屏幕顶部会出现默认顶栏。点击时间打开日历，按 Esc 关闭面板。点击扬声器可以打开音量面板。

![在 Sway 上点击顶栏时钟，日历显示在时钟下方](../../assets/screenshots/live-calendar.png)

顶栏显示的内容随设备而变化。比如台式机上可能没有电池图标。太阳图标呈灰色时，表示当前读不到背光亮度。面板文字目前以简体中文为主。

## 把顶栏调高一点

用编辑器新建 `~/.config/ses/config.toml`。如果目录还不存在，可以先运行

```sh
mkdir -p ~/.config/ses
```

想要高一点的时钟栏，可以保存下面的内容。已有 `[layout]` 时只改 `height` 那一行。

```toml
[layout]
height = 32
center = ["clock"]
```

保存后顶栏就会变成 32 个逻辑像素高。使用 Home Manager 时修改 `programs.ses.settings.layout.height`。

## 退出或随桌面启动

在同一桌面另开一个终端，运行

```sh
ses quit
```

如果刚才用 `nix run` 启动，其他命令也用同样的前缀。

```sh
nix run github:W-874/Serial-Experiments-Shell/feat/m6-2-declarative-configuration -- quit
```

想每天使用 SES，可以让它[随桌面启动](autostart.zh-CN.md)。接下来还可以[调整顶栏布局](../modules/bar.zh-CN.md)、[换个配色](../integration/palettes.zh-CN.md)，或[绑定快捷键](../integration/compositors.zh-CN.md)。

## 保留 Waybar

已经在用 Waybar、DMS 或 Noctalia，可以保留原来的顶栏，单独用 SES 的面板。如果当前 Wayland 会话中已经运行了 SES，先退出这个实例。

还没[安装 SES](README.zh-CN.md) 的话，也可以用启用了 flakes 的 Nix。把两个终端里命令开头的 `ses` 都换成 `nix run github:W-874/Serial-Experiments-Shell/feat/m6-2-declarative-configuration --`。

把下面的内容另存为 `~/.config/ses/panels.toml`。目录不存在时先创建。单独用一份文件，不会改动日常的顶栏布局。

```toml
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

按 Esc 关闭面板。只读模式下可以查看设备、搜索应用。要调节音量或启动应用，退出 SES 后去掉 `--read-only` 再运行。想长期保留这套搭配，可以继续看[与其他桌面组件共用](migration.zh-CN.md)。
