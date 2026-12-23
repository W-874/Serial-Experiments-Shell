# 配置配方

[English](cookbook.md) · [手册](../README.zh-CN.md) · [配置手册](README.zh-CN.md) · [首次使用](../getting-started/tutorial.zh-CN.md) · [故障排查](../getting-started/troubleshooting.zh-CN.md)

[选择布局](#选择布局) · [适配硬件](#适配硬件) · [文字与颜色](#文字与颜色) · [桌面服务](#桌面服务) · [脚本与恢复](#脚本与恢复)

## 组合配方

以下命令在源码根目录执行，假定能从 PATH 找到 `ses`。先选一个完整示例，把第二行的路径换成相应文件。下面会在私有临时目录创建一份试用配置。

```sh
trial=$(mktemp -d) &&
cp examples/configs/minimal.toml "$trial/ses.toml" &&
ses check-config --config "$trial/ses.toml" &&
printf '%s\n' "$trial/ses.toml"
```

- 编辑打印出的文件。遇到已有的表，就在表内修改或添加设置。每个表和键只定义一次，数组会整组替换。使用相对路径的素材也要按原目录结构放在副本旁边。每个 SES 实例只读取一个配置文件。
- 每次修改后运行 `ses check-config --config "$trial/ses.toml"`。要实时预览，请在尚未运行 SES 的[兼容会话](../integration/compositors.zh-CN.md)中，用同一终端执行 `ses daemon --read-only --config "$trial/ses.toml"`。只读模式仍能为顶栏预留空间、绘制壁纸和屏幕提示（OSD）。完全离线的预览方法见配方 17。
- 在连接同一 Wayland 显示的另一终端运行 `ses stats` 查看结果。按 Esc 从面板返回终端。保存文件会触发重载，也可执行 `ses reload`。要更换路径或启动参数，用 `ses quit` 结束**自己启动的试用实例**后再启动。不要退出原本就在运行的实例。
- 确定长期使用后，把验证过的设置合并到选定的 `ses/config.toml` 或 [Nix 配置](../integration/nix.zh-CN.md)。保留原来能用的启动命令和配置。

## 选择布局

### 1. 只显示时间

选用 [clock.toml](../../examples/configs/clock.toml)。它清空顶栏左右两侧并关闭不需要的模块。正中显示本地时间，采用 24 小时制。点击时钟可打开日历。若只想看时间，在原有的 `[modules]` 表里加上 `calendar = false`。此时媒体和通知也已关闭，`ses open hub` 会返回 `unavailable`，时间仍然可见。

### 2. 替换 Waybar

以 [coexist.toml](../../examples/configs/coexist.toml) 为起点，在没有第二个顶栏占位的测试会话中试用。SES 无法导入 JSONC、CSS 或脚本模块，需要用 TOML 重新安排布局。下面把工作区和焦点窗口标题放在左侧，时钟居中，设备状态放在右侧。

```toml
[bar]
left = ["workspaces", "window-title"]
center = ["clock"]
right = ["network", "audio", "battery", "control-center"]
iconOnly = ["network"]
```

让一个窗口获得焦点，在 `ses stats` 中查看 `outputs[].workspaces` 和 `outputs[].hasTitle`。这两项各自依赖合成器提供的数据。自定义命令留在合成器的快捷键配置中。迁移托盘时，先确定只保留一个可见托盘，再把 `"tray"` 加入 `right` 并启用 `modules.tray`。更改自启动前先看[迁移指南](../getting-started/migration.zh-CN.md)。

### 3. 保留现有 Shell，只使用个别面板

[panels.toml](../../examples/configs/panels.toml) 提供只读面板，不显示顶栏。运行 `ses daemon --config examples/configs/panels.toml`，再在另一终端执行 `ses open audio`。桌面上方应出现音频面板，按 Esc 关闭。只想用[媒体控制](../modules/media.zh-CN.md)时，可用 `--read-only` 配合 [media.toml](../../examples/media.toml)，再试 `ses open media`。实际播放器需要支持 MPRIS。

保留原 Shell 的通知服务、托盘、壁纸、剪贴板管理器和快捷键。SES 中的对应模块保持关闭。仅隐藏顶栏不会停用后台服务。

### 4. 把 SES 用作完整桌面 Shell

在独立的测试登录会话中使用 [desktop.toml](../../examples/configs/desktop.toml)。同一账号下的第二个 Wayland 显示仍可能共用会话总线。需要独立接管服务时，请使用单独的测试账号。先逐项阅读[迁移步骤](../getting-started/migration.zh-CN.md)。保留终端快捷键、[可信的锁屏器](../modules/session.zh-CN.md)、系统授权代理、Wi-Fi 认证代理和原有登录选项。

```sh
ses check-config --config examples/configs/desktop.toml &&
ses daemon --config examples/configs/desktop.toml
```

此命令启用**可写**的设备控制，以及启动器、托盘、通知、OSD 和壁纸。剪贴板采集初始为暂停状态。依次检查 `ses open launcher`、`ses open control-center`、`ses get tray` 和 `ses get notifications`。在 `ses stats` 中，`services.mode` 应为 `native`，`clipboard.privacy` 应为真。该示例允许 SES 临时弹出蓝牙授权提示。[daily.toml](../../examples/daily.toml) 还会记录应用启动情况，并在支持的环境中立即开始采集剪贴板。测试通过后选一种自启动方式。窗口管理和全局快捷键仍由合成器负责。

## 适配硬件

### 5. 笔记本顶栏

[laptop.toml](../../examples/configs/laptop.toml) 显示电量和音量，网络与亮度只显示图标，蓝牙、麦克风和电源入口放在控制中心。该示例启用 OSD 和电源模式，使用外部认证代理，将 SES 发出的音量请求限制在 85% 以内。

运行 `ses get battery`、`ses get brightness` 和 `ses get power-profiles` 检查[笔记本相关功能](../modules/power.zh-CN.md)。三者分别需要 UPower、Linux 背光设备和电源模式服务。修改亮度还需要 logind 和可写模式。硬件或服务缺失时可关闭对应模块。已有音量提示程序时，设置 `modules.osd = false`。

### 6. 台式机顶栏

[workstation.toml](../../examples/configs/workstation.toml) 保留网络、麦克风和音量入口，关闭电池、亮度和电源模式，固定蓝牙和锁屏入口。使用 PulseAudio 或 PipeWire 的 Pulse 兼容服务时，可用 `ses get audio` 和 `ses get microphone` 检查。请用 `ses open microphone` 查看[输入设备](../modules/audio.zh-CN.md)。点击顶栏中的麦克风图标会立即切换静音状态。运行 `ses open control-center` 查看固定项。锁屏需要可写会话和独立锁屏器。通过 DDC/CI 调节外接显示器亮度时，请保留原有工具。

### 7. 降低旧电脑的内存占用

试用 [low-memory.toml](../../examples/configs/low-memory.toml)。它保留工作区、时间、音量和电池，跳过媒体封面与窗口标题跟踪，关闭启动器、托盘、壁纸和历史记录。没有电池时，移除 `"battery"` 并设置 `modules.battery = false`。还要精简布局时，可从配方 1 开始。

在相同分辨率和缩放下，等待同样长的预热时间，关闭所有面板，再比较空闲内存。查看 `ses stats` 的 `cacheBytes`、各输出的 `shmBytes` 和 `services.subscriptions`，借此分析部分开销。总内存请参考[进程测量方法](../performance/README.zh-CN.md)。每次只加回一个功能。

### 8. 关闭所有不需要的模块

从 [clock.toml](../../examples/configs/clock.toml) 开始，按需打开模块。要保留时钟和音量、关闭信息中心，把原来的 `right` 改成 `["audio"]`，把 `[modules]` 内的 `audio` 改成 `true`，再加入 `calendar = false`。保留 `microphone = false`。音量和麦克风共用音频后端，但各有开关。

从顶栏移除入口后，它可能转入控制中心。`controlCenter.autoCollect = false` 仍允许固定项和 CLI 面板。将对应的 `modules` 开关设为 `false` 才能在所有输出上停用相应功能，包括后台服务。试用 `ses open audio` 和 `ses get microphone`，后者应返回 `disabled`。省略开关前请查阅[模块默认值](fields.zh-CN.md)。

## 文字与颜色

### 9. 调整字体

用 `fc-match 'JetBrains Mono'`、`fc-match 'Noto Sans CJK SC'` 和 `fc-match 'JetBrainsMono Nerd Font'` 核对实际匹配的字体族。选择已安装的字体，或填写可读字体文件的绝对路径。配置检查通过时还没有实际加载字体。

```toml
[theme]
font = "JetBrains Mono"
cjkFont = "Noto Sans CJK SC"
iconFont = "JetBrainsMono Nerd Font"

[bar]
height = 30
```

使用开头创建的试用目录，执行 `ses render hub --config "$trial/ses.toml" --out "$trial/fonts.png"`。在生成的图片中检查中文和图标。顶栏高度以逻辑像素调整可用空间，字号固定。需要放大内容时，可搭配合成器缩放和 [HiDPI 布局](../../examples/configs/hidpi.toml)。原地替换同一路径的字体文件后，请重启 SES。

### 10. 在搜索框输入中文

使用 [zh-CN.toml](../../examples/configs/zh-CN.toml) 并安装中文字体。在会话中启动带 Wayland 前端的 Fcitx5，选择 Rime 输入方案，用 `wayland-info | grep zwp_text_input_manager_v3` 检查协议。[原生启动器](../modules/launcher.zh-CN.md)支持只读搜索。模拟启动器不建立应用索引，也不提供搜索。

```sh
ses daemon --read-only --config examples/configs/zh-CN.toml
```

在另一终端执行 `ses open launcher`，切换输入法，输入“中文”并选择候选词。即使没有匹配的应用，搜索框也应显示上屏的文字。按 Esc 退出。启动器会向输入法提供上下文，请使用可信输入法。凭据提示页不会启用此协议。

### 11. 使用自定义颜色

可以从 [palette.toml](../../examples/configs/palette.toml) 开始，也可以只合并几个颜色项。要采用 `theme.palette` 中的颜色，先移除 `theme.accent` 等会覆盖它的直接设置。

```toml
[theme]
preset = "ses"

[theme.palette]
background = "#0c131c"
surface = "#111c29"
accent = "#83e8ca"
onAccent = "#0c131c"
```

把 `ses theme check --config examples/configs/palette.toml` 和 `ses theme show --config examples/configs/palette.toml` 中的路径换成自己的文件。检查最终颜色以及选中项的底色和文字是否清晰。SES 会拒绝对比度不足的配置。详见[颜色用途与预设](../integration/themes.zh-CN.md)。

### 12. 让终端与 SES 共用调色板

以 [foot](../../examples/themes/foot.ini.tmpl) 为例，从 SES 实际读取的同一份 TOML 导出。下面用 foot 自带的解析器检查临时配置片段。请使用支持模板中 `[colors-dark]` 和 `[colors-light]` 两节的 foot 版本。

```sh
(
  set -eu
  out=$(mktemp -d)
  ses theme export --config examples/configs/palette.toml --template examples/themes/foot.ini.tmpl > "$out/ses.ini"
  foot --check-config --config="$out/ses.ini"
  printf '%s\n' "$out/ses.ini"
)
```

检查打印路径指向的文件。使用默认 XDG 目录时，备份已有片段，再将新文件保存为 `~/.config/foot/ses.ini`。在 `foot.ini` 的 `[main]` 下加入 `include=~/.config/foot/ses.ini`。打开新终端查看选区和光标。更改调色板后需要重新导出，SES 不会改写应用的配置文件。kitty 和 Alacritty 的用法见[其他终端模板](../integration/themes.zh-CN.md)。

## 桌面服务

### 13. 关闭剪贴板历史

把下面的设置合并到启动 SES 时读取的配置中。移除顶栏和控制中心里多余的 `"clipboard"` 入口。

```toml
[modules]
clipboard = false
```

重载后，在 `ses stats` 中检查 `clipboard.listening` 为假、`clipboard.count` 为零。停用模块会丢弃 SES 内存中的历史，其他管理器保有各自的数据。要临时暂停，用 `ses open clipboard` 打开面板并按 F2。进入隐私模式会清空历史。F3 只清空记录，采集继续。[过滤规则](../modules/clipboard.zh-CN.md)可能漏掉敏感内容。

### 14. 让 SES 管理通知

运行 `busctl --user --acquired list | grep -F org.freedesktop.Notifications` 检查会话总线。在测试会话中安排交接。其他通知服务仍负责接收时，保持 SES 通知模块关闭。原生可写模式下，如果名称被占用，启用该模块的 SES 会等待，之后可能取得名称。

```toml
[modules]
notifications = true

[notifications]
historyLimit = 30
timeoutMs = 4000
quiet = false
popups = true
```

用 `ses get notifications` 检查 `status` 是否为 `ready`。收到正常应用提醒后，运行 `ses open notifications`，新消息应出现在本地历史中。勿扰模式会抑制弹窗并保留历史。旧服务的历史仍由旧服务保存。回退时，关闭该模块，恢复原[通知服务](../modules/notifications.zh-CN.md)并确认它已重新取得名称。

### 15. 为多个显示器设置不同顶栏

从 `ses stats` 的 `outputs[].name` 读取准确名称，注意大小写。[displays.toml](../../examples/configs/displays.toml) 在 DP-1 上扩展顶栏，在 HDMI-A-1 上隐藏顶栏。下面的精简示例还会在演示屏幕上关闭 OSD。

```toml
[modules]
osd = true

[osd]
output = "all"

[outputs."DP-1"]
height = 32
right = ["network", "audio", "control-center"]

[outputs."HDMI-A-1"]
enable = false

[outputs."HDMI-A-1".osd]
enable = false
```

未匹配的输出继承全局布局。[壁纸](../modules/display.zh-CN.md)有独立的分屏开关。把 `ses open audio --output DP-1` 中的名称换成实际名称，检查 `panelOutput`。单独关闭顶栏仍可打开面板。显示器排列和缩放在合成器中设置。

## 脚本与恢复

### 16. 用脚本打开面板

安装 `jq`、启用音频模块后，下面的脚本只在 SES 有可用音量读数时打开面板。保存为 `ses-audio.sh`，在守护进程所在的会话中运行 `sh ses-audio.sh`。

```sh
#!/bin/sh
set -eu
snapshot=$(ses get audio --json)
printf '%s\n' "$snapshot" | jq -e '.status == "ready" and (.volume != null)' >/dev/null
ses open audio
```

成功时会收到 JSON 格式的面板响应。查询失败或没有可用输出时，脚本以非零状态退出。重复执行 `open` 会让同一面板保持打开。需要按键开关面板时，在合成器里绑定 `ses toggle audio`。用 `ses subscribe audio --json` 持续接收更新，按 Ctrl+C 结束客户端。操作超时后先核对状态，再决定是否重试。详见 [CLI 与 IPC](../integration/cli.zh-CN.md)。

### 17. 在不影响当前桌面的情况下试用 SES

在新目录里离线渲染 PNG。此预览使用示例数据和已安装的字体，无需守护进程、合成器或设备访问。

```sh
(
  set -eu
  out=$(mktemp -d)
  ses check-config --config examples/configs/minimal.toml
  ses render bar --config examples/configs/minimal.toml --out "$out/bar.png"
  printf '%s\n' "$out/bar.png"
)
```

用图片查看器打开打印出的路径。要看实时读数，可用配方 3 打开真实的 Wayland 面板，它会暂时取得键盘焦点。`daemon` 配合 `--mock` 或 `--read-only` 仍会创建真实图层。

### 18. 升级后出错，恢复旧版本

手动安装独立可执行文件、用户 TOML 无需额外素材时，可在升级前把匹配的一对文件保存到私有目录。记下打印出的路径。使用相对路径素材时，还须保留完整的目录结构。由包管理器安装时，请通过原管理器保留旧包或旧代。

```sh
(
  set -eu
  saved=$(mktemp -d "$HOME/ses-rollback.XXXXXXXX")
  cp "$(command -v ses)" "$saved/ses"
  cp "${XDG_CONFIG_HOME:-$HOME/.config}/ses/config.toml" "$saved/config.toml"
  "$saved/ses" check-config --config "$saved/config.toml"
  printf '%s\n' "$saved"
)
```

如果升级失败，先确认故障实例是否还在运行，只停止该 SES 实例。手动启动时使用匹配版本的客户端执行 `ses quit`，托管实例交给用户服务管理器。进入备份目录，先运行 `./ses check-config --config config.toml`，再在测试会话中运行 `./ses daemon --read-only --config config.toml`。在另一终端进入同一目录，用 `./ses stats` 检查。试用结束后，一并恢复匹配的可执行文件、配置和启动项。

使用 [Nix](../integration/nix.zh-CN.md) 时可回到上一代，或恢复原来的输入、锁文件和设置，构建通过后再部署。确认顶栏或独立面板、通知归属、锁屏器和快捷键都符合预期。必要时先[切回原 Shell](../getting-started/migration.zh-CN.md)，再继续排查。
