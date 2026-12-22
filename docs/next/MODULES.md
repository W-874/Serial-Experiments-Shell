# 架构与模块接入

## 依赖变化

| 入口 | 935baf8 | 当前 |
| --- | --- | --- |
| 硬件 | 原生 System 同步到 State，模拟路径另画菜单 | 适配器直接发布同一 [State](../../src/backend/model.rs)，面板共用布局、反馈、权限和确认页 |
| 桌面 | App 保存 niri 连接、重连令牌和 Mock 实例 | [Feed](../../src/wayland/desktop.rs) 选择一个来源。UI 只使用 Desktop 和 Workspace |
| 配置 | TOML 映射、菜单名单和读者名单独立维护 | [模块声明](../../src/config.rs) 生成 ID、显示名、启用默认值、公开面板、只读主题和订阅标志 |
| 热重载 | 主循环读文件并重建字体和全部缓冲 | [后台校验](../../src/wayland/reload.rs) 后发布，按资源差异更新 |
| 外部服务 | 一个配置对象导致无关订阅失效 | [Demand](../../src/backend/model.rs) 合并消费者，同一提供者每个进程只有一份计划 |

## 目录和调用路径

| 位置 | 职责 |
| --- | --- |
| [main.rs](../../src/main.rs)、[ipc](../../src/ipc.rs) 和 [observe](../../src/ipc/observe.rs) | 命令行解析、实例通信、观察主题和快捷动作。离线渲染与主题导出不连接常驻实例 |
| [config](../../src/config.rs)、[配色解析](../../src/config/theme.rs)、[导出](../../src/theme.rs) | 读取一份配置，解析模块、输出、预设和覆盖。导出只读取解析后的颜色 |
| [backend](../../src/backend/)、[mock](../../src/backend/mock.rs)、[native](../../src/backend/native/) | 设备协议、快照、能力、动作、提供者生命周期与模拟执行 |
| [wayland](../../src/wayland/) 和 [compositor](../../src/backend/compositor.rs) | 事件循环、图层、输入法、壁纸、OSD、配置重载及桌面来源。每个进程维护一份设备计划及一个桌面来源 |
| [ui](../../src/ui/)、[layout](../../src/layout.rs)、[render](../../src/render/) 和 [preview](../../src/preview.rs) | 面板和交互生成逻辑场景，再绘制为输出缓冲或离屏图片 |
| [clipboard](../../src/clipboard/)、[launcher](../../src/launcher/)、[icons](../../src/icons/) | 剪贴板传输和历史、Desktop Entry 发现与启动、图标查找和解码 |
| [crates/components](../../crates/components/) | 与传输方式无关的扩展列表和快照契约，样式由宿主负责 |
| [flake.nix](../../flake.nix)、[nix](../../nix/) 和 [examples](../../examples/) | 包、开发环境、声明式模块、构建时检查，以及 TOML、Nix 和应用模板示例 |
| [tests](../../tests/)、[scripts](../../scripts/)、[fixtures](../../fixtures/) 和 [docs](../README.md) | Rust 集成测试、隔离会话、合成样本、验收证据和用户文档 |

Mock 和 Native 分别将确定性样本、协议观测汇入 State。Shell 取出可用快照及能力，将它们交给相同的视图和命中测试。点击、键盘动作再次核对身份与权限，再分派给模拟器或真实服务。写操作的最终权限和反馈来自执行方。对照测试见[相同输入下的场景和动作](../../tests/services.rs)。模拟模式下需要真实协议所有权的模块有意受限，这些路径用私有服务单独测试。

## 模块示例

以电源模式为例，新增一个同类的独立面板按职责完成以下工作。

1. 在 [modules!](../../src/config.rs) 声明 ID、标签和标志。电源模式声明 panel、opt_in、observable，由消费者按需启动。CLI 和 IPC 采用同一列表。仅在确实需要栏位、收纳顺序或别名时扩展对应策略。
2. 复用已有提供者时直接消费快照。例如麦克风和音量共享 Audio。新数据来源则在 [model](../../src/backend/model.rs) 声明 Provider、快照和脱敏诊断，增加 [命令路由](../../src/backend/mod.rs) 与 [模拟数据](../../src/backend/mock.rs)。
3. 原生设备的权限、订阅、快照、写入回读在 [适配器](../../src/backend/native/profiles.rs) 完成。将新提供者接入 [分发](../../src/backend/native/mod.rs) 和 [监督器](../../src/backend/native/supervisor.rs)。只投影它读取的设置。
4. 在 [设备视图](../../src/ui/services.rs) 生成能力允许的目标并在 accepts_device 复查身份、revision 和只读限制。普通面板通过 section 自动请求提供者。像电池面板嵌入电源模式这样的额外消费者在 [panel_demand](../../src/ui/interaction.rs) 声明。无需在主循环中为每个面板建分支。
5. 在 [模块开关](../../tests/modules.rs)、[状态对照](../../tests/services.rs) 和 [私有服务](../../scripts/phase2/test_profiles.py) 验证禁用、服务退出、拒绝、旧目标和独立面板。原生服务的复杂度来自协议，不承诺固定文件数量。

Shell 负责呈现和用户明确发出的受支持请求。合成器策略边界与降级见[支持矩阵](COMPOSITOR.md)。模拟启动器不执行程序，模拟会话操作只展示确认结果，模拟托盘和剪贴板不获取真实数据。
