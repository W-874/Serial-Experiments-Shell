# Serial Experiments Shell

**SES · Phase 1 · 原生 Wayland 桌面原型**

26 像素的顶栏，一次点击直达常用操作。左侧是工作区和窗口标题，中间的时钟打开媒体、通知和月历，移出顶栏的操作可以在控制中心找到。

![信息中心，1366 × 768，来自隔离的 Wayland 会话](docs/screenshots/wayland/sway-hub.png)

[六页视觉对照和全部截图](docs/VALIDATION.md) · [配置与交互](docs/USAGE.md) · [性能报告](docs/PERFORMANCE.md) · [实现与限制](docs/ENGINEERING.md) · [上游及署名](docs/SOURCES.md)

## 先看效果

在启用 Flakes 的 Linux 上，进入仓库运行下列命令。第一条生成单张图，第二条重建与 SES-04 附录对应的六页图，第三条生成所有单独场景。这几条命令不连接当前桌面。请先确认系统能通过 `fc-match` 找到需要的字体，或在配置里指定自己的字体文件。

```sh
nix run . -- render hub --out hub.png
nix run . -- render review --out renders/review
nix run . -- render all --out renders/panels
```

预览使用固定的 2026-12-21 02:41 和设备快照。月历六行的专用样本采用 2026-11-01。桌面区域用单色衬底，Bar 和面板保持不透明纯黑。`render` 默认使用项目参数，想预览自己的配置可加 `--config 路径`。附近分享预览从仓库根目录的 `fixtures/nearby.json` 读取，其他目录需通过 `--config` 指定快照。

**安装包只有一个可执行文件。** SES 不附带字体、图标文件、封面、壁纸或设备快照文件。默认从系统按字体族查找 JetBrains Mono、Noto Sans CJK SC 和 **JetBrainsMono Nerd Font**。所有 42 个语义图标都使用最后一个字体族，找不到时退回到短标签。播放区没有指定封面时显示同一字体的专辑符号。可自行声明字体族、绝对文件路径及本地 PNG，详见[系统字体和素材](docs/USAGE.md#系统字体和素材)。

## 构建与运行

```sh
nix build
./result/bin/ses check-config --config examples/full.toml
./result/bin/ses daemon --mock --config examples/full.toml
```

最后一条在当前 Wayland 会话前台创建一条额外的 Bar，并在每个输出顶部保留 26 个逻辑像素。按 Ctrl+C 停止这个前台进程。想保留既有 Bar 时，用 [standalone.toml](examples/standalone.toml) 启动，通过命令打开所需面板。无需修改 NixOS、Home Manager 或登录会话。推荐先用离屏预览或下方的隔离测试。

- **真实路径**包括 Wayland Layer Shell、共享内存、指针和键盘、逐屏缩放、TOML 校验和重载、本地控制套接字。去掉 `--mock` 后，若存在 `NIRI_SOCKET`，工作区和标题从 niri 获取。点击工作区会真实切换它。缺少 niri 时，相关项隐藏，其他面板仍可用。
- **模拟路径**包括网络、蓝牙、媒体、通知、音频、亮度、电池和会话操作。即使去掉 `--mock`，这些操作仍只影响内存中的样本。请勿输入真实口令。模拟锁定不提供安全保护。日历和时钟在正常运行时使用本机时间。
- **附近分享**默认关闭。用 [nearby.toml](examples/nearby.toml) 启用离线示例，`snapshot` 相对配置文件解析。仅验证公共组件、动作与过期处理，没有设备发现、网络监听或文件传输。
- **留待后续**的项目包括真实系统服务、独立 `sesctl`、Home Manager 模块、Headless Service、启动器、托盘与外部插件宿主。启动器图标目前只说明尚未配置。SES 不申请通知服务名，不替换已有守护进程。

另开一个同会话终端即可控制运行中的实例。输出名可从 `stats` 获取。

```sh
./result/bin/ses toggle hub
./result/bin/ses open network
./result/bin/ses open bluetooth --output eDP-1
./result/bin/ses toggle control-center
./result/bin/ses close
./result/bin/ses stats
```

点击另一入口直接切换，重复点击或点击外部关闭。Esc 从二级页返回，在主页关闭。Tab、方向键和 Enter 可操作菜单。音量支持滚轮和中键静音。

## 配置

`daemon` 和 `check-config` 默认读取 `$XDG_CONFIG_HOME/ses/config.toml`，未设置 XDG 路径时用 `~/.config/ses/config.toml`。默认文件缺失时使用内置值，不创建文件。显式指定的 `--config` 必须存在。

| 目标 | 示例 |
|---|---|
| 默认 SES-04 布局 | [full.toml](examples/full.toml) |
| 隐藏蓝牙和亮度入口，保留控制中心操作 | [compact.toml](examples/compact.toml) |
| 不同输出使用不同的 Bar | [multi-output.toml](examples/multi-output.toml) |
| 保留已有顶栏 | [standalone.toml](examples/standalone.toml) |
| 显示离线扩展 | [nearby.toml](examples/nearby.toml) |

交接包的 [example.toml](example.toml) 保持原样，显式指定了早期的 Symbols Nerd Font。日常使用推荐上方 `examples/` 内的新版配置。编辑后自动重载，校验失败保留旧配置。也可手动运行 `ses reload`。

## 开发与测试

```sh
nix develop
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
bash scripts/screenshots.sh target/release/ses renders/check
```

无 Nix 时需要 Linux、Rust 1.92 或更高版本、C 链接器、pkg-config 和 libxkbcommon 开发文件。构建输出在 `target/release/ses`。运行时按字体族查找需要系统 Fontconfig 工具。三个字体都使用绝对路径时，无需 `fc-match`。Flake 锁定工具链与构建依赖，不安装字体。

以下测试在临时目录启动无头 Sway，再在其中启动嵌套 niri。测试程序主动清除继承的显示和 IPC 地址，只向临时会话发输入。测试工具独立于运行时包。

```sh
nix develop .#test
cargo build --locked --example test-seat
cargo build --locked --release
bash scripts/with-test-fonts.sh cargo test --workspace --locked
bash scripts/with-test-fonts.sh python3 scripts/test-wayland.py --binary target/release/ses --shots renders/wayland
python3 scripts/review.py --native renders/wayland
```

精确像素测试的脚本只查找并核对本机已有字体，不下载文件。普通渲染可以使用其他版本。复现长时测量前请看[测试口径](docs/PERFORMANCE.md)。已实际验证 x86_64 NixOS 和嵌套 niri。其他硬件、真实输入法与读屏器仍需验证。项目的发行许可证尚未确定。
