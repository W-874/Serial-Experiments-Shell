# 配置手册

[English](README.md) · [手册首页](../README.zh-CN.md) · [全部字段与默认值](fields.zh-CN.md) · [配置示例](cookbook.zh-CN.md) · [模块索引](../modules/README.zh-CN.md)

[锁屏外观配置](../../examples/configs/authentication.toml) · [锁屏与登录](../integration/authentication.zh-CN.md)

先写想看到的东西。下面就是一份完整配置，左边放工作区，中间放时钟，右边放音量和电池。没有电池时电量会自行隐藏。

```toml
version = 2

[layout]
left = ["workspaces"]
center = ["clock"]
right = ["audio", "battery"]
```

## 配置文件位置

SES 每次只读一份配置。指定 `--config FILE` 就固定使用它。否则先找 `$XDG_CONFIG_HOME/ses/config.toml`，通常是 `~/.config/ses/config.toml`，再按顺序找 `$XDG_CONFIG_DIRS` 各目录里的 `ses/config.toml`，通常是 `/etc/xdg/ses/config.toml`。相对路径从选中文件所在的目录算起，即便文件本身是软链接。

没找到文件就使用[标准桌面](../../examples/declarative/default.toml)。空文件（包括 Home Manager 的 `settings = {};`）不启动可选模块，也不占屏幕空间。写了 `version = 2`，哪怕只配一个时钟，SES 也只用这份配置，不会再补上标准桌面的其他模块。`ses config init` 可以新建一份标准配置，已有文件不会被覆盖。用 Home Manager 管理时跳过这一步。

## 热重载

保存即可。SES 会跟踪普通写入、编辑器原子替换和 Home Manager 切换软链接。自动查找模式下，新建用户文件就切到用户配置，删除后回退。失效的软链接会报错。重载失败时屏幕会短暂提示，桌面继续用上次生效的配置。缺图只影响背景。换配色时，正在搜索的文字和选区会留下。

下面三条命令分别检查文件、查看单屏结果、查询模块启用原因。

```sh
ses check-config
ses config show --output DP-1
ses config show --module tray
```

## 顶栏布局

顶栏分为 `left`、`center`、`right` 三组。每个组件在同一条顶栏上只能出现一次。`control-center` 控制面板内的按钮顺序。这四组的规则相同。省略某组，SES 可以把已启用的组件自动放进去。写了列表，就只按列出的内容和顺序排列。写 `[]`，这组就会留空。若你写了 `right` 列表，还想显示控制中心按钮，就把 `"control-center"` 放进顶栏的任意一组。省略面板按钮列表后，控制中心可以收纳窄屏上放不下的按钮。

下面这份配置只显示时钟，点击可查看本地日历。

```toml
version = 2

[layout]
center = ["clock"]
```

### 多显示器

`outputs."DP-1".layout.left = []` 只清空左侧。表按字段继承，数组整体替换。把时钟放到 `outputs."DP-1".layout.left` 后，这块屏幕就不会再显示从中间一组继承的时钟。投影时用 `outputs."DP-1".enable = false` 关闭这块屏幕上的全部 SES 界面。只关顶栏用 `outputs."DP-1".layout.enable = false`，只关壁纸用 `outputs."DP-1".modules.wallpaper.enable = false`。详见[多屏和壁纸](../modules/display.zh-CN.md)。

## 模块与面板

写进布局的组件会按默认设置启用。只写 `modules.audio.volumeLimit = 80` 这样的有效参数也会启用模块。没指定位置时，启动器、工作区和标题放左边，时钟居中，大多数状态图标靠右。麦克风、锁屏、电源模式和剪贴板默认进控制中心。比如同时写 `layout.right = []` 和 `modules.audio.enable = true`，顶栏右侧仍会留空，音量面板可用 `ses open audio` 打开。

`enable = false` 优先，布局里还有它时会提示冲突。`layout.hidden` 只隐藏入口，已经启用的功能仍能从命令行调用。单独写隐藏列表不会开启任何功能。用下面的配置可以按快捷键运行 `ses toggle launcher`。

```toml
version = 2

[modules.launcher]
enable = true

[layout]
hidden = ["launcher"]
```

### 后台服务

`clipboard` 会在内存里记录复制的文字和图片。`notifications` 会申请桌面通知服务名，`tray` 可能接管托盘注册。由布局或参数推导启用时会给出提示。确定由 SES 负责后可显式写 `enable = true`。显示网络或蓝牙图标不会自动接管认证。

一个会话里的所有屏幕共用一份剪贴板历史、一个通知服务和一个托盘。只想在投影仪上隐藏剪贴板入口，写 `outputs."HDMI-A-1".modules.clipboard.enable = false`。想停止采集，就在全局写 `modules.clipboard.enable = false`，并删掉分屏配置中显式开启它的设置。全局已关闭剪贴板、托盘或通知时，单块屏幕不能重新开启。

