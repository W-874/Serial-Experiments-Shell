# 桌面适配与职责

声明一个可选的 TOML 段。默认自动探测，热重载会撤销旧订阅。CLI 的 `--mock` 始终模拟桌面和设备。

```toml
[compositor]
adapter = "auto" # auto | niri | wayland
```

| 选择 | 数据源及显示 | 用户操作 | 降级 |
| --- | --- | --- | --- |
| auto | 绝对路径 NIRI_SOCKET 指向套接字时选择 niri，其余使用 Wayland | 取决于实际适配器 | 无套接字时不尝试专属 IPC。首次连接失败、被拒或两秒内未完成握手时转入通用模式，已确认过的 niri 仍支持断线重连 |
| niri | EventStream 提供每个输出的活动工作区、标题与焦点 | 复核输出和 ID 后发请求，等待事件确认 | 未设置套接字时用 Wayland。通道中断时清空旧状态并按 1 至 60 秒退避，需求消失就停 |
| wayland | ext-workspace-v1 负责分组、输出、活动与紧急状态。wlroots foreign-toplevel 只取已激活窗口，按输出显示标题 | 仅在工作区公布 activate 能力时允许切换，发送 commit 并等 done | 协议各自可缺省，不猜测焦点。标题不可用时收起，OSD 回退到面板、最后交互输出或首屏 |
| --mock | 固定工作区和演示标题 | 进程内切换 | 不连接合成器专属 IPC 或硬件服务 |

所有图形模式需要基础 Wayland 和 layer-shell。两种适配器都支持[启动器快捷键](../phase3/LAUNCHER.md#快捷键)，合成器调用 `ses toggle launcher` 即可。

多屏共享一个[适配器](../../src/wayland/desktop.rs)。没有标题、工作区与活动输出 OSD 消费者时不保持相关订阅。只有工作区或活动输出需要数据时，两种适配器均不保留窗口标题。niri 的 EventStream 仍可能发送窗口事件，恢复标题显示时重新请求快照。只读会话不发出激活请求。`ses stats` 的 compositor 对象给出已选适配器和订阅，保留 v1 的 niri 与 niriListening 字段。诊断只报告标题存在与否。

[通用协议实现](../../src/wayland/desktop/protocols.rs) 依据锁定依赖附带的 XML 及 [ext-workspace-v1](https://wayland.app/protocols/ext-workspace-v1)、[wlr foreign-toplevel v1](https://wayland.app/protocols/wlr-foreign-toplevel-management-unstable-v1)。[ext-foreign-toplevel-list-v1](https://wayland.app/protocols/ext-foreign-toplevel-list-v1) 可以列出窗口，但没有活动状态和输出归属，因此不据此推断焦点。不同合成器可能只支持部分事件。实测公布版本见[协议快照](../protocols.json)。

[私有回归](../../scripts/phase3/test_desktop.py) 在 Sway 创建模拟窗口，执行工作区切换、双屏热插拔、禁用和重新订阅，验证显式通用模式忽略有效的专属套接字。嵌套 niri 验证运行时选择。窗口管理、布局、快捷键、屏幕排列、输入参数、动画、锁屏安全和自动启动由合成器或专用程序承担。
