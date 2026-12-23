# 电池、电源模式与亮度

[English](./power.md) · [模块](./README.zh-CN.md) · [配置](../configuration/README.zh-CN.md) · [CLI 与 IPC](../integration/cli.zh-CN.md)

电池和亮度默认启用，显示在顶栏右侧。电源模式默认关闭。另一个面板 `power` 负责会话操作。

笔记本可以保留这两项读数，再加上电源模式选择。以下配置会替换顶栏右侧的全部条目。

```toml
[bar]
right = ["brightness", "battery"]

[modules]
power-profiles = true
```

想节省顶栏空间，可以隐藏背光百分比，改用 OSD 提示亮度变化。以下配置还会在指定输出上把这两个条目移到控制中心。将 `HDMI-A-1` 换成 `ses stats` 列出的输出名称。输出规则只改变布局，各屏幕上的控件仍操作同一套硬件。

```toml
[bar]
right = ["brightness", "battery", "control-center"]
iconOnly = ["brightness"]

[modules]
battery = true
brightness = true
power-profiles = true
osd = true

[outputs."HDMI-A-1"]
right = ["control-center"]
```

守护进程运行后，可以分别检查三项服务。用 `ses subscribe battery --json` 持续观察变化，其他两个主题也支持 `subscribe`。在面板里用 Tab 或上下键选中一行，按 Enter 执行，Esc 返回或关闭。在合成器中绑定面板和按键命令。以 `--read-only` 启动守护进程会禁止修改。

```sh
ses get battery --json
ses get power-profiles --json
ses get brightness --json
```

## 电池

点击电池或运行 `ses open battery`，再选中电量一行查看详情。根据可用数据，面板会显示外部电源、预计充满或剩余时间、健康度和系统电池数量。闪电图标表示已接入外部电源，即使充电已经停止也会显示。使用电池时，UPower 的低电量、危急或需要采取行动的警告会触发 `danger` 颜色。没有可用的警告级别时，电量不超过 20% 就会变色。

- SES 需要读取系统总线上的 `org.freedesktop.UPower`。总电量取自 `DisplayDevice`。只有一块电池时，健康度优先采用有效且非零的 `Capacity`。否则，需要每块电池都提供满充能量和设计能量，再用两者的总量计算比值。缺失的估计值会省略。
- SES 在 60 毫秒内合并连续的设备和属性信号。没有修改电池的命令。IPC 返回读数，省略设备标识。
- `get` 返回 `unsupported` 表示 UPower 没有发现已接入的系统电池，SES 会隐藏顶栏条目。遇到 `unavailable` 时，检查系统总线和 UPower 后再查询。设 `modules.battery = false` 可停止请求电池数据。

## 电源模式

设置 `modules.power-profiles = true` 后，没有电池的机器也能运行 `ses open power-profiles`。服务就绪时，电池面板也会列出相同的选项。电源模式没有独立的顶栏条目。点击模式或按 Enter 就会立即请求切换。查看勾选标记或查询结果中的 `active` 确认当前模式。

- 系统总线服务 `org.freedesktop.UPower.PowerProfiles` 或旧名称 `net.hadess.PowerProfiles` 至少要提供 `power-saver`、`balanced`、`performance` 中的一种。面板只显示服务提供的模式。没有可识别的模式时返回 `unsupported`，缺少服务时返回 `unavailable`。
- 系统策略必须允许设置 `ActiveProfile`。SES 写入一次后回读结果，随后监听属性变化，不会持续锁定模式。IPC 提供 `active`、`count` 和 `degraded`，省略占用模式的应用及原因。没有切换模式的按键命令。
- 性能受限时，检查 `degraded` 和服务端的限制。切换失败时，检查只读模式与授权，再打开面板查看当前可选模式。

## 亮度

点击太阳图标或运行 `ses open brightness`。点击或拖动滑块即可调节。在顶栏图标或滑块上滚动，或选中滑块后按左右键，每步调节 2 个百分点。可绑定 `ses key brightness-up` 和 `ses key brightness-down`，每步调节 5 个百分点。原生后端的请求范围为 5–100%，会按硬件档位取整。

- 读取需要访问 `/sys/class/backlight`。SES 选择一个有效设备，优先顺序为 `raw`、`platform`、`firmware`。显示的百分比优先使用有效的 `actual_brightness`，否则使用 `brightness`。内核事件和文件变化触发更新，SES 会合并排队的滑块操作。
- 写入通过系统总线上 logind 的 `org.freedesktop.login1.Session.SetBrightness` 完成。能读取却无法调节时，检查 `writable`、只读模式与会话授权。即使检测到 logind，服务仍可拒绝请求。无需更改 sysfs 权限。IPC 省略设备路径。
- 没有背光设备时返回 `unsupported`，图标变暗并隐藏百分比。SES 不支持通过 DDC/CI 控制外接显示器。可设 `modules.brightness = false` 隐藏此控件。夜间色温仅供模拟。
