# 构建和扩展 SES

[English](README.md) · [手册首页](../README.zh-CN.md) · [架构](architecture.zh-CN.md) · [测试与 Mock](testing.zh-CN.md) · [参与贡献](../../CONTRIBUTING.zh-CN.md)

[认证安全边界](authentication.zh-CN.md) · 测试完整工作区还需要 PAM 开发文件。

## 从源码构建

以下命令在 Linux 源码目录中用 Bash 运行。[Flake](../../flake.nix) 提供的 `nix develop` 适合日常开发。`test` 环境还包含 Python、Pillow、dbus-next、无头 Sway、嵌套 niri、D-Bus 和 PulseAudio 工具及参考字体。进入后在里面执行其余命令。不用 Nix 时跳过第一行，安装 Rust 1.92 及以上版本、Cargo、C 链接器、pkg-config，以及 libxkbcommon、libdbus 和 libpulse 的[开发文件](../getting-started/README.zh-CN.md)。

```sh
nix develop .#test
cargo build --locked --examples --bin ses
cargo build --locked --release --bin ses
target/release/ses --version
target/release/ses check-config --config examples/full.toml
```

命令使用 Cargo 默认的 `target` 路径。即使守护进程用发布版，输入和输入法测试仍需要调试版示例程序。构建和[离屏预览](testing.zh-CN.md)都不依赖正在运行的合成器。排查桌面问题时，先找出能复现问题的最小配置。

## 代码在哪里

| 路径 | 入口和职责 |
| --- | --- |
| [Cargo.toml](../../Cargo.toml)、[src/main.rs](../../src/main.rs)、[src/lib.rs](../../src/lib.rs) | 工作区根包构建 `ses` 命令行程序和集成测试使用的库。 |
| [crates/components](../../crates/components/src/lib.rs)、[fixtures](../../fixtures/) | `ses-components` 定义与传输方式无关的列表快照、动作、修订号及会话取消规则。Nearby 示例用来验证这套接口，不提供文件传输服务。 |
| [src/config.rs](../../src/config.rs)、[src/config](../../src/config/)、[examples](../../examples/) | 模块注册表、TOML 解析、按输出覆盖、颜色和示例配置。 |
| [src/wayland](../../src/wayland/)、[src/ipc.rs](../../src/ipc.rs) | 事件循环、输出和输入设备处理、表面缓冲区、热重载、合成器数据和本地控制。 |
| [src/backend](../../src/backend/)、[src/clipboard.rs](../../src/clipboard.rs)、[src/launcher.rs](../../src/launcher.rs) | 共享模型、原生适配器、Mock 状态、剪贴板传输和应用索引。 |
| [src/layout.rs](../../src/layout.rs)、[src/ui](../../src/ui/)、[src/render](../../src/render/)、[src/preview.rs](../../src/preview.rs) | 逻辑几何、视图、输入目标、CPU 绘制和离线场景。 |
| [tests](../../tests/)、[scripts](../../scripts/)、[benchmarks](../../benchmarks/README.md) | Rust 集成测试、隔离会话、视觉检查、文档校验和进程测量。 |
| [nix](../../nix/)、[manual](../README.zh-CN.md)、[工作流](../../.github/workflows/check.yml) | 打包和模块、双语文档、持续集成。 |

## 增加配置项

以 [Config](../../src/config.rs) 中的 `bar.height` 为例，默认值写在 `Bar` 里。`Output` 用可选字段表示单屏覆盖，省略就继承。`Config::bar_for` 合并以后再由 `Bar::validate` 检查。新增字段时，测试 Serde 名称、省略值、非法值、边界和重载。错误消息避免回显私人数据。

更新[完整默认值](../../examples/configs/defaults.toml)和 [config-reference.py](../../scripts/config-reference.py) 中的双语描述、范围及示例。如果 Rust 字段使用新的声明方式，也要更新提取逻辑。

```sh
cargo build --locked --release --bin ses
python3 scripts/config-reference.py --write
cargo test --locked --test config_reference
python3 scripts/config-reference.py --binary target/release/ses
```

例如可以把下面的回归测试放进 [tests/config_reference.rs](../../tests/config_reference.rs)，检查单屏覆盖是否影响了其他屏幕。

```rust
#[test]
fn output_override_is_local() {
    let source = include_str!("../examples/configs/displays.toml");
    let config = Config::parse(source).unwrap();
    assert_eq!(config.bar_for("DP-1").height, 32);
    assert!(!config.bar_for("HDMI-A-1").enable);
    assert_eq!(config.bar_for("eDP-1"), config.bar);
}
```

## 新增模块和面板

在 [`modules!` 注册表](../../src/config.rs)中找到 `PowerProfiles`。`panel` 为它提供面板名，`observable` 增加查询主题，`opt_in` 让它默认关闭。`bar_data` 为右侧按钮请求读数，`background` 让面板关闭时仍能请求服务。

