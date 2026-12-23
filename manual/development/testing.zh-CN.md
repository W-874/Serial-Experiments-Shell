# 开发选项与测试

[English](testing.md) · [手册首页](../README.zh-CN.md) · [构建 SES](README.zh-CN.md) · [架构](architecture.zh-CN.md) · [性能](../performance/README.zh-CN.md)

以下命令使用 Bash，在仓库根目录的 `nix develop .#test` 环境里运行。按[构建指南](README.zh-CN.md)编译调试版示例和发布版程序，使用 Cargo 默认的 `target` 目录。

## Mock 和日常运行

`ses daemon` 读取本机服务。硬件缺失时保留缺失状态。`--read-only` 限制写入，仍然读取系统信息并创建实际图层。要复现一组固定的交互状态，可以在独立、支持 layer-shell 的 Wayland 会话中运行以下命令。

```sh
target/release/ses help development
target/release/ses daemon --mock --fixed-time --config examples/full.toml
```

在同一显示会话的另一终端里用 `target/release/ses toggle hub` 打开信息中心，结束时用 `target/release/ses quit` 退出。独立的开发帮助入口在 `main` 上，原来的 v0.1.0 二进制把这些参数列在 `--help` 里。

- `--mock` 使用模拟设备和工作区，忽略 `compositor.adapter`。跳过应用索引和真实的通知、托盘、剪贴板服务，仍然创建 Wayland 表面。加上 `--read-only` 也能阻止模拟写入。
- `--fixed-time` 将时钟固定为 2026 年 12 月 21 日 02:41，暂停定期更新播放进度。系统服务、设备操作和各项超时照常运行。
- `--no-icons` 用于查看图标缺字时的短文字标签。

日常使用、交互测试和离屏渲染共用一个程序。通过显式参数启用开发功能，CI 就能用相同的状态模型、布局和 IPC 检查实际发布的程序。把 Mock 拆成 Cargo feature 会让现有渲染工具和命令行调用者需要额外的构建版本。

### 夜间色温与附近分享

`modules.night-light` 默认值为真，但开关只在可写的 Mock 会话中出现。可以在 `[bar]` 下写 `right = ["night-light", "brightness", "control-center"]`，也可以在亮度和控制中心里切换。开关只改变本地状态，没有实际伽马调节、定时功能或独立订阅主题。

[附近分享示例](../../examples/nearby.toml)用列表组件展示交互，不发现设备，也不发送文件。`modules.nearby` 允许使用此组件。`extensions.nearby.enable` 默认关闭，必须显式开启。`extensions.nearby.snapshot` 指向[本地 JSON](../../fixtures/nearby.json)，可以用绝对路径或相对于配置文件的路径。快照需要 `v = 1`、`type = "snapshot"`、`id = "nearby"`、正整数 `rev` 和互不重复的条目操作，最多 32 项、16 KiB。详见[组件接口](../../crates/components/src/lib.rs)。

```sh
target/release/ses check-config --config examples/nearby.toml
target/release/ses render nearby-select --config examples/nearby.toml --out nearby-preview.png
```

交互测试时，用这份文件启动独立实例，运行 `ses open nearby`。也可以把 `"nearby"` 放到 `controlCenter.pinned`，固定在控制中心。可见状态维持十分钟，所有屏幕共用。点击或用 Tab 和 Enter 选择一行，确认页五秒后过期。按 Esc 或关闭面板会取消。重试会恢复已载入的示例。磁盘文件有改动时用 `ses reload` 重新读取。即使配置了列表，关闭 `modules.nearby` 也会将其隐藏。

## 离屏渲染

`render` 使用固定时间和模拟数据。未传入 `--config` 时使用内置默认值。输出请选新的路径，批量渲染可能覆盖文件，中途失败时已生成的图片会保留。

```sh
mkdir -p renders
bash scripts/with-test-fonts.sh target/release/ses render network --scale 1.25 --out renders/network.png
bash scripts/with-test-fonts.sh target/release/ses render all --out renders/panels
bash scripts/with-test-fonts.sh target/release/ses render review --out renders/review
```

单个场景默认为 `hub`，输出为 `场景名.png`，上级目录需要已存在。`all` 和 `review` 会创建目录，默认名为 `renders`。`review` 使用六个固定的 1.5 倍布局，忽略尺寸、缩放和显示器参数。其他场景默认在 `eDP-1` 上按 1 倍渲染 1366 × 768 逻辑像素。`--output` 指定用于匹配规则的显示器名称。`--width` 取 160–16384，`--height` 取 80–8192，`--scale` 取 0.5–8，缓冲区上限为 33,554,432 像素。缺少资源或面板已禁用时可能渲染失败。

`all` 包含以下场景。单张渲染还可以识别 `calendar`、`media` 和 `microphone` 等面板名。附近分享需要仓库内的样本文件或显式指定的快照。

```text
bar hub control-center collected network bluetooth audio brightness battery power
nearby nearby-select nearby-timeout nearby-invalid network-focus long-ssid no-media
no-notifications no-battery network-off bluetooth-off power-confirm six-weeks
```