隐私和采集限制、通知历史和超时、勿扰、启动器历史、音量上限、认证代理和 OSD 超时都写在 `outputs` 外面。例如，`modules.clipboard.privacy = true` 会让整个会话的剪贴板在启动时暂停记录。哪些字段可以分屏设置，请查[字段参考](fields.zh-CN.md#新版字段)。

## 外观

用 `theme.preset` 选择[主题](../integration/themes.zh-CN.md)，再在 `theme.palette` 里单独改色。旧写法 `theme.accent` 会覆盖 `theme.palette.accent`，切换预设前记得移除旧字段。自定义颜色对比度过低时，SES 会提醒你，仍保留原色。界面保持直角。

想随时换壁纸，只需配置一次 `modules.wallpaper.enable = true`，以后运行 `ses wallpaper set ~/Pictures/lake.jpg` 即可。`daily` 预设已开启此功能。请省略 `image`。若要指定回退底色 `color`，同时写上 `mode = "fill"`。详见[壁纸设置](../modules/display.zh-CN.md)。

## Nix 设置

[Home Manager](../integration/nix.zh-CN.md) 使用同样的字段。下面这份配置和页首示例等价。

```nix
{
  programs.ses = {
    enable = true;
    settings = {
      version = 2;
      layout = {
        left = [ "workspaces" ];
        center = [ "clock" ];
        right = [ "audio" "battery" ];
      };
    };
  };
}
```

## 升级旧配置

旧布尔开关和 `[bar]` 等旧段落保留原来的默认行为。未标版本、只写主题或服务参数的文件也按旧版读取。想明确用新语义，在文件开头写 `version = 2`。出现模块子表或 `layout` 就会自动选新版。以前用空文件加载标准桌面的用户可改写 `version = 1`。新版布局与旧版顶栏语法混用时会报错。先输出到另一份文件，对照后再切换。

```sh
ses config migrate --config ~/.config/ses/config.toml > ./ses-preview.toml
ses check-config --config ./ses-preview.toml
```

| v1 | v2 |
| --- | --- |
| `modules.tray = true` | `modules.tray.enable = true` |
| `bar.*` | `layout.*` |
| `controlCenter.pinned / order / autoCollect / exclude` | `layout.control-center / layout.hidden` |
| `wallpaper / clipboard / notifications / launcher / tray / osd` | `modules.<name>` |
| `services.volumeLimit` | `modules.audio.volumeLimit` |
| `services.networkAgent / bluetoothAgent` | `modules.network.agent / modules.bluetooth.agent` |
| `outputs.<name>.enable / height / left / center / right / iconOnly` | `outputs.<name>.layout.*` |
| `outputs.<name>.wallpaper / osd` | `outputs.<name>.modules.wallpaper / osd` |

`theme`、`compositor`、`services.readOnly` 和 `services.externalAgents` 可照旧。换目录时检查相对路径。迁移结果写到标准输出，保留原来的服务选择和壁纸模式。之前用纯色背景，升级后想用 `ses wallpaper set` 换图，可以将 `mode` 改为 `"fill"`，再移除 `image` 设置。

## 完整配置文件

- default · [TOML](../../examples/declarative/default.toml) · [Nix](../../examples/declarative/default.nix)
- minimal · [TOML](../../examples/declarative/minimal.toml) · [Nix](../../examples/declarative/minimal.nix)
- clock · [TOML](../../examples/declarative/clock.toml) · [Nix](../../examples/declarative/clock.nix)
- standalone · [TOML](../../examples/declarative/standalone.toml) · [Nix](../../examples/declarative/standalone.nix)
- daily · [TOML](../../examples/declarative/daily.toml) · [Nix](../../examples/declarative/daily.nix)
- lowMemory · [TOML](../../examples/declarative/low-memory.toml) · [Nix](../../examples/declarative/low-memory.nix)
- multiMonitor · [TOML](../../examples/declarative/multi-monitor.toml) · [Nix](../../examples/declarative/multi-monitor.nix)

### 更多示例

| 文件 | 适用情况 |
| --- | --- |
| [minimal.toml](../../examples/configs/minimal.toml) | 工作区、时钟、音量和电量 |
| [clock.toml](../../examples/configs/clock.toml) | 只显示时间，点击打开日历 |
| [laptop.toml](../../examples/configs/laptop.toml) | 笔记本的亮度、电源模式和屏幕提示，音量上限为 85% |
| [workstation.toml](../../examples/configs/workstation.toml) | 台式机顶栏放麦克风，关闭电池和背光 |
| [desktop.toml](../../examples/configs/desktop.toml) | 托盘、通知和壁纸，剪贴板历史启动时暂停 |
| [panels.toml](../../examples/configs/panels.toml) | 无顶栏的只读面板，不启用应用启动器 |
| [coexist.toml](../../examples/configs/coexist.toml) | 沿用其他程序的应用启动器、会话操作和后台服务 |
| [displays.toml](../../examples/configs/displays.toml) | 各屏幕使用不同布局和壁纸 |
| [hidpi.toml](../../examples/configs/hidpi.toml) | 高分辨率屏幕下调整顶栏高度和文字密度 |
| [zh-CN.toml](../../examples/configs/zh-CN.toml) | 设置中文字体，配合已有的 Wayland 输入法搜索 |
| [palette.toml](../../examples/configs/palette.toml) | 修改部分颜色 |
| [terminal.toml](../../examples/configs/terminal.toml) | 用 Foot 打开终端应用，沿用已有的认证代理 |
| [low-memory.toml](../../examples/configs/low-memory.toml) | 去掉标题、专辑封面、历史记录服务和屏幕提示 |

用 `ses config defaults` 查看[标准配置](../../examples/configs/defaults.toml)，用 `ses config presets` 列出七种预设。执行 `ses config defaults --preset daily --format nix > ses.nix` 可保存一份[Home Manager 模块](../integration/nix.zh-CN.md)。
