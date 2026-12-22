# 架构与模块接入

## 依赖变化

| 入口 | 935baf8 | 当前 |
| --- | --- | --- |
| 硬件 | 原生 System 同步到 State，模拟路径另画菜单 | 适配器直接发布同一 [State](../../src/backend/model.rs)，面板共用布局、反馈、权限和确认页 |
| 桌面 | App 保存 niri 连接、重连令牌和 Mock 实例 | [Feed](../../src/wayland/desktop.rs) 选择一个来源。UI 只使用 Desktop 和 Workspace |
| 配置 | TOML 映射、菜单名单和读者名单独立维护 | [模块声明](../../src/config.rs) 生成 ID、显示名、启用默认值、公开面板、只读主题和订阅标志 |
| 热重载 | 主循环读文件并重建字体和全部缓冲 | [后台校验](../../src/wayland/reload.rs) 后发布，按资源差异更新 |
| 外部服务 | 一个配置对象导致无关订阅失效 | [Demand](../../src/backend/model.rs) 合并消费者，同一提供者每个进程只有一份计划 |

## 模块示例

以电源模式为例，新增一个同类的独立面板按职责完成以下工作。

1. 在 [modules!](../../src/config.rs) 声明 ID、标签和标志。电源模式为 panel、opt_in、observable，不是常驻服务。CLI 和 IPC 采用同一列表。仅在确实需要栏位、收纳顺序或别名时扩展对应策略。
2. 复用已有提供者时直接消费快照。例如麦克风和音量共享 Audio。新数据来源则在 [model](../../src/backend/model.rs) 声明 Provider、快照和脱敏诊断，增加 [命令路由](../../src/backend/mod.rs) 与 [模拟数据](../../src/backend/mock.rs)。
3. 原生设备的权限、订阅、快照、写入回读在 [适配器](../../src/backend/native/profiles.rs) 完成。将新提供者接入 [分发](../../src/backend/native/mod.rs) 和 [监督器](../../src/backend/native/supervisor.rs)。只投影它读取的设置。
4. 在 [设备视图](../../src/ui/services.rs) 生成能力允许的目标并在 accepts_device 复查身份、revision 和只读限制。普通面板通过 section 自动请求提供者。像电池面板嵌入电源模式这样的额外消费者在 [panel_demand](../../src/ui/interaction.rs) 声明。无需在主循环中为每个面板建分支。
5. 在 [模块开关](../../tests/modules.rs)、[状态对照](../../tests/services.rs) 和 [私有服务](../../scripts/phase2/test_profiles.py) 验证禁用、服务退出、拒绝、旧目标和独立面板。原生服务的复杂度来自协议，不承诺固定文件数量。

Shell 负责呈现和用户明确发出的受支持请求。合成器策略边界与降级见[支持矩阵](COMPOSITOR.md)。模拟启动器不执行程序，模拟会话操作只展示确认结果，模拟托盘和剪贴板不获取真实数据。
