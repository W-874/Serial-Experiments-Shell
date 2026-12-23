# 开始使用 SES

[English](README.md) · [配置](../configuration/README.zh-CN.md) · [迁移](migration.zh-CN.md) · [故障排查](troubleshooting.zh-CN.md)

SES 在 Linux Wayland 桌面上绘制顶栏和面板。窗口布局、显示器排列和全局快捷键仍由合成器管理。每个 Wayland 显示由一个前台进程 `ses daemon` 管理 SES 图层，`ses open audio` 等命令向它发送请求。当前面板的文字以简体中文为主。

初次体验可以先离线生成 PNG。想在现有桌面上试用真实面板，可按下文以只读模式启动独立面板。这两种方式都无需更改自启动配置。

## 获取源码并构建

将仓库 **Code** 菜单中的克隆地址赋给 `SES_REPOSITORY`，或解压源码包并进入顶层目录。下文所有相对路径均以包含 `Cargo.lock` 的目录为起点。 将 `SES_REF` 设为当前文档所在的分支或标签名。默认分支的示例可能不同。

```sh
git clone --branch "$SES_REF" "$SES_REPOSITORY" ses
cd ses
```

从以下两条构建路径中选一条。两者都使用锁定的 Rust 依赖。本地没有完整缓存时，首次构建需要联网。

### Linux 上使用 Cargo

安装 Rust 1.92 或更新版本及 Cargo、含链接器的 C 工具链、pkg-config，以及 libxkbcommon、D-Bus 和 libpulse 的开发文件。即使关闭相关模块，构建二进制文件仍需要这些库。也可运行 `nix develop` 进入带编译工具的环境。

```sh
rustc --version
pkg-config --modversion xkbcommon dbus-1 libpulse
cargo build --release --locked
target/release/ses check-config --config examples/standalone.toml
target/release/ses render hub --out hub.png
```

确认校验命令输出 `OK`，然后用图片查看器打开 `hub.png`。如要保留已有同名图片，请换一个文件名。渲染需要字体，无需 Wayland 会话。后续步骤中，**两个终端**里的 `ses` 都可换成 `target/release/ses`。需要长期安装时，运行 `cargo install --locked --path .` 并将 Cargo 的可执行文件目录（通常为 `~/.cargo/bin`）加入 PATH。

### Nix flakes

启用 `nix-command` 和 `flakes` 后，可使用 flake 提供的 `x86_64-linux` 与 `aarch64-linux` 包。进入源码目录，单次运行命令或构建供后续使用的可执行文件。

```sh
nix run . -- check-config --config examples/standalone.toml
nix build .#default
./result/bin/ses render hub --out hub.png
```

将后文的 `ses` 换成 `./result/bin/ses` 即可。声明式安装可导入 `ses.homeManagerModules.default` 管理个人设置，或导入 `ses.nixosModules.default` 提供系统默认值。设 `programs.ses.enable = true;`，把 TOML 设置放入 `programs.ses.settings`。自启动须另行启用。输入、安装、更新、回退和示例见 [Nix 指南](../integration/nix.zh-CN.md)。

## 检查运行环境

- **字体**。可安装 Fontconfig 的 `fc-match` 和正文字体，也可在 TOML 中指定字体文件的绝对路径。默认字体为 JetBrains Mono、Noto Sans CJK SC 和 JetBrainsMono Nerd Font。面板需要支持中文的字体。缺少图标字形时会回退到文字。程序包不附带字体。
- **Wayland**。守护进程需要 `wl_compositor`、`wl_shm` 和 `zwlr_layer_shell_v1`，还要有可显示内容的输出。请以图形会话的登录用户身份运行，沿用合成器设置的 `WAYLAND_DISPLAY` 和绝对路径 `XDG_RUNTIME_DIR`。纯 X11 会话无法运行守护进程。工作区、窗口标题、缩放和焦点支持见[合成器矩阵](../integration/compositors.zh-CN.md)。
- **可选服务**。音频使用 PulseAudio 或 PipeWire 的 Pulse 服务。系统总线可连接已安装的 NetworkManager、BlueZ、UPower、电源模式服务和 logind。内屏亮度依赖 Linux 背光设备和 logind。会话总线用于媒体播放器（MPRIS）、通知、托盘和应用的 D-Bus 激活。缺少相应服务时，部分控件可能不可用。纯时钟顶栏可独立运行。