电源模式没有顶栏位置。增加按钮时要考虑 `Module::COLLECT`、`Bar::validate`、[窄屏布局](../../src/layout.rs)和[顶栏绘制](../../src/ui/bar.rs)。通过固定项或子页面进入时也要遵守模块开关。[菜单选择](../../src/ui/menus.rs)、[列表行](../../src/ui/services.rs)、键盘焦点、滚动和鼠标点击区域共用布局。在 [Shell](../../src/ui/interaction.rs) 中声明数据需求。[模块测试](../../tests/modules.rs)和[服务测试](../../tests/services.rs)覆盖空状态、Esc、失效的选择和只读操作。

```sh
cargo test --locked --test config_reference
bash scripts/with-test-fonts.sh cargo test --locked --test modules --test interaction --test services
bash scripts/with-test-fonts.sh python3 scripts/devices/test_profiles.py --binary target/release/ses
```

## 接入系统服务

先看 [Provider::of](../../src/backend/model.rs)，例如音频和麦克风共用一个数据源。新增数据源需要定义快照类型，加入 `Provider::ALL`，处理健康状态、需求、数据和脱敏诊断。为[命令](../../src/backend/mod.rs)指定数据源，并实现可重复的 [Mock 行为](../../src/backend/mock.rs)。

在 [Native](../../src/backend/native/mod.rs) 中登记更新，在[调度代码](../../src/backend/native/supervisor.rs)中选择工作线程的数据来源。`remote!` 对系统总线服务用 `Some(name)`，会话总线用 `None`。参考 [profiles.rs](../../src/backend/native/profiles.rs)，先订阅再读取，限制数据和请求量，写入前核对属主及版本，完成后回读。用[独立测试服务](../../scripts/devices/test_profiles.py)覆盖延迟上线、属主更换、延迟回复、写入被拒和最后一个使用者退出。

合成器适配器在 [Feed](../../src/wayland/desktop.rs) 后实现 [Compositor](../../src/backend/compositor.rs)，按需绑定协议。[桌面测试](../../scripts/desktop/test_desktop.py)覆盖缺少接口、重连、屏幕名称晚到、拔出、焦点丢失和延迟点击。

## 扩展命令

从[参数解析和帮助](../../src/main.rs)开始。离线命令需要在没有显示时也能使用。控制数据报涉及 `Op`、`Request::validate` 和 [App::control](../../src/wayland/mod.rs)。事件流要看 `observable`、[查询](../../src/ipc/observe.rs)和[服务端快照](../../src/wayland/observe.rs)。保持请求编号和 [IPC 限制](../integration/ipc.zh-CN.md)。覆盖无效参数、守护进程缺失、模块禁用、只读拒绝和断开连接。同步更新[命令参考](../integration/cli.zh-CN.md)和[检查脚本](../../scripts/check-docs.py)。

```sh
bash scripts/with-test-fonts.sh cargo test --locked --test cli
bash scripts/with-test-fonts.sh python3 scripts/desktop/test_observe.py --binary target/release/ses
bash scripts/with-test-fonts.sh python3 scripts/desktop/test_keys.py --binary target/release/ses
```

## 添加配色

在 [presets.rs](../../src/config/theme/presets.rs) 中补齐各项颜色，保留 `ses` 在首位。在[主题指南](../integration/themes.zh-CN.md)和[声明](../../src/config/theme/NOTICES.txt)中记录来源、授权与映射，同步更新顺序断言和图库列表。

```sh
cargo build --locked --release --bin ses
cargo test --locked --test themes --test theme_cli
bash scripts/with-test-fonts.sh bash scripts/theme-gallery.sh target/release/ses renders/themes
nix develop .#theme-test -c python3 scripts/test-theme-apps.py --binary target/release/ses
```

按原尺寸查看图片。将选定的预览复制到[图库](../../assets/screenshots/themes/)，再生成配色页。

```sh
python3 scripts/check-palettes.py --binary target/release/ses --write
python3 scripts/check-palettes.py --binary target/release/ses
```

## 软件包和文档

Flake 读取工作区版本和锁文件。新增构建输入时记得纳入源码文件集。在测试环境里使用空闲的 `result` 链接名和新的 Wiki 输出目录。[模块检查](../../nix/check.nix)包含 NixOS 和精简的 Home Manager 接口。[Flake 示例](../../scripts/check-nix-examples.py)还会实际调用 Home Manager。验证发布标签加 `--published`，缓存齐全时可加 `--offline`。求值不会切换系统。

```sh
nix build --no-write-lock-file
nix flake check --no-write-lock-file
python3 scripts/check-nix-examples.py --binary target/release/ses
python3 scripts/check-package.py ./result
bash scripts/ci.sh ./result/bin/ses
```

```sh
cargo fetch --locked
python3 scripts/dependencies.py | diff -u manual/development/dependencies.md -
python3 scripts/check-docs.py
python3 scripts/config-reference.py --binary target/release/ses
python3 scripts/check-palettes.py --binary target/release/ses
python3 scripts/wiki.py check
python3 scripts/wiki.py build --out ../ses-wiki
```

其他流程见[视觉回归](testing.zh-CN.md)、[性能测量](../performance/README.zh-CN.md)、[发布 Wiki](../wiki.zh-CN.md)和[版本发布](../release.zh-CN.md)。
