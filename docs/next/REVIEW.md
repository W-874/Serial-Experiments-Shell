# SES 代码复审

本版受测提交为 [`3a08833`](https://github.com/W-874/Serial-Experiments-Shell/tree/3a088333cfd36f350a96e8c0c90154350bc21b49)。从 [`d4d65d6` 到本版](https://github.com/W-874/Serial-Experiments-Shell/compare/d4d65d642ed1afbacdde9ea5bf34ed802b185b05...3a088333cfd36f350a96e8c0c90154350bc21b49) 有 10 个提交，涉及 52 个文件。单看本次顶栏变更可用 `git diff ed63ce5 3a08833`。完整架构可从 [模块职责](MODULES.md) 和 [服务生命周期](SERVICES.md) 开始。[交付报告](DELIVERY.md)列出实机边界，[复验方法](PROGRESS.md#复验本版)给出可独立运行的命令。

## 本版待复核问题

以下是本次审查的切入点，尚无新一轮评审结论。每条发现都可用受影响的文件与函数、触发条件、实际后果和最小复现来核实。

| 路径 | 建议检查的具体情形 | 现有证据 |
| --- | --- | --- |
| [BlueZ](../../src/backend/native/bluetooth.rs) 与 [临时代理](../../src/backend/native/agent.rs) | `Connected` 先于 `Paired` 和 `ServicesResolved` 到达时会不会误报成功？授权中途设备被替换、服务重启或用户取消后，旧请求还能否触发连接？仅配对与配对后重试是否相互独立？ | [配对、拒绝与重试](../../scripts/phase2/test_bluetooth_pairing.py) · [设备身份](../../src/backend/native/bluetooth/bond.rs) · [代理退出](../../scripts/phase2/test_agents.py) |
| [通知解析](../../src/backend/native/notifications/protocol.rs)、[记录替换](../../src/backend/native/notifications/store.rs)与[弹窗](../../src/ui/notices.rs) | `urgency` 缺失或无效时是否回退到普通？替换、过期、勿扰和键盘选中是否保持各自语义？同一正文能否只用主题颜色区分等级？ | [通知协议测试](../../src/backend/native/notifications/tests.rs) · [弹窗与历史像素](../../scripts/phase3/test_notifications.py) · [信息中心](../../src/ui/hub.rs) |
| [启动器](../../src/ui/search.rs)与[子进程](../../src/launcher/reap.rs) | 启动尚未返回时，连续按回车和点击能否重复启动？失败后查询与选中项如何恢复？服务退出是否影响已启动的应用及辅助进程？ | [启动与失败路径](../../scripts/phase3/test_launcher.py) · [合成器绑定](../../scripts/phase3/test_bindings.py) |
| [布局](../../src/layout.rs)、[顶栏](../../src/ui/bar.rs)与[输入失效](../../src/ui/interaction.rs) | 从没有读数到 0%、9% 到 10%、99% 到 100% 时，点击范围、选中底色和重绘区域是否与实际内容同步？多屏配置和托盘折叠会不会留下错误的命中区域？ | [缩放与局部重绘](../../tests/render.rs) · [电量与颜色](../../scripts/phase2/test_power.py) · [托盘间距](../../scripts/phase3/test_tray.py) · [跨屏与热重载](../../scripts/test-wayland.py) |

### 已知的服务重启风险

启动器用 `process_group(0)` 创建进程组。systemd 管理的 cgroup 是另一层生命周期边界。试用环境曾观察到两个应用辅助进程留在 SES 服务的 cgroup 中，而该服务使用 `KillMode=control-group`。临时迁出后，两者在重启期间存活。仓库里的[服务定义](../../nix/common.nix)与[应用启动](../../src/launcher/reap.rs)仍值得一起复核。现有回收测试覆盖子进程退出，尚未覆盖服务重启时保留存活应用。复现可使用临时用户服务和无害的测试子进程，避免操作登录桌面。

## 上轮评审的逐项核对

下面保留以 `935baf8` 为起点的 Gemini 评审及 M3.5 至 M5 的处理结果，沿用原编号。既有长测、截图、报告保留。下面的判断不引用新的性能数字。

| 编号 | 核实及处理 | 证据与边界 |
| --- | --- | --- |
| P1-1 | 成立。取消可选 System 与设备菜单分支，两个适配器写入同一 State。新增针对单个活动 Wi-Fi 的断开请求 | [模型](../../src/backend/model.rs)、[同状态对照](../../tests/services.rs)、[隔离断开](../../scripts/phase2/test_disconnect.py)。网络策略仍归 NetworkManager |
| P1-2 | 成立。按实际需求持有系统总线，音频、媒体不单独拉起 logind 监听 | [连接与恢复](SERVICES.md)、[需求测试](../../scripts/phase3/test_service_scope.py)。真实挂起待测 |
| P1-3 | 成立。热重载转入一次性后台任务，合并请求。字体只按字体设置更换，封面可原路径替换。配色更新保留面板 | [重载](../../src/wayland/reload.rs)、[阻塞字体解析测试](../../scripts/test-wayland.py)。首次启动仍需准备字体。单个 fc-match 等待上限两秒，最多接受 4096 字节的字体路径。文件内容可能变化时仍需核对素材 |
| P1-4 | 成立。主循环只持有一个 Feed，按订阅选用 niri、通用协议或模拟桌面 | [适配器](../../src/wayland/desktop.rs)、[协议测试](../../scripts/phase3/test_desktop.py)。无焦点证据时不猜标题 |
| P1-5 | 成立。通知和电源模式均显式开启，配置开关和操作能力分开。依赖过去隐式电源模式的配置需加入开关 | [模块声明](../../src/config.rs)、[门控](../../tests/modules.rs)、[演示](../../src/preview.rs) |
| P1-6 | 两项均成立。剪贴板断线有可取消的退避，恢复时跳过已有选择。原生服务只接受相关设置的投影 | [私有剪贴板](../../scripts/phase3/test_clipboard.py)、[服务范围](SERVICES.md) |
| P2-1 | 部分成立。原先分散的解析、面板、可订阅项和默认值收敛到静态声明，设备合法性核对移至面板旁 | [接入实例](MODULES.md)。新硬件协议仍要实现监控、授权、模型和测试，不用插件系统隐藏这些责任 |
| P2-2 | 成立。预设、自定义调色板、直接覆盖依次解析，渲染和导出读取同一结果 | [颜色模型](../../src/config/theme.rs)、[解析测试](../../tests/themes.rs)、[导出测试](../../tests/theme_cli.rs) |
| P2-3 | 成立。按归属名精确订阅，有界队列溢出恢复列表，保留原有 host | [作用域和突发事件](../../scripts/phase3/test_tray_scope.py) |
| P2-4 | 仍有部分重复计算。一次 dirty 可能遍历所有输出并重算布局。相同需求不重启设备，场景差分避免无变化的提交 | [主循环](../../src/wayland/mod.rs)、[缓冲区](../../src/wayland/surface.rs)。M7 评估分输出失效缓存的收益 |
| P2-5 | 成立。默认 strict 保持原过滤，otp 保留四位端口和年份，off 取消纯数字规则。明确标记的敏感 MIME 始终拒收 | [策略与例子](../phase3/CLIPBOARD.md)。故意不记录被过滤内容 |
| P2-6 | 成立。[字形缓存](../../src/render/text.rs)仍按 512 行和 2048 掩膜阈值清空，缺少独立字节预算 | 私有内容已绕过整行缓存。M7 再按实际字体与缩放评估缓存方案 |
| P2-7 | 成立。仍用单个外接矩形，无遮罩缩放协议时保留透明缓冲兼容路径 | [损伤比较](../../src/render/mod.rs)、[表面创建](../../src/wayland/surface.rs)。保留点击外部关闭和无协议场景语义 |
| P2-8 | 部分成立。已有 TOML 类型和 Rust 构建期验证，确实缺少逐字段 Nix 提示 | [公共模块](../../nix/common.nix)、[构建验证](../../nix/check.nix)。增加预设、三种配置和导出验证。保持一份 Rust 字段契约，尚无机器可读全字段 Schema |
| P3-1 | 成立。私有场景析构清零文本，调试摘要脱敏，清除最后一份缩略图和可写旧缓冲 | [场景](../../src/render/mod.rs)、[缓冲](../../src/wayland/surface.rs)。无法擦写合成器持有的缓冲或保证第三方库删除所有临时副本 |
| P3-2 | 成立。搜索光标、通知折行和提示框仍有字符宽度估算，实际字形使用整形结果 | [搜索](../../src/ui/search.rs)、[通知](../../src/ui/notices.rs)、[提示](../../src/ui/components.rs)。固定字体回归不代表任意字体都能精确定位 |
| P3-3 | 现阶段维持单一默认构建。运行时按消费者启停 | [Cargo 清单](../../Cargo.toml)、[服务测试](SERVICES.md)。有明确体积或依赖需求再评估 feature 拆分 |

### 上轮集成后的独立复查

重新从用户入口检查配置、诊断、事件和服务调用。修复了禁用模拟服务仍显示就绪、无标题消费者还保留标签、自动探测遇到失效套接字未降级、配置错误回显原文、字体解析器超时、剪贴板临时副本和播放启动元数据不完整等问题。[开发记录](PROGRESS.md)保留触发条件与复验结果。

- 复杂度和重复实现方面，硬件面板只保留一套实现。保留介质协议所需的状态机和静态枚举，未增加插件注册服务。模拟器仍需维护确定性样本及动作结果。
- 常驻资源方面，纯时钟和无消费者路径不打开设备总线。多屏、单服务更新、外部名称争用、重新订阅和故障恢复用私有服务复验。字体解析器与导出 CLI 均无需另启守护进程。
- 适配与兼容方面，通用模式忽略 niri 套接字，默认预设保留旧颜色键与几何。通知、电源模式显式启用是有意的行为调整。模板和主程序不调用 DMS。
- 安全与视觉方面，M5 交付时沿用了当时的默认像素基线，后续顶栏差异见[本版记录](PROGRESS.md#复验本版)。权限、只读、旧身份、取消和回退均有测试。主动断开只发给被确认的连接。私有测试与真实登录会话隔离，带敏感标记的剪贴板数据不请求正文。已交给合成器的像素和第三方库内部副本仍受其生命周期约束。