## 选择测试

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
bash scripts/with-test-fonts.sh cargo test --locked --workspace
bash scripts/with-test-fonts.sh bash scripts/test-native.sh target/release/ses renders/private
```

[字体脚本](../../scripts/with-test-fonts.sh)核对三个文件的哈希。本机设置的 `SES_FONT`、`SES_ICON_FONT` 和 `SES_CJK_FONT` 优先。字体未固定时可能跳过逐像素比较。[系统服务测试](../../scripts/test-native.sh)使用独立的显示会话、服务、设备和应用，依赖测试环境里的 MPRIS 插件。最后一个参数是可选的截图目录。部分硬件场景可能跳过，具体看输出。

定位单个问题时，可以给对应脚本传入 `--binary target/release/ses`。[输入法测试](../../scripts/desktop/test_ime.py)涉及预编辑、提交和取消。[桌面测试](../../scripts/desktop/test_desktop.py)涉及协议缺失、工作区激活、重连和热插拔。[Wayland 测试](../../scripts/test-wayland.py)还会在系统服务缺失时，不带选项和配置文件启动守护进程。

默认跳过的 `private_pulse_server` 测试启动独立的音频服务，可用 `cargo test --locked --lib private_pulse_server -- --ignored` 运行。`local_icon_coverage` 会读取本机安装的应用。[test-launcher-service.py](../../scripts/test-launcher-service.py)会使用当前登录会话的 systemd 用户管理器（254 及以上）启动临时单元。挂起、配对或替换剪贴板内容等操作放在独立环境中进行。

## 视觉回归

使用仓库外的新目录保存候选图片，运行成功或失败都会保留文件。

```sh
bash scripts/with-test-fonts.sh bash scripts/check-visual.sh target/release/ses ../ses-candidates
```

将 `offline/panels`、`offline/variants`、`offline/review` 和 `wayland` 与[基线图片](../../tests/fixtures/screenshots/)比较。脚本还会固定 Foot 的 Fontconfig 设置，并比较十套预设配色。在原始大小下查看变化区域，同时检查文字、焦点和点击范围，留意缺字、混排、内容溢出和分数缩放。默认顶栏高 26 个逻辑像素，工作区按钮宽 32 个。空间足够时，信息中心分为两列，每列 360 像素。各表面为不透明直角。

[review.py](../../scripts/review.py)检查离屏和实际窗口的像素及 [geometry.csv](../../tests/fixtures/screenshots/geometry.csv)。要单独查看候选图片的尺寸，可以运行下面的命令。

```sh
python3 scripts/review.py --rendered ../ses-candidates/offline/review --panels ../ses-candidates/offline/panels --native ../ses-candidates/wayland
```

保留独立测量的 `ref_` 列。有原始设计导出文件时，`--reference DIR` 可以重新测量。更新基线前，先审查 `ses_` 列和尺寸断言的差异。只复制经过审阅的图片，和公开[图库](../gallery.zh-CN.md)分开保存。最后不带候选目录再运行渲染测试和视觉比较，在变更说明中附上前后截图。

```sh
bash scripts/with-test-fonts.sh cargo test --locked --test render
bash scripts/with-test-fonts.sh bash scripts/check-visual.sh target/release/ses
```

## 事件流示例

下面的记录来自前面的 Mock 会话。每个请求都使用新的 `v1.events` 连接。第一个客户端读到音量 64，第二个模拟调高五个百分点。

```text
{"v":1,"requestId":9,"op":"get","topic":"audio"}
{"ok":true,"requestId":9,"result":{"apps":2,"feedback":"idle","mode":"mock","muted":false,"outputs":2,"status":"ready","topic":"audio","volume":64},"v":1}
{"v":1,"requestId":10,"op":"key","topic":"volume-up"}
{"ok":true,"requestId":10,"result":{"key":"volume-up","status":"simulated"},"v":1}
```

订阅者先收到新音量，再收到另一个客户端执行 `ses key mute` 后的状态，最后是 `ses quit` 引起的结束消息。详见 [IPC 消息格式](../integration/ipc.zh-CN.md)。

```text
{"v":1,"requestId":11,"op":"subscribe","topic":"audio"}
{"ok":true,"requestId":11,"result":{"apps":2,"feedback":"idle","mode":"mock","muted":false,"outputs":2,"status":"ready","topic":"audio","volume":69},"v":1}
{"ok":true,"requestId":11,"result":{"apps":2,"feedback":"idle","mode":"mock","muted":true,"outputs":2,"status":"ready","topic":"audio","volume":69},"v":1}
{"end":true,"ok":true,"requestId":11,"v":1}
```

## 隔离输入与通知

在测试环境中运行 `python3 scripts/desktop/test_fcitx.py --shuangpin --nested` 验证小鹤双拼。焦点测试只向隔离的外层 Sway 发送按键。通知测试核对私有总线上的目标连接、动作键、关闭原因及顺序。

## 声明式配置

`src/config/declarative.rs` 在分屏合并后才推导模块状态。`Config::screen` 负责单屏呈现，共享服务按已连接输出汇总需求。`src/wayland/reload.rs` 在后台准备候选配置，丢弃已过期的读取结果。壁纸文件事件合并后再解码。

用 `cargo test --test declarative` 检查推导和迁移。测试环境里运行 `python3 scripts/desktop/test_declarative.py --binary target/debug/ses` 验证私有 Sway 和嵌套 niri。`python3 scripts/declarative-examples.py --write` 同步两种示例。`python3 scripts/check-nix-examples.py --binary target/debug/ses` 求值真实 Home Manager 配置，不执行激活。
