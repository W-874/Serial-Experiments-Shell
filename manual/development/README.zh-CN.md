# 参与 SES 开发

[English](README.md) · [手册](../README.zh-CN.md) · [架构](architecture.zh-CN.md) · [贡献指南](../../CONTRIBUTING.zh-CN.md) · [发布流程](../release.zh-CN.md)

第一次贡献时，先用一份小配置和一项隔离测试复现具体行为。改动涉及界面、IPC 或后端之间的协作时，可以先读[事件流](architecture.zh-CN.md)。下文假定使用 Linux、Bash 和 Cargo 默认的 `target` 目录，所有命令都从仓库根目录运行。

## 构建和查看结果

准备 Rust 1.92 或更新版本、Cargo、C 链接器、`pkg-config` 以及 libxkbcommon、libdbus 和 libpulse 的开发文件。[Linux 安装指南](../getting-started/README.zh-CN.md)列出了发行版软件包和字体。不使用 Nix 时可自行安装这些依赖，跳过下面的第一条命令。构建和离线预览无需运行合成器。

[flake](../../flake.nix) 提供基本的 `nix develop` 开发环境。`nix develop .#test` 还提供带 Pillow 和 dbus-next 的 Python、无头 Sway、嵌套 niri、D-Bus 与 PulseAudio 工具、测试字体和其他集成测试依赖。进入该环境后再执行后续命令。即使测试的是 release 守护进程，也要构建调试版示例程序，输入设备和输入法测试要从 `target/debug/examples` 运行它们。

```sh
nix develop .#test
cargo build --locked --examples --bin ses
cargo build --locked --release --bin ses
target/release/ses --version
target/release/ses check-config --config examples/full.toml
mkdir -p renders
bash scripts/with-test-fonts.sh target/release/ses render network --scale 1.25 --out renders/network.png
bash scripts/with-test-fonts.sh target/release/ses render all --out renders/panels
```

预期能看到版本号和一行 `OK`，并在 `renders/` 下找到生成的图片。[字体脚本](../../scripts/with-test-fonts.sh)核对三个字体文件的哈希。在测试环境外用已安装的字体预览时，可以省略这层脚本，并直接运行 `cargo test --locked --workspace`。未指定固定字体时，即使测试通过，也可能跳过逐像素对比。要执行这部分检查，请将 `SES_FONT`、`SES_ICON_FONT` 和 `SES_CJK_FONT` 分别指向符合要求的文件，或使用锁定版本的测试环境。手动设置的路径优先于测试环境提供的路径。

要交互式调试 Mock，请使用支持 layer-shell 且未运行其他 SES 实例的临时会话。先在一个终端运行 `target/release/ses daemon --mock --fixed-time --config examples/full.toml`。在同一显示会话的另一个终端运行 `target/release/ses toggle hub`，按 Esc 将焦点交还终端，再运行 `target/release/ses quit`。下文的自动化测试会自行创建隔离显示会话。

## 仓库结构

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

## 如何选择测试

