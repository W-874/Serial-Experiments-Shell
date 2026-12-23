# 会话菜单与锁屏请求

[English](session.md) · [模块](README.zh-CN.md) · [配置](../configuration/README.zh-CN.md) · [电池与电源模式](power.zh-CN.md)

**请保留可用的锁屏器及其直接快捷键。** SES 会请求当前会话锁屏。锁屏界面和密码验证由外部锁屏器负责。仅打开面板不能保护桌面。

## 会话菜单

`modules.power` 默认为 `true`，电源按钮默认位于顶栏右侧，用来打开当前登录会话的操作菜单。以下配置只在顶栏显示会话按钮，其他已启用的面板仍可通过命令访问。

```toml
[bar]
left = []
center = []
right = ["power"]
```

左击按钮或运行 `ses open power`。`ses toggle session` 也控制同一个面板，返回值中使用 `power`。点击可用的操作先查看说明，决定执行后再点单独的确认按钮。**请先保存工作**，尤其是注销、重启或关机前。注销会直接调用终止会话的方法。

| 按钮 | 原生请求 | 可用条件 |
|---|---|---|
| 锁定 | `Session.Lock` | 需要启用 `modules.lock`，也要有响应请求的锁屏器才能保护屏幕。 |
| 睡眠 | `Manager.Suspend` | 需要 `CanSuspend` 允许。 |
| 休眠 | `Manager.Hibernate` | 仅在 `CanHibernate` 允许时显示。 |
| 注销 | `Session.Terminate` | 终止当前登录会话，未保存的工作可能丢失。 |
| 重启 | `Manager.Reboot` | 需要 `CanReboot` 允许。 |
| 关机 | `Manager.PowerOff` | 需要 `CanPowerOff` 允许。 |

原生后端需要系统 D-Bus 上的 `org.freedesktop.login1` 服务。SES 通过 `GetSession("auto")` 查找当前会话，并检查 `Active` 和 `LockedHint`。仅在会话处于活动状态且未锁定时才能继续。对于整机操作，只有服务返回 `yes` 或 `challenge` 时才能尝试执行，否则对应选项会被禁用或隐藏。SES 允许系统发起交互认证。系统策略和抑制锁仍然有效。请保留会话中的认证代理。SES 不会提权或绕过拒绝结果。

如果习惯用键盘操作并且已能直接调用锁屏器，可以隐藏顶栏，保留会话菜单并移除其中的锁定操作。在[合成器](../integration/compositors.zh-CN.md)中绑定 `ses toggle power`。设置 `lock = false` 也会禁用独立锁屏面板。

```toml
[bar]
enable = false

[modules]
power = true
lock = false
```

## 锁屏请求

`modules.lock` 默认为 `true`，[控制中心](panels.zh-CN.md#控制中心)默认固定此项。点击控制中心的锁形图标、选择会话菜单里的“锁定”或运行 `ses open lock`，都会进入确认页。以下配置在顶栏右侧直接显示锁形图标，仍可通过 CLI 打开会话菜单。

```toml
[bar]
right = ["lock"]
```

下面的配置禁用会话菜单，同时保留控制中心里的锁定入口和 `ses open lock`。设置 `power = false` 也会禁用 `session` 观察主题。没有单独的 `lock` 主题，也没有跳过确认的快捷命令。

```toml
[bar]
right = ["control-center"]

[modules]
power = false
lock = true

[controlCenter]
autoCollect = false
pinned = ["lock"]
```

确认原生锁屏请求后，SES 最多等待三秒，检查 logind 的 `LockedHint` 是否变为真。出现“`未确认锁定，请检查会话锁屏器`”表示未能确认锁定。此时请留在电脑旁，使用已知可靠的锁屏器，并检查它能否响应 logind 请求并报告锁定状态。即使收到了锁定提示，这也是会话报告的状态。SES 无法验证锁屏界面是否真正保护了每块屏幕。

## 导航、权限与取消

- 用 Tab 或方向键移动焦点，Home 或 End 跳到首尾，Enter 或空格激活焦点所在的控件。未选中任何控件时，第一次按 Enter 只会设置焦点。确认页有独立焦点，继续前请看清提示。
- 按 Esc 返回上一级或关闭根面板。确认前也可以点返回箭头、点击面板外部或运行 `ses close` 离开。已经提交的操作无法通过关闭面板撤销。需要外部认证时，SES 可以让出面板的输入焦点。
- 发送请求前，SES 检查所选操作、服务状态版本和会话能力。执行前还会再次检查登录服务的所有者、会话身份及前台状态。会话发生变化后请重新核对。超时或服务重启后，避免自动重试。
- `services.readOnly = true` 或 `--read-only` 会阻止请求，独立锁屏面板不可用。会话菜单可以显示只读状态。`--mock` 模拟确认流程，不执行系统操作。模拟锁屏后桌面仍可访问。

## 不执行操作的排查方法

想离线查看界面，可选一个尚未占用的 PNG 文件名运行预览。预览使用合成数据，无需 logind 会话。

```sh
ses render power-confirm --out session-preview.png
```

同一显示会话中有守护进程运行且已启用 `power` 时，可直接读取能力，无需打开确认页。用 Ctrl+C 停止订阅。

```sh
ses stats
ses get session --json
ses subscribe session --json
```

仅显示会话按钮不会持续订阅会话能力。打开相关面板或观察 `session` 时才会请求数据。服务就绪后，返回值包含 `active`、`suspend`、`hibernate`、`reboot` 和 `shutdown`，没有用于验证锁屏的字段。这些信息会反映会话活动状态及系统能力，分享诊断结果前请先检查。

如果菜单提示服务不可用，请检查系统总线、登录服务和守护进程所属的登录会话。如果控件不可用，请查看 `active`、相应的能力字段和只读设置。如果授权失败，请检查现有认证代理和本机策略。排除问题后重新打开面板。`ses quit` 只退出 SES。