## 在保留原桌面的情况下试用面板

选择尚未运行 SES 的显示，在终端启动以下前台进程。该配置关闭了顶栏，启动后没有新窗口是预期行为。

```sh
ses daemon --read-only --config examples/standalone.toml
```

在同一显示的另一个终端逐行执行以下命令。 打开面板后按 Esc 返回终端，再输入下一条命令。

```sh
ses stats
ses open audio
ses get audio --json
ses toggle hub
ses close
ses quit
```

`stats` 报告输出、面板和服务状态。面板打开后临时获得键盘焦点。请求被接受后，设备仍可能在加载或处于不可用状态。`close` 收起面板。`quit` 仅退出当前显示中的 SES 并释放套接字。等第一个终端返回后再试其他模式。如果启动时提示 SES 已在运行，请保留原有实例。

### 选择布局与数据来源

下表左栏是使用场景的描述。前三项由配置文件决定，后两项是守护进程参数。

| 场景 | 运行方法 | 预期效果 |
| --- | --- | --- |
| 极简顶栏 | 将下方 TOML 存为 `clock.toml`，运行 `ses daemon --config clock.toml` | 每个输出都有时钟，信息中心关闭。仍可打开其他已启用的面板。 |
| 独立面板 | `ses daemon --config examples/standalone.toml` | 无顶栏和启动器。原生控件能改变硬件状态。只查看时加 `--read-only`。 |
| 完整桌面 | `ses daemon --config examples/daily.toml` | 完成[迁移检查](migration.zh-CN.md)后在独立测试登录中使用。启用壁纸、OSD、启动器、通知、托盘、**剪贴板历史**和原生控制。 |
| 只读 | `ses daemon --read-only --config examples/read-only.toml` | 显示真实读数和顶栏。禁止写入、启动应用与切换工作区。跳过认证代理、剪贴板监听、通知接管和托盘托管。仍可按配置显示壁纸和 OSD。 |
| 模拟 | `ses daemon --mock --fixed-time --config examples/full.toml` | 真实 Wayland 图层，模拟桌面数据与设备操作。无本地应用搜索、真实托盘、通知或剪贴板服务。模拟锁屏不提供保护。 |

```toml
[bar]
left = []
center = ["clock"]
right = []

[modules]
media = false
calendar = false
```

未传入 `--mock` 时，守护进程使用真实服务，操作可能影响当前会话。命令行 `--read-only` 的限制持续到进程退出，重载不能解除。演示请使用合成数据，配置文件和命令行中均不要放入凭据。

## 保存自己的配置

1. 从[示例](../../examples/)复制一份再编辑。长期使用时，在 `$XDG_CONFIG_HOME`（通常为 `~/.config`）下创建 `ses/config.toml`。先检查是否已有文件或受管理的链接。受管理的文件应通过相应配置工具修改。
2. 显式传入 `--config` 时，SES 只读该路径。否则先查找用户文件，找不到时按顺序查找 `$XDG_CONFIG_DIRS`（默认为 `/etc/xdg`）。只采用首个存在的文件，不合并。没有文件时使用内置默认值。链接断开或文件无效时启动报错。
3. 对上面的示例运行 `ses check-config --config clock.toml`。未传入 `--config` 时，`ses check-config` 会输出检查的默认路径，即使文件不存在且使用了默认值。无需额外参数，运行 `ses daemon` 即可按 XDG 路径查找。
4. 把修改保存到同一文件。条件允许时，SES 会监听父目录。需要明确反馈或原地替换了壁纸时，请运行 `ses reload`。配置无效时继续沿用上一次成功加载的设置。只修改调色板会保留当前面板。改用其他路径时需要重启 SES。

另见[字段参考与示例](../configuration/README.zh-CN.md)、[调色板导出](../integration/themes.zh-CN.md)和[命令参考](../integration/cli.zh-CN.md)。

## 日常操作