解析、协议状态和缓存淘汰适合在实现旁边写单元测试。库或命令行用户能观察到的行为放在 [tests](../../tests/) 下。编写回归测试时，先在有问题的版本上运行，确认失败原因符合预期，再修复实现。修改源码后，先重新构建 `target/release/ses`，再交给 Python 或 shell 脚本测试。

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
bash scripts/with-test-fonts.sh cargo test --locked --workspace
bash scripts/with-test-fonts.sh bash scripts/test-native.sh target/release/ses renders/private
```

[原生集成测试](../../scripts/test-native.sh)使用隔离的显示会话、私有总线、模拟设备和应用。第二个参数是可选的截图目录。测试需要开发环境提供的 MPRIS 插件。留意输出中跳过的硬件场景。请勿在实际登录会话中测试休眠、更改网络、配对设备或替换剪贴板内容。

- 单独运行 `cargo test --locked --lib private_pulse_server -- --ignored` 检查隔离音频服务器的生命周期。另一个默认忽略的测试 `local_icon_coverage` 会读取本机的桌面条目和图标，只在适合的机器上执行。
- [test-launcher-service.py](../../scripts/test-launcher-service.py) 是需要主动选择的例外。`python3 scripts/test-launcher-service.py --binary target/release/ses` 会使用当前登录用户的 systemd 管理器（254 或更新版本）创建短期运行的测试单元，只启动模拟应用，不改动已安装的 SES 服务。
- 输入法问题用 [test_ime.py](../../scripts/desktop/test_ime.py) 检查。只输入 Unicode 字符无法验证预编辑、提交和取消操作。

### 回归测试示例

要测试输出覆盖是否局限于指定屏幕，可将下面的测试追加到已导入 `Config` 的 [tests/config_reference.rs](../../tests/config_reference.rs)。测试复用 [displays.toml](../../examples/configs/displays.toml)，先检查显式指定的高度和被禁用的顶栏，再确认未单独配置的输出仍使用全局设置。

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

## 增加一个模块

可以对照[模块说明](../modules/power.zh-CN.md)，沿着 `power-profiles` 的实现逐步阅读。

1. 在 [config.rs](../../src/config.rs) 的 `modules!` 中添加 ID、标签和能力标志。`panel` 注册面板名，`opt_in` 表示默认关闭，`observable` 开放订阅主题，`bar_data` 为配置在顶栏右侧的项目请求状态数据，`background` 在未打开视图时也请求服务。电源模式使用 `panel`、`opt_in` 和 `observable`。
2. 判断模块是否需要顶栏位置。电源模式没有独立顶栏项。新增右侧控件时，检查 `Module::COLLECT`、`Bar::validate`、[空间分配](../../src/layout.rs)和[顶栏绘制](../../src/ui/bar.rs)。定义窄屏及被控制中心排除时的行为。禁用模块后，即使通过固定项或嵌套操作也不应进入。
3. 连接[面板选择](../../src/ui/menus.rs)、[服务行](../../src/ui/services.rs)和 [Shell::panel_demand](../../src/ui/interaction.rs)。行的绘制、焦点和指针命中共用同一套几何数据。覆盖服务无数据、键盘导航、Escape、滚动和选项失效等情况。
4. 在[模块测试](../../tests/modules.rs)和[服务测试](../../tests/services.rs)中覆盖禁用、只读、Mock 和原生后端。更新字段参考和双语模块说明。

```sh
cargo test --locked --test config_reference
bash scripts/with-test-fonts.sh cargo test --locked --test modules --test interaction --test services
bash scripts/with-test-fonts.sh python3 scripts/devices/test_profiles.py --binary target/release/ses
```

## 接入系统服务

1. 新增提供者前先检查 [Provider::of](../../src/backend/model.rs)，例如麦克风和音频就能共享一个提供者。新提供者需要有明确类型的快照、`Provider::ALL` 条目、状态、健康信息、需求和经过筛选的诊断字段。将每种支持的 [Command](../../src/backend/mod.rs) 映射到相应提供者，并实现 [Mock](../../src/backend/mock.rs) 行为。
2. 在 [native/mod.rs](../../src/backend/native/mod.rs) 中注册快照、设置和更新处理逻辑。到 [supervisor.rs](../../src/backend/native/supervisor.rs) 添加工作任务分发并选择合适的 `Source`。接入 D-Bus 时，`remote!` 宏用 `Some(name)` 选择系统总线上的服务所有者，用 `None` 选择会话总线适配器。信号注册与所有者变化可参考 [profiles.rs](../../src/backend/native/profiles.rs)。先订阅再进行首次读取，限制数据量和请求数。写入前重新核对所有者和修订号，写入后回读结果。
3. 在 [scripts/devices](../../scripts/devices/) 下添加模拟服务。[test_profiles.py](../../scripts/devices/test_profiles.py) 覆盖服务迟到、所有者更换、响应延迟、写入被拒、只读模式及最后一个使用者退出。验证旧请求无法影响替换后的对象，诊断信息不会泄漏测试服务的私有数据。

要增加**合成器数据源**，在 [Feed](../../src/wayland/desktop.rs) 后实现 [Compositor](../../src/backend/compositor.rs)，按需绑定全局对象。用 [test_desktop.py](../../scripts/desktop/test_desktop.py) 覆盖协议缺失、重连、名称迟到、拔屏、焦点丢失和延迟点击。全局快捷键和窗口布局仍由合成器负责。

## 增加配置字段

以 `bar.height` 和 `outputs.<name>.height` 为例。全局 `Bar` 定义默认值，`Output` 使用 `Option` 表示省略时继承全局值。`Config::bar_for` 应用覆盖，`Bar::validate` 检查合并后的结果。添加新键时明确 Serde 名称、默认值、类型、取值限制和运行时效果。测试省略、非法值、边界值及重载。解析错误中避免回显用户填写的值。

按需更新[展开的默认配置](../../examples/configs/defaults.toml)，并在 [config-reference.py](../../scripts/config-reference.py) 中添加双语说明、示例值和取值限制。引入新的声明写法时同步扩展提取逻辑。重新生成[字段参考](../configuration/fields.zh-CN.md)，再用编译后的 Serde 字段和真实 CLI 分别检查。

```sh
cargo build --locked --release --bin ses
python3 scripts/config-reference.py --write
cargo test --locked --test config_reference
python3 scripts/config-reference.py --binary target/release/ses
```

## 增加 CLI 命令

在 [main.rs](../../src/main.rs) 中更新参数解析和帮助。离线命令需要测试无显示会话时能否成功执行、冲突参数、退出状态以及标准输出与错误输出是否分离。需要连接守护进程时，参照 [IPC 指南](../integration/cli.zh-CN.md)选择已有协议。

- 对于一次性控制命令，更新 `Op`、`Request::validate` 和 [App::control](../../src/wayland/mod.rs) 中的分发逻辑。保留请求 ID、版本检查和超时机制。
- 对于观察和订阅，更新模块的 `observable` 标志、[查询处理](../../src/ipc/observe.rs)和[服务端快照](../../src/wayland/observe.rs)。新增固定硬件按键操作时扩展 [Shortcut](../../src/backend/shortcut.rs)。重连后不得自动重试写操作。

测试守护进程未启动、参数无效、模块禁用、只读拒绝、请求与应答成功及客户端断开。同步更新双语 CLI 手册。

```sh
bash scripts/with-test-fonts.sh cargo test --locked --test cli
bash scripts/with-test-fonts.sh python3 scripts/desktop/test_observe.py --binary target/release/ses
bash scripts/with-test-fonts.sh python3 scripts/desktop/test_keys.py --binary target/release/ses
```

## 增加主题预设

在 [presets.rs](../../src/config/theme/presets.rs) 中添加 ID 及全部调色板角色。保留 `ses` 的首位顺序，并更新 [themes.rs](../../tests/themes.rs) 中按顺序检查的断言。核对正常、禁用、聚焦及悬停状态的对比度。在[授权声明](../../src/config/theme/NOTICES.txt)、[主题指南](../integration/themes.zh-CN.md)和[调色板生成器](../../scripts/check-palettes.py)中记录来源和授权。确认几何和操作行为不变。

```sh
cargo build --locked --release --bin ses
cargo test --locked --test themes --test theme_cli
bash scripts/with-test-fonts.sh bash scripts/theme-gallery.sh target/release/ses renders/themes
nix develop .#theme-test -c python3 scripts/test-theme-apps.py --binary target/release/ses
```

检查生成的图片。只将审核通过的预设预览复制到 [assets/screenshots/themes](../../assets/screenshots/themes/)，然后重新生成并检查[调色板参考](../integration/palettes.zh-CN.md)。可选的 `theme-test` 环境会调用六个外部解析器验证导出的配置片段，无需安装这些片段。

```sh
python3 scripts/check-palettes.py --binary target/release/ses --write
python3 scripts/check-palettes.py --binary target/release/ses
```

## 审核与更新视觉基线

保留默认 26 逻辑像素高的顶栏、32 像素宽的工作区命中区域、直角和不透明表面。空间允许时，信息中心使用两列并排的 360 像素面板。在整数和分数缩放下同时检查焦点、选中状态和命中区域。还要检查中英文混排、文字截断、图标缺失、窄屏、溢出和滚动。

在仓库外指定一个**尚不存在**的候选目录。下面的命令会保留候选文件，并在首次检查失败时停止。即使差异符合预期也要逐项审核。

```sh
bash scripts/with-test-fonts.sh bash scripts/check-visual.sh target/release/ses ../ses-candidates
```

1. 将 `offline/panels`、`offline/variants` 和 `offline/review` 与 [tests/fixtures/screenshots](../../tests/fixtures/screenshots/) 下的同名目录对照。把 `wayland` 与其中的 Sway 和 niri 基线对照。脚本还会固定 Fontconfig 设置，避免 niri 标题截图里的 foot 终端受本机字体影响。
2. 按原始尺寸查看报告指出的差异区域。找出发生变化的状态或几何，并用键盘和指针分别验证相同操作。[展示截图](../gallery.zh-CN.md)和回归基线分开保存。
3. 只把审核通过的 PNG 复制到对应目录。[review.py](../../scripts/review.py) 对比实时与离线像素，并按 [geometry.csv](../../tests/fixtures/screenshots/geometry.csv) 校验几何。保留独立的 `ref_` 测量值。若刻意修改几何，应在接受新基线前审查生成的 `ses_` 列和相关断言。若本地有原始设计导出文件，可用 `--reference DIR` 重新测量。
4. 若要单独查看候选图的测量结果，跳过与旧版 PNG 的对比，可运行 `python3 scripts/review.py --rendered ../ses-candidates/offline/review --panels ../ses-candidates/offline/panels --native ../ses-candidates/wayland`。确认命令成功完成后再使用输出的 CSV。
5. 不指定候选路径，重跑下面两项检查。在拉取请求中附上修改前后图片并解释每一项变化。不要提交整个候选目录、本机字体配置或个人桌面截图。

```sh
bash scripts/with-test-fonts.sh cargo test --locked --test render
bash scripts/with-test-fonts.sh bash scripts/check-visual.sh target/release/ses
```

## 检查性能

按照[测量步骤](../performance/README.zh-CN.md)保存两个 release 可执行文件，用同一套工具分别验证空闲和交互开销。除 CPU、PSS 和 RSS 外，还要比较收到的输入、界面帧与场景构建、损伤面积、缓存压力和面板关闭后保留的资源。保持条件一致，重复测试两边，报告性能回退、重叠的取值范围和跳过项。短时间冒烟测试只能确认工具能否运行。

## 打包与发布

[flake.nix](../../flake.nix) 读取工作区版本，并使用 `Cargo.lock` 构建。增加编译期测试数据或 `include_str!` 时，检查源码文件集是否包含新文件。[common.nix](../../nix/common.nix) 为 [NixOS](../../nix/nixos.nix) 和 [Home Manager](../../nix/home-manager.nix) 生成 TOML。若构建平台能运行目标程序，就调用原生配置检查器。交叉构建可能跳过这一步。

在测试开发环境中执行以下命令，确保 `result` 链接名尚未占用。[模块检查](../../nix/check.nix)覆盖 NixOS 和最小 Home Manager 接口。[使用方示例检查](../../scripts/check-nix-examples.py)在临时目录中对真实 Home Manager 和 NixOS 示例求值，再用 SES 校验求值后的设置。过程可能下载依赖，无需激活系统配置。[check-package.py](../../scripts/check-package.py) 还要求 Fontconfig 能解析已安装字体。

```sh
nix build --no-write-lock-file
nix flake check --no-write-lock-file
python3 scripts/check-nix-examples.py --binary target/release/ses
python3 scripts/check-package.py ./result
bash scripts/ci.sh ./result/bin/ses
```

使用 Python 3.11 或更新版本，按 [Wiki 维护流程](../wiki.zh-CN.md)检查页面并将结果生成到全新的同级目录。下面的构建命令生成指向 GitHub 的链接。要从 `../ses-wiki/Home.md` 开始浏览本地预览，在构建命令末尾加上 `--local`。修改 `manual/` 中的源文档，确保中英文示例一致。改变依赖时检查[依赖清单](dependencies.md)、[来源说明](provenance.zh-CN.md)和[第三方声明](../../THIRD_PARTY_NOTICES.md)。SES 自有源码和文档采用 [GPL-3.0-or-later](../../LICENSE)。

```sh
cargo fetch --locked
python3 scripts/dependencies.py | diff -u manual/development/dependencies.md -
python3 scripts/check-docs.py
python3 scripts/config-reference.py --binary target/release/ses
python3 scripts/check-palettes.py --binary target/release/ses
python3 scripts/wiki.py check
python3 scripts/wiki.py build --out ../ses-wiki
```

提交拉取请求时说明复现步骤、行为变化、禁用后的表现、测试、限制及回退方式。每个提交聚焦一个目的。从测试材料中移除用户名、本机路径、设备地址、凭据、通知和剪贴板内容。具体见 [贡献指南](../../CONTRIBUTING.zh-CN.md)。

以 **v0.1.0** 为例，发布前统一工作区版本、锁文件、CLI 输出、Nix 示例和[更新日志](../../CHANGELOG.zh-CN.md)。在干净工作区验证候选版本，合并后检查默认分支的 CI，同步 Wiki，为验证过的提交打标签。检查发布链接，并用公开源码包重新构建。工作区中的两个包都设置了 `publish = false`。兼容性及升级方式见[发布与维护](../release.zh-CN.md)。
