# 配置手册

[English](README.md) · [手册首页](../README.zh-CN.md) · [全部字段与默认值](fields.zh-CN.md) · [配置示例](cookbook.zh-CN.md) · [模块索引](../modules/README.zh-CN.md)

先写想看到的东西。下面就是一份完整配置，左边放工作区，中间放时钟，右边放音量和电池。没有电池时电量会自行隐藏。

```toml
[layout]
left = ["workspaces"]
center = ["clock"]
right = ["audio", "battery"]
```

## 配置文件位置

SES 每次只读一份配置。指定 `--config FILE` 就固定使用它。否则先找 `$XDG_CONFIG_HOME/ses/config.toml`，通常是 `~/.config/ses/config.toml`，再按顺序找 `$XDG_CONFIG_DIRS` 各目录里的 `ses/config.toml`，通常是 `/etc/xdg/ses/config.toml`。相对路径从选中文件所在的目录算起，即便文件本身是软链接。

没找到文件就使用[标准桌面](../../examples/declarative/default.toml)。空文件只保留基础功能，不启动可选模块，也不占屏幕空间。`ses config init` 可以新建一份标准配置，已有文件不会被覆盖。用 Home Manager 管理时跳过这一步。

## 热重载

保存即可。SES 会跟踪普通写入、编辑器原子替换和 Home Manager 切换软链接。自动查找模式下，新建用户文件就切到用户配置，删除后回退。失效的软链接会报错。重载失败时屏幕会短暂提示，桌面继续用上次生效的配置。缺图只影响背景。换配色时，正在搜索的文字和选区会留下。

下面三条命令分别检查文件、查看单屏结果、查询模块启用原因。

```sh
ses check-config
ses config show --output DP-1
ses config show --module tray
```

## 顶栏布局

把组件放到 `left`、`center` 或 `right`，每组都可以放多个，按写入顺序显示。同一条顶栏上每个组件只能出现一次。`control-center` 依次列出控制中心的按钮，写 `[]` 可以清空。只想看时间时，写下面两行就够了。

```toml
[layout]
center = ["clock"]
```

### 多显示器

`outputs."DP-1".layout.left = []` 只清空左侧。表按字段继承，数组整体替换。投影时用 `outputs."DP-1".enable = false` 关闭这块屏幕上的全部 SES 界面。只关顶栏用 `outputs."DP-1".layout.enable = false`，只关壁纸用 `outputs."DP-1".modules.wallpaper.enable = false`。详见[多屏和壁纸](../modules/display.zh-CN.md)。

## 模块与面板

写进布局的组件会按默认设置启用。只写 `modules.audio.volumeLimit = 80` 这样的有效参数也会启用模块。没指定位置时，启动器、工作区和标题放左边，时钟居中，大多数状态图标靠右。麦克风、夜间色温、锁屏、电源模式和剪贴板默认进控制中心。自己列了控制中心按钮时以你的列表为准。

`enable = false` 优先，布局里还有它时会提示冲突。`layout.hidden` 只隐藏入口，已经启用的功能仍能从命令行调用。单独写隐藏列表不会开启任何功能。用下面的配置可以按快捷键运行 `ses toggle launcher`。

```toml
[modules.launcher]
enable = true

[layout]
hidden = ["launcher"]
```

### 后台服务

`clipboard` 会在内存里记录复制的文字和图片。`notifications` 会申请桌面通知服务名，`tray` 可能接管托盘注册。由布局或参数推导启用时会给出提示。确定由 SES 负责后可显式写 `enable = true`。网络和蓝牙图标不会自动接管认证。

## 外观

在 `theme` 下选择[主题](../integration/themes.zh-CN.md)。想随时换图，开启 `modules.wallpaper.enable` 后运行 `ses wallpaper set ~/Pictures/lake.jpg`。

## Nix 设置

[Home Manager](../integration/nix.zh-CN.md) 使用同样的字段。下面这份配置和页首示例等价。

```nix
{
  programs.ses = {
    enable = true;
    settings = {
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

旧布尔开关和 `[bar]` 等旧段落保留原来的默认行为。未标版本、只写主题或服务参数的文件也按旧版读取。想明确用新语义，在文件开头写 `version = 2`。出现模块子表或 `layout` 就会自动选新版。以前用空文件加载标准桌面的用户可改写 `version = 1`。两种语法不要混用。先输出到另一份文件，对照后再切换。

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

`theme`、`compositor`、`services.readOnly` 和 `services.externalAgents` 可照旧。换目录时检查相对路径。迁移只输出到标准输出，保留原来的服务选择。

## 完整配置文件

- default · [TOML](../../examples/declarative/default.toml) · [Nix](../../examples/declarative/default.nix)
- minimal · [TOML](../../examples/declarative/minimal.toml) · [Nix](../../examples/declarative/minimal.nix)
- clock · [TOML](../../examples/declarative/clock.toml) · [Nix](../../examples/declarative/clock.nix)
- standalone · [TOML](../../examples/declarative/standalone.toml) · [Nix](../../examples/declarative/standalone.nix)
- daily · [TOML](../../examples/declarative/daily.toml) · [Nix](../../examples/declarative/daily.nix)
- low-memory · [TOML](../../examples/declarative/low-memory.toml) · [Nix](../../examples/declarative/low-memory.nix)
- multi-monitor · [TOML](../../examples/declarative/multi-monitor.toml) · [Nix](../../examples/declarative/multi-monitor.nix)

### 旧版示例（版本 1）

| 文件 | 适用情况 |
| --- | --- |
| [minimal.toml](../../examples/configs/minimal.toml) | 工作区、时钟、音量和电量 |
| [clock.toml](../../examples/configs/clock.toml) | 只显示时间，点击打开日历 |
| [laptop.toml](../../examples/configs/laptop.toml) | 笔记本的亮度、电源模式和屏幕提示，音量上限为 85% |
| [workstation.toml](../../examples/configs/workstation.toml) | 台式机顶栏放麦克风，关闭电池和背光 |
| [desktop.toml](../../examples/configs/desktop.toml) | 托盘、通知和壁纸，剪贴板历史启动时暂停 |
| [panels.toml](../../examples/configs/panels.toml) | 无顶栏的只读面板，不启用应用启动器 |
| [coexist.toml](../../examples/configs/coexist.toml) | 沿用其他程序的应用启动器、会话操作和后台服务 |
| [displays.toml](../../examples/configs/displays.toml) | 各屏幕使用不同布局和提示位置 |
| [hidpi.toml](../../examples/configs/hidpi.toml) | 高分辨率屏幕下调整顶栏高度和文字密度 |
| [zh-CN.toml](../../examples/configs/zh-CN.toml) | 设置中文字体，配合已有的 Wayland 输入法搜索 |
| [palette.toml](../../examples/configs/palette.toml) | 修改部分颜色 |
| [terminal.toml](../../examples/configs/terminal.toml) | 用 Foot 打开终端应用，沿用已有的认证代理 |
| [low-memory.toml](../../examples/configs/low-memory.toml) | 去掉标题、专辑封面、历史记录服务和屏幕提示 |
[展开的默认值](../../examples/configs/defaults.toml)适合对照查阅。用它改配色时，先去掉显式写出的调色板。
