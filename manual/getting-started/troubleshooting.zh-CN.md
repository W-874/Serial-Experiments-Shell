# 故障排查

[English](troubleshooting.md) · [手册](../README.zh-CN.md) · [入门](README.zh-CN.md) · [配置配方](../configuration/cookbook.zh-CN.md) · [CLI](../integration/cli.zh-CN.md)

[启动与 IPC](#启动与-ipc) · [顶栏与配置](#顶栏与配置) · [文字与应用](#文字与应用) · [设备](#设备) · [桌面服务](#桌面服务) · [显示与唤醒](#显示与唤醒) · [部署](#部署) · [资源占用](#资源占用)

## 先做基本检查

请使用启动守护进程的账号、同一 Wayland 显示和相同版本的 SES。必要时把 `ses` 换成完整路径。诊断命令在本机执行。`wayland-info`、`busctl`、`fc-match`、`pactl` 和 `pidstat` 等是可选工具。缺少某个工具并不能说明相应功能不可用。

```sh
command -v ses
ses --version
printenv WAYLAND_DISPLAY XDG_RUNTIME_DIR
ses stats
```

- 先看 `outputs`、`panel` 和 `services.mode`。`mock` 使用模拟数据，`readOnly` 以只读方式访问原生服务，`native` 允许在系统策略范围内进行实际修改。
- 服务按需运行，空闲时 `ses stats` 里可能没有读数。可以用 `ses get audio --json` 等命令请求一次。成功时状态为 `ready`，个别字段仍可能是 `null`。失败时查看标准错误中是否出现 `disabled`、`read-only`、`unsupported`、`unavailable`、`error` 或 `timeout`。操作超时后先核对结果，避免重复执行。
- 打开面板会暂时取得键盘焦点，按 Esc 返回终端。检查某个模块时，请使用已启用该模块的实例。
- **[分享报告](../security.zh-CN.md)前**，隐去用户名、路径、地址、网络和设备名称、令牌、窗口标题、通知内容及剪贴板数据。附上用虚构数据编写的最小配置、版本、准确的失败步骤和相关计数。完整日志、环境变量清单和实际桌面截图请保留在本地。

## 启动与 IPC

### 构建时找不到库

- **检查** 运行 `rustc --version` 和 `pkg-config --modversion xkbcommon dbus-1 libpulse`。
- **原因** 工具链过旧，或缺少开发文件。即使关闭相应模块，仍需链接音频和 D-Bus 库。
- **解决** 使用 Rust 1.92 或更高版本、C 链接器和目标架构的[构建依赖](README.zh-CN.md)，也可以进入 `nix develop`。
- **验证** 在源码目录运行 `cargo build --release --locked` 和 `target/release/ses --version`。

### SES 启动后立即退出

- **检查** 查看前台终端或用户单元日志里的第一个错误。运行 `ses --help` 和 `ses check-config`。显式指定了文件时，请检查同一路径，例如 `ses check-config --config examples/standalone.toml`。
- **原因** 单独执行 `ses` 会显示帮助并退出。运行库缺失、配置无效、字体不可用、显示实例锁被占用或 Wayland 协议缺失都可能导致 `daemon` 启动失败。
- **解决** 先处理第一个错误。在尚未运行 SES 的兼容测试显示中，从源码目录试用 `ses daemon --read-only --config examples/standalone.toml`。这个示例有意关闭了顶栏。
- **验证** 进程应留在前台，另一终端的 `ses stats` 应列出输出。仅用 `ses quit` 结束自己启动的试用实例。

### 缺少 Wayland 环境变量或连接失败

```sh
printenv WAYLAND_DISPLAY XDG_RUNTIME_DIR
wayland-info | grep -E 'wl_compositor|wl_shm|zwlr_layer_shell_v1|wl_output'
```

- **检查** 在图形会话里执行以上两条命令，比较启动程序或用户服务继承的环境。
- **原因** 远程终端、控制台登录或保留旧变量的用户服务管理器可能指向另一个显示。纯 X11 会话没有 Wayland 合成器。模拟模式的守护进程也需要 layer-shell。
- **解决** 在目标[兼容会话](../integration/compositors.zh-CN.md)的终端内启动。由会话启动机制提供实际的显示名称和运行时目录的绝对路径。避免猜测套接字名称或修改权限。离线预览见[配方 17](../configuration/cookbook.zh-CN.md#17-在不影响当前桌面的情况下试用-ses)。
- **验证** `wayland-info` 能连接并列出必要接口，守护进程能报告预期的输出。修改 `compositor.adapter` 无法补齐缺少的 layer-shell 协议。

### 提示守护进程已在运行

- **检查** 运行 `ses stats`。使用 systemd 时，还要检查 `systemctl --user status ses.service` 和合成器的启动命令。
- **原因** 一个实例已持有该显示的锁。用户服务和合成器可能都在尝试启动 SES。
- **解决** 使用已有实例，或另选独立测试显示。每个显示保留一种启动方式，保留套接字目录。
- **验证** 目标实例能响应 `ses stats`，下次正常启动会话时没有重复启动报错。

### CLI 无法连接 IPC

- **检查** 比较两个终端中的 `printenv WAYLAND_DISPLAY XDG_RUNTIME_DIR`、`command -v ses` 和 `ses --version`。如果守护进程已退出，查看首个错误。
- **原因** 显示名称或运行时目录不同，会选中不同套接字。运行时目录不安全、版本不匹配或守护进程已停止也会导致连接失败。
- **解决** 在同一登录会话中使用匹配版本的客户端。`$XDG_RUNTIME_DIR` 下的 [IPC 目录](../integration/cli.zh-CN.md)必须归当前用户所有且仅限本人访问（0700）。让 SES 自行创建目录，切勿删除使用中的套接字。合成器已重启时，在新会话中启动 SES。
- **验证** `ses stats` 返回 JSON。对于事件套接字，`ses get audio` 应返回读数或 `disabled` 等与服务有关的错误。

## 顶栏与配置

### 顶栏不显示或内容为空

- **检查** 查看 `ses stats` 中的 `outputs[].bar` 和 `outputs[].name`。启用音频时可试 `ses open audio`。
- **原因** 独立面板配置有意关闭顶栏。具名输出可能覆盖 `bar.enable`。区域为空、模块关闭或硬件不可用也可能导致顶栏没有内容。
- **解决** 为目标输出启用顶栏。在 `[bar]` 中加入 `center = ["clock"]`，启用 `modules.clock`，检查该输出的 `center` 覆盖项。可对照 [clock.toml](../../examples/configs/clock.toml)。
- **验证** 重载后，目标输出的顶栏尺寸应大于零，且能看到时间。

### 面板打不开

- **检查** 对照 `ses --help` 核实面板名称，再省去 `--output` 试用 `ses open hub`。查看准确的报错。
- **原因** `invalid-panel` 表示名称未知，`disabled` 表示模块未启用，`no-output` 和 `output-unavailable` 与输出选择有关。`unavailable` 可能是信息中心没有可用内容、没有电池、托盘为空或运行模式受限。
- **解决** 使用已启用的面板。[信息中心](../modules/panels.zh-CN.md)需要时钟，以及日历、媒体或可用的通知服务中的至少一项。托盘和剪贴板需要原生可写模式。需要反复请求打开时使用 `open`。重复执行 `toggle` 可能会把面板关掉。
- **验证** 查看命令响应和实际显示的面板。别名 `hub` 返回 `"panel":"clock"`。面板打开成功后仍可能提示设备不可用。

### 修改配置没有生效

- **检查** 把 `ses check-config` 打印的文件与守护进程的启动参数对照。使用 systemd 时查看 `systemctl --user cat ses.service`。检查分屏覆盖项和 `services.mode`。
- **原因** 显式传入的 `--config` 优先，否则使用第一个匹配的用户或系统 XDG 文件。没有匹配项时，即使打印路径上的文件不存在，内置默认配置仍可通过检查。重载沿用原路径。启动参数 `--read-only` 一直有效。
- **解决** 修改实际选中的文件，或修改生成它的 Nix 设置。更改路径、环境变量或启动参数时，通过原启动方式只重启 SES。详见[配置优先级](../configuration/README.zh-CN.md)。
- **验证** 在试用实例中改动一项能直接看到的设置，例如把顶栏高度从 26 改成 30，再检查没有单独覆盖的输出上的 `outputs[].bar.height`。

### 热重载失败或仍显示旧图

- **检查** 将 `ses check-config --config examples/daily.toml` 中的示例路径换成实际使用的文件。执行 `ses reload` 前后对比 `ses stats` 里的 `reloads`、`rejected` 和 `reloading`。
- **原因** 文件缺失、TOML 表重复、未知键、布局无效、对比度不足或素材不可读都可能导致重载被拒绝。原配置会保持生效。只修改图片时，受监视的 TOML 可能没有变化。
- **解决** 修正报错行，或恢复上次有效的文件。即使启动时用了默认值，重载也需要实际存在的文件。另行检查字体路径是否可读。原地替换壁纸后主动请求重载。
- **验证** `reloads` 应增加，且没有新增拒绝记录。还需确认实际画面，壁纸可能稍后才解码完成。仅更改主题时，面板可以保持打开，其他更改可能关闭面板。

## 文字与应用

### 缺少字体或渲染器启动失败

- **检查** 执行 `fc-match 'JetBrains Mono'`，核对实际字体族。检查 `theme.font` 和配置中使用的字体绝对路径。
- **原因** Fontconfig 可能用其他字体族替代。缺少正文字体或显式文件路径无效会阻止渲染器创建。`check-config` 不会加载字体。
- **解决** 选择已安装的字体族或可读字体文件的绝对路径。托管服务也要能找到相同的字体和 Fontconfig 工具。同一路径原地替换字体后重启 SES。
- **验证** 在新目录里运行 `ses render hub --out hub.png` 查看默认设置，再用 `--config` 指定选定的文件，换个输出名称再渲染一次。对比两张图中的实际文字。

### 中文显示为方框或乱码

- **检查** 把 `fc-match 'Noto Sans CJK SC'` 和 `fc-match 'Source Han Sans SC'` 的结果与 `theme.cjkFont` 对照。判断内置中文标签和来自某个应用的文字是否都受影响。
- **原因** 拉丁字体可能缺少中文字形，Fontconfig 返回的替代字体也可能与指定字体族不符。只有个别来源出现乱码时，原始文本可能已存在编码问题。
- **解决** 安装中日韩文字字体，设置准确的字体族名或绝对路径，配置和桌面项均使用 UTF-8。参考 [zh-CN.toml](../../examples/configs/zh-CN.toml)。按名称查找中文字体失败后，SES 还会尝试 Source Han Sans SC。
- **验证** 在信息中心预览里查看日历和设备标签。内置标签正常时，检查相关应用的原始文本。不同字体对 Emoji 的覆盖程度不同。

### 输入法不可用

```sh
wayland-info | grep zwp_text_input_manager_v3
fcitx5-remote
ses open launcher
```

- **检查** 第二条命令适用于 Fcitx5。核对键盘焦点和所选输入方案。
- **原因** 缺少 text-input-v3、没有启用 Wayland 前端或使用模拟启动器都会影响实际输入。SES 只在搜索框启用输入法。凭据页不启用此协议，剪贴板搜索也不提供上下文。
- **解决** 使用启用了 `modules.launcher = true` 的原生 SES，只读模式也可以。在同一会话启动输入法，使用 Rime 时选择相应方案。缺少该协议时仍可使用普通键盘输入。
- **验证** 输入一段无敏感信息的中文。选择候选词后，检查上屏内容是否更新了查询。仅有预编辑文字时，搜索结果保持不变。

### 图标缺失或变成短标签

- **检查** 对照 `fc-match 'JetBrainsMono Nerd Font'` 与 `theme.iconFont`。查看启动时是否传入 `--no-icons`。在新目录运行 `ses render hub --no-icons --out labels.png` 作为对照。
- **原因** 选定的图标字体族或字形可能缺失。应用和托盘图标还取决于桌面项、本地图标主题或应用提供的位图。不支持的 SVG 资源和远程图片会被跳过。
- **解决** 选择已安装的准确 Nerd Font 字体族名或可读字体文件。必要时去掉 `--no-icons` 后重启。仅一个应用受影响时，检查其本地图标和主题。
- **验证** 与正常渲染的信息中心对比。单独检查受影响的启动器或托盘项目。

### 应用未列出或启动失败

- **检查** 执行 `ses open launcher`，面板打开时查看 `ses stats` 的 `launcher`。检查 `printenv XDG_DATA_HOME XDG_DATA_DIRS XDG_CURRENT_DESKTOP`，核对桌面项的可见性、所有权、可执行文件和工作目录。
- **原因** 只读模式允许搜索，但禁止启动。终端应用可能找不到可用终端。D-Bus 激活失败时不会用 Exec 自动重试。托管实例直接启动应用时，如果临时服务启动工具不可用，也会失败。
- **解决** 用 `command -v foot` 检查，或将 `launcher.terminal` 设为已安装的终端。[通过 systemd 托管](../modules/launcher.zh-CN.md)时，检查 `systemd-run --version`、`systemd-run --help` 和单元中可信的 `SES_SYSTEMD_RUN` 绝对路径。使用 systemd 254 或更高版本，需要支持 `--expand-environment=no`、临时用户服务及 `ExitType=cgroup`。见[应用生命周期](../integration/nix.zh-CN.md)。
- **验证** 搜索一个可信桌面项。在可写测试会话里启动一个无害应用一次，重试前先确认结果。其他管理器停止整个 cgroup 时，即使子程序处于单独的进程组中，也可能随之退出。

## 设备

### 音量不对或滑块不可用

- **检查** 对照 `ses get audio`、`pactl info` 和 `pactl list short sinks`，查看 `outputs`、`volume`、`muted` 和 `mode`。
- **原因** 可能缺少 Pulse 服务或默认输出，也可能与静音状态、单个应用音量或 `services.volumeLimit` 有关。只读模式禁止修改。
- **解决** 使用当前会话的 PulseAudio 或 PipeWire 的 Pulse 兼容服务。通过 `ses open audio` 查看所选输出和音频流。必要时通过常用的音频设置更正默认输出。保留适宜的音量上限。
- **验证** 将 `ses get audio` 与 `pactl get-sink-volume @DEFAULT_SINK@` 及 `pactl get-sink-mute @DEFAULT_SINK@` 对照。SES 显示音量最大的声道值。[单个音频流](../modules/audio.zh-CN.md)可以有不同的音量。

### 找不到麦克风或静音状态不符

- **检查** 运行 `ses get microphone`、`pactl list short sources` 和 `pactl get-source-mute @DEFAULT_SOURCE@`，查看 `inputs`、`micOn` 和 `micVolume`。
- **原因** `modules.microphone` 有独立开关。回放监听源不会列为麦克风。默认输入缺失时，读数可能为空。硬件开关或应用自身的静音状态可能与服务端不同。
- **解决** 通过 `ses open microphone` 查看输入设备，再与系统音频设置对照。无需解除静音或录音。
- **验证** 有实际默认输入时，若服务端报告已静音，`micOn` 应为假。单凭该字段无法判断应用是否正在录音。

### 媒体控制或封面缺失

- **检查** 运行 `ses get media` 和 `busctl --user --acquired list | grep -F org.mpris.MediaPlayer2`。
- **原因** 播放器可能不支持 MPRIS、未提供曲目信息或某项控制。SES 会跳过远程封面 URL。
- **解决** 启用 `modules.media`，使用在同一会话总线上提供 MPRIS 的播放器。需要备用封面时，在 `theme.mediaCover` 设置有效的本地 PNG。
- **验证** 运行 `ses open media`。将播放器及可用控制与查询结果中的 `count`、`hasTrack` 和 `canSeek` 对照。

### NetworkManager 或 Wi-Fi 不可用

- **检查** 运行 `ses get network` 和 `busctl --system --acquired list | grep -F org.freedesktop.NetworkManager`，查看 `available`、`powered`、`wired` 和 `connected`。
- **原因** 可能缺少 NetworkManager、无线网卡不可用或无线功能已关闭。即使没有 Wi-Fi 连接，有线网络也可以正常工作。认证代理或系统策略可能阻止修改。
- **解决** 保持当前连接。核对 `modules.network`、系统网络管理器、网卡和可信的认证代理。企业认证、隐藏网络及 VPN 编辑请使用系统工具。新建的临时连接断开后不会保留。
- **验证** 把 `ses get network` 与当前网络设置对照，无需断开或发起新连接。

### 蓝牙不可用或耳机只显示链路连接

- **检查** 执行 `ses get bluetooth` 和 `busctl --system --acquired list | grep -F org.bluez`，查看 `powered`、`count`、`paired` 和 `connected`。
- **原因** 可能缺少 BlueZ、适配器未通电、权限不足或缺少配对代理。SES 只使用一个适配器。无线链路建立时，服务发现和音频配置可能还没有就绪。
- **解决** 核对 `modules.bluetooth`、系统设置中所选的适配器和[代理策略](../modules/radios.zh-CN.md)。等待发现过程完成，保留现有配对。
- **验证** 在 `ses open bluetooth` 中检查已连接的设备。耳机还需查看 `ses open audio` 中的输出列表。

### 缺少电池信息或电源模式

- **检查** 运行 `ses get battery`、`ses get power-profiles` 和 `busctl --system --acquired list | grep -E 'UPower|PowerProfiles'`。
- **原因** SES 通过 UPower 读取系统电池。没有电池时，可能返回 `unsupported` 并隐藏入口。有有效的电量百分比时，仍可能缺少健康度或预计时间。电源模式需要独立服务。
- **解决** 检查 `modules.battery` 和 UPower。有需要且存在[兼容服务](../modules/power.zh-CN.md)时，再启用 `modules.power-profiles`。没有电池的台式机可以省去电池入口。
- **验证** 将电量和外接电源状态与系统电池指示器进行对照。查看电源模式的 `active` 和 `count`，无需切换模式。

### 能看到亮度却无法修改

- **检查** 执行 `ls /sys/class/backlight`、`ses get brightness` 和 `loginctl show-session auto -p Active`，查看 `writable`、`current` 和 `maximum`。
- **原因** SES 读取 Linux 背光设备并请求 logind 写入。只读模式、硬件缺失或会话策略都可能阻止修改。外接 DDC/CI 显示器需要其他工具。
- **解决** 检查 `modules.brightness`、logind 和会话归属。保持设备权限不变。外接显示器继续使用原来的调节工具。
- **验证** 将报告的百分比与内屏平常的亮度指示器对照。在可写会话中，`writable` 表示存在可用的写入途径，每次请求仍需系统授权。SES 的亮度调节下限为 5%。

## 桌面服务

### 托盘图标消失或重复

- **检查** 执行 `ses get tray` 和 `busctl --user --acquired list | grep StatusNotifierWatcher`，对照 `count` 与 `ses stats` 中的 `outputs[].trayVisible`。
- **原因** 托盘需要原生可写模式。顶栏较窄或超过 `tray.maxItems` 时会折叠图标。被动项目会隐藏。两个可见托盘可能重复显示图标。旧式 XEmbed 项目需要桥接工具。
- **解决** 启用 `modules.tray`，并在目标输出的 `bar.right` 中加入 `"tray"`。该位置只保留一个可见托盘。SES 可以使用[已有的 watcher](../modules/tray.zh-CN.md)。
- **验证** 有活动的 StatusNotifierItem 时，检查顶栏并展开折叠箭头。即使 watcher 正常运行，也可能暂时没有项目。

### 通知缺失、重复或被其他 Shell 接管

- **检查** 运行 `ses get notifications` 和 `busctl --user --acquired list | grep -F org.freedesktop.Notifications`，查看实际所有者、`quiet` 和 `notifications.popups`。
- **原因** 名称由其他服务占用时，SES 会等待，名称释放后可能取得它。勿扰模式隐藏弹窗。仅文字相同不会替换活动通知，替换需要相同的发送连接和替换 ID。
- **解决** 选一个服务。若由其他 Shell 负责，保持 `modules.notifications = false`。要交给 SES 时，在原生可写模式下按[通知配方](../configuration/cookbook.zh-CN.md#14-让-ses-管理通知)操作。外部历史仍由原服务保存。
- **验证** 再次确认名称所有者。若使用 SES，把下一条正常提醒与 `ses open notifications` 以及历史条数对照。

### 剪贴板历史为空或停止更新

```sh
ses stats
wayland-info | grep -E 'ext_data_control_manager_v1|zwlr_data_control_manager_v1'
```

- **检查** 查看 `clipboard.status`、`listening`、`privacy` 和 `count`，避免输出剪贴板内容。
- **原因** 采集需要启用 `modules.clipboard`、使用原生可写模式、具名 Wayland 显示和数据控制协议。隐私模式会暂停采集。初始选择会跳过。带敏感标记的内容、短数字、过大或不支持的项目可能会被过滤。断连或重启会清空历史。
- **解决** 若无意采集之后复制的内容，请保留[隐私模式](../modules/clipboard.zh-CN.md)。仅在临时测试会话中主动启用采集，用剪贴板面板的 F2 恢复暂停的监听。SES 跟踪第一个 seat 的常规剪贴板。
- **验证** 在该测试会话中新复制一句无害短语并检查条数。避免覆盖工作会话的剪贴板。进入隐私模式会清空历史并停止监听。

### 请求锁屏后没有效果

- **检查** 启用电源模块后，运行 `ses get session` 和 `loginctl show-session auto -p Active -p LockedHint`，检查外部锁屏器和 `modules.lock`。
- **原因** SES 通过 logind 请求锁屏，实际保护屏幕需要可信锁屏器。会话未激活、只读模式或缺少监听程序都会影响操作。
- **解决** 保留已知可用的锁屏器及快捷键。检查会话归属和锁屏器与 logind 的集成。排查时避免直接发起锁屏或休眠请求。
- **验证** 确认锁屏器在目标会话运行。状态提示或请求成功都不能证明屏幕已受到保护。正式依赖这套配置前，在可恢复的测试环境中单独验证[锁屏](../modules/session.zh-CN.md)、解锁和唤醒。

## 显示与唤醒

### 壁纸未显示、未更新或只有纯色

- **检查** 校验当前配置并查看 `ses stats` 的 `wallpaper.loading`、`wallpaper.error` 和 `outputs[].wallpaper`。检查 `modules.wallpaper`、`wallpaper.enable` 和分屏覆盖项。
- **原因** `solid` 会忽略图片，其他模式需要可读的本地 PNG 或 JPEG。文件缺失会导致配置被拒绝。稍后解码失败时，可能继续显示上一张图片或底色。多个背景图层可能互相遮挡。
- **解决** 使用 `fit` 等受支持的模式，路径相对于 TOML 文件，或填写绝对路径。核对[图片尺寸限制](../configuration/README.zh-CN.md)。每个输出只安排一个壁纸程序。原地替换图片后运行 `ses reload`。
- **验证** 等待 `loading` 变为假。确认 `error` 为假，目标屏幕显示正确的图片。

### 面板出现在错误的显示器上或画面模糊

```sh
ses stats
wayland-info | grep -E 'wl_output|xdg_output|fractional_scale|viewporter|ext_workspace|foreign_toplevel'
```

- **检查** 核对 `outputs[].name`、`panelOutput`、`compositor` 和每个图层的 `scale120`。150 表示 1.25 倍缩放。使用 niri 时，检查 `printenv NIRI_SOCKET` 是否属于当前会话。
- **原因** 输出名称区分大小写。无法确认焦点时，面板可能出现在首个已知输出上。分数缩放依赖合成器支持。工作区和窗口标题协议可能分别缺失。
- **解决** 在[分屏覆盖配置](../../examples/configs/displays.toml)里使用准确的输出名称，必要时显式指定面板目标。排列和缩放在合成器中调整。
- **验证** 把 `ses open audio --output DP-1` 中的名称换成实际名称。观察面板所在的屏幕，在面板打开时核对 `panelOutput` 和面板缩放。

### 休眠唤醒后读数或显示状态未更新

- **检查** 出现问题后，查看 `ses stats`、启用时可用的 `ses get session` 和受影响的主题，例如 `ses get audio`。检查 `loginctl show-session auto -p Active -p LockedHint`，并将输出列表与合成器对照。
- **原因** 休眠前后，设备、总线名称所有者或显示连接可能改变。原生服务监听 logind 的唤醒事件，必要时使用 Linux 时钟作为后备。Wayland 连接中断可能导致守护进程退出。
- **解决** 等待服务重新连接，再打开受影响的面板。若守护进程已退出，通过当前会话原有的启动方式只启动 SES。保留原锁屏器。避免强制再次休眠或重复之前的操作。
- **验证** 用系统工具核对新读数，再检查输出名称、焦点和服务状态。记录持续存在的差异和受影响的服务。实际休眠和唤醒仍需结合具体硬件验证。

## 部署

### 主题导出失败或颜色不符合预期

```sh
ses theme list
ses theme check --config examples/daily.toml
ses theme export --preset ses --format css
```

- **检查** 把示例路径换成实际配置文件。用同一路径查看 `ses theme show --config examples/daily.toml` 的结果。
- **原因** 未指定来源时，导出使用内置预设。`theme` 下的直接颜色设置会覆盖调色板。对比度不达标、颜色格式错误或未知模板键会导致校验失败。
- **解决** 使用 `#RRGGBB` 和[受支持的模板键](../integration/themes.zh-CN.md)。在 `--preset` 与 `--config` 中选一个，在 `--format` 与 `--template` 中选一个。
- **验证** 查看标准输出，先用接收配置的应用检查临时导出文件，再替换原有文件。

### systemd 用户服务启动失败或被跳过

```sh
systemctl --user status ses.service
systemctl --user cat ses.service
systemctl --user is-active graphical-session.target
systemctl --user show-environment | grep -E '^(WAYLAND_DISPLAY|NIRI_SOCKET)='
journalctl --user -u ses.service -b -n 30
```

- **检查** 使用其他目标时替换示例中的目标名。将单元使用的可执行文件、配置和显示与可正常工作的终端对照。
- **原因** 目标可能未激活，或管理器在启动时没有 `WAYLAND_DISPLAY`。随附的 NixOS 单元发现用户配置时会让位。重复的启动方式也可能发生冲突。
- **解决** 保留一种启动机制。确保会话在目标启动前提供必要变量。有用户配置时，使用 Home Manager 单元或手动启动。没有会话目标的合成器可使用自身的启动命令。
- **验证** 托管实例用 `systemctl --user is-active ses.service` 检查，再在预期显示中运行 `ses stats`。

### Nix 求值或构建失败

```sh
nix flake show --no-write-lock-file --show-trace .
nix build --no-link --no-write-lock-file .#default
nix flake check --no-write-lock-file --show-trace
```

- **检查** 在 SES 源码目录分别执行以上命令，区分求值、软件包构建和检查阶段。查看第一个错误和失败派生项的日志。这些命令可能获取锁定的输入和构建软件包，不会激活配置。
- **原因** 未启用 flake 支持、输入不可访问、架构不支持、模块导入位置错误、TOML 配置无效或素材未包含在 flake 源中，都可能导致不同阶段失败。
- **解决** 检查[模块导入和平台支持](../integration/nix.zh-CN.md)。修正源配置或锁定的输入版本，确保源码包含需要的公开素材。不要把私有文件放进 Nix store。
- **验证** 重新运行失败的阶段。部署前还应单独构建自己的 Home Manager 激活包或 NixOS 顶层系统。SES 软件包构建成功只说明该软件包通过了构建。

## 资源占用

### 内存较高或打开面板后持续增长

```sh
ps -u "$(id -u)" -o pid,etime,rss,comm | awk 'NR == 1 || $NF == "ses"'
```

- **检查** 选择当前显示上长期运行的守护进程。托管实例可查看 `systemctl --user show ses.service -p MainPID`。在下面的 `read` 行输入数字 PID。权限允许时，读取 Linux 提供的进程内存汇总。

```sh
read -r pid
grep -E '^(Rss|Pss|Private_Clean|Private_Dirty):' "/proc/$pid/smaps_rollup"
ses stats
```

- **原因** RSS 将共享映射全额计入，PSS 按比例分摊。字体、图像缓冲、输出缩放、历史、封面和预热后的缓存都会占用内存。`cacheBytes` 只涵盖进程开销的一部分。
- **解决** 预热并关闭面板后，比较同等条件下的空闲样本。查看各输出的 `shmBytes`、`surfaces`、`slots`，以及 `cacheBytes` 和活动读取客户端数。在单独的试用实例中比较[低内存配置](../../examples/configs/low-memory.toml)。关闭剪贴板或通知历史可能丢失已有记录，请在独立会话中测试这些修改。
- **验证** 多次重复同一组面板操作，在相同的空闲节点采样。若 PSS、图层数量或文件描述符数量持续增长，请报告变化趋势，附上缩放、输出数量和启用的功能。参见[测量方法和局限](../performance/README.zh-CN.md)。

### 空闲时 CPU 占用仍然很高

- **检查** 使用上一节选定的守护进程 PID。有 `pidstat` 时，运行 `pidstat -p "$pid" 1 10`，每秒采样一次，共十次。对比一段空闲时间前后的两次 `ses stats`。查询本身也可能唤醒 SES。
- **原因** 指针移动、媒体播放、服务反复重连、频繁改写配置或高频轮询 IPC 都可能让进程持续工作。进程整个存活期的平均 CPU 占用可能掩盖短时峰值。
- **解决** 关闭测试面板，将指针移出 SES 区域，结束测试用的读取客户端。查看 `frames`、`wakeups`、`pointerMotions`、`reloads`、`rejected`、`services.reconnects` 和 `timers` 的变化。对支持订阅的主题，可用 `ses subscribe audio --json` 这样的命令代替高频轮询。试用时一次只排查一个功能。
- **验证** 重复同样时长的采样，记录占用上升发生在交互、服务重试还是空闲期间。报告前，在相同硬件上与纯时钟试用实例对比。
