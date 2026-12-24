# 随桌面启动 SES

[English](autostart.md) · [手册首页](../README.zh-CN.md) · [快捷键](../integration/compositors.zh-CN.md) · [NixOS 与 Home Manager](../integration/nix.zh-CN.md)

最简单的办法是把启动命令写进合成器配置。能在终端里用 `ses daemon` 启动后，先用 `ses quit` 退出，再按下面的例子添加启动项。下次登录桌面时生效。同一显示连接只需一种启动方式。

## niri

在 `~/.config/niri/config.kdl` 顶层添加下面一行，放在 `binds` 外面。

```kdl
spawn-at-startup "ses" "daemon"
```

## Sway

在 `~/.config/sway/config` 里添加下面一行，放在 `bar` 块外。

```sway
exec ses daemon
```

用 `exec` 启动，重新加载 Sway 配置时就不会再启动一次 SES。

如果终端里能用，登录后却看不到顶栏，可以把 `ses` 换成 `command -v ses` 输出的完整路径。niri 直接启动程序时会原样传递引号里的参数。用 `--config` 指定单独的配置文件时，写文件的绝对路径。也可以直接用[默认配置路径](../configuration/README.zh-CN.md)，省去这个参数。

## NixOS 或 Home Manager

已经启用 [SES 模块](../integration/nix.zh-CN.md)的话，在同一处设置 `programs.ses.systemd.enable = true;`。桌面会话需要启动 `graphical-session.target`，并将 `WAYLAND_DISPLAY` 传给用户服务管理器。启用服务后，删除合成器里的 SES 启动项，保留快捷键。

只启用自启动时，NixOS 提供的服务会直接读取个人的 `ses/config.toml`。如果通过 `settings` 或 `configFile` 托管系统配置，服务才会跳过已有个人配置的账户。这时可用 Home Manager 管理服务。一个账户同时登录多个独立图形会话时，建议让各自的合成器启动 SES。

## 为 Cargo 安装的 SES 添加 systemd 用户服务

如果桌面会话管理 `graphical-session.target`，可以让 systemd 在 SES 异常退出后重启它，并通过日志定位问题。从用户服务运行[应用启动器](../modules/launcher.zh-CN.md)时，启动普通应用需要 254 或更高版本的 `systemd-run`。

将以下内容保存为 `~/.config/systemd/user/ses.service`。按 `command -v ses` 和 `command -v systemd-run` 的结果调整路径。`%h` 代表用户主目录。

```ini
[Unit]
Description=Serial Experiments Shell
After=graphical-session-pre.target
PartOf=graphical-session.target
ConditionEnvironment=WAYLAND_DISPLAY

[Service]
Type=exec
KillMode=control-group
Environment=SES_SYSTEMD_RUN=/usr/bin/systemd-run
ExecStart=%h/.cargo/bin/ses daemon
ExecReload=%h/.cargo/bin/ses reload
Restart=on-failure
RestartSec=3s

[Install]
WantedBy=graphical-session.target
```

要立即运行并设为自启动，在 sh、Bash、zsh 或 fish 中执行

```sh
systemctl --user daemon-reload
systemctl --user enable --now ses.service
```

升级后用 `systemctl --user restart ses.service` 重启。取消自启动时，运行 `systemctl --user disable --now ses.service`，删除之前手写的服务文件，再运行一次 `systemctl --user daemon-reload`。如果服务由 Nix 生成，直接改 Nix 选项即可。

服务被跳过或出现两条顶栏时，见[故障排查](troubleshooting.zh-CN.md)。