- **导航**。点击另一个入口切换面板。Esc 返回上级菜单，在主页按下可关闭面板。可用 Tab、Shift+Tab、方向键和 Enter 导航。长列表也常支持 Page Up 和 Page Down。悬停可查看截断的文字。
- **时钟与媒体**。点击时钟或运行 `ses open hub`。用箭头切换月份，点年月标题回到当月。点击播放器标题切换来源。播放器支持时可点击进度条定位。
- **控制中心**。运行 `ses open control-center`。顶栏省略的入口可以收纳到这里。点击滑块旁的图标进入完整面板。顶栏音量和亮度每滚动一步调整两个百分点。中键点击音量可静音，也可拖动滑块。音频面板支持选择输入、输出和设置各应用音量。点击电量查看电源和健康度详情。
- **应用**。启用启动器后运行 `ses toggle launcher`。输入名称或关键词，方向键选择，Enter 启动，Tab 查看 Desktop Actions。索引使用可见的 XDG 桌面项。只安装可信来源的桌面项。需要 foot 运行终端应用时可在 TOML 顶层写 `launcher.terminal = ["foot", "--"]`。输入法候选上屏后才改变查询。
- **无线设备**。在网络或蓝牙面板刷新并查看详情。确认前核对目标。新连接或配对可能需要外部代理或 SES 对应的代理。蓝牙可选「仅配对」或「配对并连接」，核对数字，不一致时取消。信任需要单独确认。配对成功不保证能立即播放音频。关闭面板会取消待处理的提示，已发出的请求无法撤回。
- **通知与托盘**。启用后用 `ses open notifications` 查看历史。月亮按钮抑制弹窗，仍记录通知。Delete 移除选中项。点击托盘图标打开应用菜单，箭头显示折叠项。旧式 XEmbed 图标需要独立桥接工具。
- **剪贴板**。希望在内存中记录后续复制内容时再启用。打开 `ses open clipboard`，输入文字筛选，按 Enter 恢复选中内容，再去目标应用粘贴。Delete 删除一条，F3 清空，F2 清空并暂停监听或恢复监听。复制机密信息前请先暂停。过滤规则可能漏过敏感内容，其他管理器也会独立运行。
- **会话**。`ses open session` 显示需要确认的操作。先检查未保存的工作及其他登录用户。logind 锁定请求须由可信外部锁屏器响应。依赖该功能前先在可以恢复的测试会话中验证。

## 自动启动与卸载

只选一种自启动方式。没有 systemd 时，可将 `ses daemon` 加入合成器的启动命令，必要时指定可执行文件的绝对路径。由合成器或会话管理器托管该前台进程。[集成指南](../integration/compositors.zh-CN.md)提供了示例。使用 systemd 时，Nix 用户可启用 `programs.ses.systemd.enable`。按默认路径使用 Cargo 安装、采用 XDG 配置时，可将以下用户单元保存到 `~/.config/systemd/user/ses.service`。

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

仅在图形会话会启动相应目标并向用户管理器传递显示环境时使用。根据 `command -v ses` 和 `command -v systemd-run` 的结果调整两个可执行文件路径。服务模式下 SES 通过临时应用服务启动程序，自己的辅助进程可随 SES 停止，应用继续运行。systemd 要求见[启动器排错说明](troubleshooting.zh-CN.md)。先结束手动试用的实例，再运行 `systemctl --user daemon-reload` 和 `systemctl --user enable --now ses.service`。用 `systemctl --user status ses.service` 和 `ses stats` 核对。

卸载时只需撤销自己执行过的步骤。

1. 手动启动的实例可用 `ses quit` 退出。移除合成器里的自启动命令和快捷键。手动安装的用户单元请先运行 `systemctl --user disable --now ses.service`，删除该单元文件，再运行 `systemctl --user daemon-reload`。
2. Cargo 安装可运行 `cargo uninstall ses`。本地构建只需移除不再需要的源码副本或 Nix 的 `result` 链接。NixOS 或 Home Manager 用户可通过原来的管理工具移除声明，或回退到上一个配置代次。
3. 不再保留设置与使用历史时，检查后移除自己的 `config.toml`、另行指定的配置和 `${XDG_STATE_HOME:-$HOME/.local/state}/ses/launcher.json`。设 `launcher.history = false` 会停止读写，但保留已有数据。通知和剪贴板历史在 SES 退出时清空。
4. 恢复原桌面 Shell 的自启动、快捷键和移交过的服务。操作顺序见[迁移与回退](migration.zh-CN.md)。
