# 电池、电源模式与亮度

[English](power.md) · [手册首页](../README.zh-CN.md) · [模块索引](README.zh-CN.md) · [会话菜单](session.zh-CN.md) · [屏幕提示](display.zh-CN.md)

没有电池时，SES 会隐藏电量按钮。没有受支持的 Linux 背光设备时，亮度按钮也会隐藏。有背光却无法调节时，按下文检查设备和会话权限。要在笔记本上也关闭亮度功能，在已有配置中设 `modules.brightness.enable = false`。

在笔记本上，可以把亮度和电量放在顶栏，电源模式放进控制中心。

```toml
version = 2
layout.right = ["brightness", "battery", "control-center"]
layout.control-center = ["power-profiles"]
modules.power-profiles.enable = true
```

![电池面板中选中了均衡模式](../../assets/screenshots/battery.png)

## 电池

点击电池图标，再选择电量所在行查看详情。运行 `ses open battery` 也可以打开电池面板。根据硬件提供的信息，这里可以显示外接电源、预计充满或耗尽时间、电池健康度和系统电池数量。

闪电表示外接电源已连接，即使停止充电也会显示。使用电池供电时，UPower 报告低电量、严重不足或需要采取操作时，电量会变成危险色。没有可用的警告级别时，SES 在电量降到 20% 或以下时变色。

SES 通过系统总线读取 UPower 的 `DisplayDevice` 综合电量。单块电池的健康度可以取自有效且非零的 `Capacity`。当所有电池都提供满充能量和设计能量时，也可以用两项合计值相除来计算健康度。缺失的估算值会留空。电池信息只读，60 毫秒内接连到达的变化会合并处理。

`ses get battery --json` 返回 `unsupported` 表示 UPower 没有检测到系统电池。返回 `unavailable` 时，可以检查系统总线上的 `org.freedesktop.UPower` 是否可用。设置 `modules.battery.enable = false` 可以停止请求电池信息。

## 电源模式

电源模式可以独立使用。台式机上写 `layout.right = ["power-profiles"]` 就能把它放进顶栏，也可以启用该模块后用 `ses open power-profiles` 打开。电池面板里也能切换模式。`power` 打开的是[会话菜单](session.zh-CN.md)。

点击模式或选中后按 Enter 会立即请求切换。SES 只发送一次请求，接着读取当前模式，并跟随系统后续的变化。它不会锁定电源模式，也没有直接指定模式的按键命令。只读模式和系统权限都可能阻止切换。

系统总线上需要有 `org.freedesktop.UPower.PowerProfiles` 或旧版的 `net.hadess.PowerProfiles` 服务。`power-saver`、`balanced` 和 `performance` 这三种模式里，只显示服务提供的选项。`ses get power-profiles --json` 可以查看 `active`、`count` 和 `degraded`。性能受限时，可以查看服务给出的限制原因。没有服务时返回 `unavailable`，列表中没有受支持的模式时返回 `unsupported`。

## 亮度

点击太阳图标或运行 `ses open brightness`，再点击或拖动滑块。在顶栏图标或滑块上滚动，或选中滑块后按左右键，每次调节两个百分点。给[快捷键](../integration/compositors.zh-CN.md)绑定 `ses key brightness-up` 和 `ses key brightness-down` 可以每次调节五个百分点。调节范围是 5–100%，会四舍五入到硬件支持的档位。

SES 从 `/sys/class/backlight` 选择一个有效设备，优先顺序为 `raw`、`platform`、`firmware`。`actual_brightness` 有效时优先读取它，否则读取 `brightness`。内核事件和文件变化会更新读数。使用 DDC/CI 的外接显示器需要另用工具调节。夜间色温可以在合成器或专用工具里设置。

调节请求通过 logind 的 `org.freedesktop.login1.Session.SetBrightness` 发送。快速拖动时，多个请求可能合并。如果能看到亮度却无法调节，可以查看 `ses get brightness --json` 中的 `writable` 和当前会话的权限。有可用的写入接口时，logind 仍可能拒绝具体请求。无需修改 sysfs 权限。

## 给副屏留出空间

这份配置隐藏了亮度百分比，开启了屏幕提示，并把副屏上的两个控件都收进控制中心。把 `HDMI-A-1` 换成 `ses stats` 里的显示器名称。两块屏幕上的按钮仍然调节同一块背光。

```toml
version = 2
layout.right = ["brightness", "battery", "control-center"]
layout.iconOnly = ["brightness"]
modules.power-profiles.enable = true
modules.osd.enable = true
outputs.HDMI-A-1.layout.right = ["control-center"]
outputs.HDMI-A-1.layout.control-center = ["brightness", "battery", "power-profiles"]
```

要持续查看变化，把 `get` 换成 `subscribe`，例如 `ses subscribe battery --json`。这些 [IPC 订阅主题](../integration/ipc.zh-CN.md)不包含电池标识、背光路径或占用电源模式的应用名称。
