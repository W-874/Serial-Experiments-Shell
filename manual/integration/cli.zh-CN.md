# 命令行

[English](cli.md) · [手册首页](../README.zh-CN.md) · [快捷键](compositors.zh-CN.md) · [IPC 与脚本](ipc.zh-CN.md) · [主题命令](themes.zh-CN.md)

想用快捷键打开启动器，可以在合成器中绑定 `ses toggle launcher`。想从终端打开音量面板，在同一个 Wayland 会话里运行 `ses open audio` 即可。本页命令适用于 sh、Bash、zsh 和 fish。

## 启动和退出

| 命令 | 用途 |
| --- | --- |
| `ses daemon` | 在前台启动 SES，运行期间保留这个终端 |
| `ses daemon --config FILE` | 这次启动使用指定配置 |
| `ses daemon --read-only` | 查看真实读数，禁止操作设备 |
| `ses check-config` | 查找并检查[当前选中的配置](../configuration/README.zh-CN.md#配置文件位置)，无需启动 SES |
| `ses check-config --config FILE` | 检查指定文件，包括正在使用的壁纸和封面图片 |
| `ses reload` | 重新读取同一个文件，例如只替换了图片时 |
| `ses stats` | 查看屏幕名称、当前面板、服务状态和资源占用 |
| `ses quit` | 退出当前显示上的 SES，其他应用继续运行 |

同一个 Wayland 显示只能运行一个实例。`--config` 和 `--read-only` 可以一起用。只读限制持续到退出，期间仍能搜索应用、查看面板，显示顶栏、壁纸和屏幕提示。启动程序、切换工作区、操作设备，以及剪贴板、通知和托盘服务都会停用。详见[和其他桌面 Shell 共用](../getting-started/migration.zh-CN.md)。

`--config` 只指定一次，文件必须存在。自动查找时优先用用户配置，再查系统配置。修改被拒绝时保留上次有效设置。缺少图片会提示警告。用 `ses launcher clear-history` 可以清除 SES 自己的应用排序记录，无需启动后台。

## 配置与图片

用 `ses config presets` 查看可选预设。导出配置不需要运行中的桌面，也无需安装 Nix。重定向输出前先确认文件名没有被占用，以免覆盖原文件。

```sh
ses config presets
ses config defaults --preset minimal --format toml
ses config defaults --preset lowMemory --format json
ses config defaults --preset daily --format nix > ses.nix
ses config defaults --preset daily --format nix --settings-only > ses-settings.nix
```

可选的预设有 `default`、`minimal`、`clock`、`standalone`、`daily`、`lowMemory` 和 `multiMonitor`。`daily` 会开启剪贴板记录、托盘和通知。导入 [SES 的 Home Manager 模块](nix.zh-CN.md)后，可以选用 `imports = [ ./ses.nix ];`，也可以在已经启用 SES 的模块里写 `programs.ses.settings = import ./ses-settings.nix;`。两种方式任选一种。

完整参数见 `ses config --help` 和 `ses wallpaper --help`。下面的命令可以分别使用。

```sh
ses config init
ses config defaults
ses config show --output DP-1 --module clock
ses config migrate --config ./old.toml
ses check-config --schema-only --config ./config.toml
ses wallpaper set ~/Pictures/lake.jpg
ses wallpaper get --json
ses wallpaper reset --output DP-1
ses wallpaper reload
```

`init` 新建用户文件，`defaults` 输出标准配置。`show` 解析磁盘上的声明，重载失败时它可能和正在运行的会话不同。`migrate` 输出转换结果，原文件不变。`--schema-only` 跳过外部图片和会话服务。详见[壁纸优先级与存放位置](../modules/display.zh-CN.md)。

## 打开面板

```sh
ses open audio
ses toggle hub
ses close
```

`open` 遇到已经打开的面板会保持原样。在同一块屏幕上对同一个顶层面板再次执行 `toggle` 就能关闭它。目标屏幕变了，面板就会在新屏幕上打开。所有屏幕共用一个面板，打开另一个面板会替换当前面板。`close` 会连同子页面一起关闭，已经发出去的操作无法撤回。

想指定屏幕，在命令后面加 `--output` 和 `ses stats` 列出的完整名称，例如 `ses open calendar --output DP-1`。省略时优先使用有焦点的屏幕，无法判断时用第一块。

| 面板名 | 打开的内容 |
| --- | --- |
| `launcher` | [应用启动器](../modules/launcher.zh-CN.md) |
| `clock` 或 `hub`、`calendar`、`media` | [时钟面板](../modules/panels.zh-CN.md)、日历或媒体控制 |
| `control-center` | 快捷设置和收纳的按钮 |
| `audio`、`microphone` | [音频设备](../modules/audio.zh-CN.md) |
| `network`、`bluetooth` | [网络连接和蓝牙设备](../modules/radios.zh-CN.md) |
| `battery`、`brightness`、`power-profiles` | [电池、屏幕亮度和电源模式](../modules/power.zh-CN.md) |
| `power` 或 `session`、`lock` | [会话操作](../modules/session.zh-CN.md)或锁屏确认 |
| `notifications`、`clipboard`、`tray` | 通知历史、剪贴板历史或应用菜单 |

可用 `ses config show --module tray` 检查启用原因。遇到 `output-unavailable` 时用 `ses stats` 核对显示器名称。只读会话不会接管通知、剪贴板或托盘。

## 绑定硬件按键

`ses key mute` 这样的命令会直接操作当前设备。按需选择一条即可。

| `ses key` 后面的按键名 | 效果 |
| --- | --- |
| `volume-up`、`volume-down` | 每次调节五个百分点，最低 0，上限取 100% 和 `modules.audio.volumeLimit` 中较低的值 |
| `mute`、`mic-mute` | 切换默认输出或麦克风的静音状态 |
| `brightness-up`、`brightness-down` | 在 5–100% 范围内调节可写背光，每次五个百分点 |
| `play-pause`、`previous`、`next` | 请求当前播放器执行支持的操作 |

调节设备需要相应服务和权限。命令超时后，先看看操作是否已经生效，再决定要不要重试。快捷键写在哪里，见[合成器示例](compositors.zh-CN.md)。

## 查看读数或订阅变化

```sh
ses get audio --json
ses subscribe battery --json
```

`get` 输出一次读数。`subscribe` 持续运行，每次变化输出一行。按 Ctrl+C 停止订阅。已启用的服务即使没有放在顶栏也可以查询。详见[订阅主题、字段和 Python 示例](ipc.zh-CN.md)。这两条命令和 `key` 都可以省略 `--json`。壁纸命令可以用 `--json` 区分已保存和正在显示的图片。

## 配色、帮助和版本

`ses theme list` 列出预设名称。`ses theme show --preset tokyo-night` 输出一段 TOML，`ses theme export --preset material-3 --format css` 导出 CSS。详见[字体、颜色和导出](themes.zh-CN.md)或 `ses theme --help`。

`ses`、`ses help`、`ses -h` 和 `ses --help` 都会列出命令。`ses --version` 和 `ses -V` 显示客户端版本。参数分别传入，注意大小写。当前源码版可以用 `ses daemon --help` 查看启动参数，v0.1.0 标签版则列在总帮助中。[开发选项](../development/testing.zh-CN.md)另有说明。
