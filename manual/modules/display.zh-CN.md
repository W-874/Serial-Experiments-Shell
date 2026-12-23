# 多显示器、壁纸与屏幕提示

[English](display.md) · [模块](README.zh-CN.md) · [配置](../configuration/README.zh-CN.md) · [图集](../gallery.zh-CN.md)

一个 SES 守护进程服务于同一 Wayland 显示会话的所有输出。顶栏、壁纸和屏幕提示（OSD）分别配置，后两项默认关闭。**只读模式下仍可以绘制壁纸和屏幕提示。** 与其他 Shell 共存时，请关闭不需要的功能，并核对当前由哪个程序绘制背景和音量提示。

## 多显示器

多屏支持无需额外启用模块或取得显示器管理权限。SES 使用 `wl_output` 和合成器提供的输出信息。守护进程需要 `wl_compositor`、`wl_shm` 和 `zwlr_layer_shell_v1`。请在[合成器](../integration/compositors.zh-CN.md)中设置显示器位置、旋转、缩放与分辨率。[控制中心](panels.zh-CN.md#显示与键盘提示)中的 `display` 条目会说明这项分工。

在守护进程所在的显示会话中运行 `ses stats`，从 `outputs[].name` 复制区分大小写的完整名称。合成器尚未提供名称时，`wl-3` 这样的名字可能只是临时值。重新连接显示器后请再次检查。以下配置只移除指定输出上的顶栏。

```toml
[outputs."HDMI-A-1"]
enable = false
```

未单独列出的屏幕继承全局配置。每个 `[outputs."NAME"]` 都可以覆盖 `enable`、`height`、`left`、`center`、`right` 或 `iconOnly`。数组会整体替换原列表。下面的配置只在两块屏幕上显示顶栏，并在外接显示器上隐藏窗口标题。

```toml
[bar]
enable = false
right = ["audio", "battery", "control-center"]

[outputs."eDP-1"]
enable = true
iconOnly = ["audio"]

[outputs."DP-1"]
enable = true
height = 30
left = ["launcher", "workspaces"]
right = ["audio", "control-center"]
```

- 点击顶栏按钮可在对应屏幕打开面板。也可以绑定合成器快捷键，或用 `ses open hub --output DP-1` 指定屏幕，即使这块屏幕没有顶栏。目标名称不存在时会返回 `output-unavailable`。不指定 `--output` 时，面板命令优先选择已知的焦点输出，否则选择第一个输出。
- 同一时刻只有一个根面板。打开另一个面板会替换原面板。拔掉承载面板的输出时，面板会关闭。按 Esc 返回，或运行 `ses close` 关闭。控制中心按当前顶栏实际可见的内容收集条目，因此各屏可能不同。
- 布局使用逻辑像素。分数缩放渲染需要 `wp_viewporter` 和 `wp_fractional_scale_manager_v1`，缺少时使用整数缩放。将 `ses stats` 中图层的 `scale120` 除以 120 即可得到缩放倍数。例如 150 表示 1.25 倍。
- 每个输出有自己的图层和缓冲区。可对比启用某项功能前后的 `outputs[].shmBytes` 和 `surfaces`。各输出共享服务观测数据。若想降低高分辨率屏幕的内存开销，可以改用纯色背景或单独关闭该屏壁纸。

分享诊断结果前请检查输出名称。演示前请核对所有可见内容，包括通知和标题。禁用顶栏后仍可显示面板、弹窗和屏幕提示。可直接参考[多屏配置示例](../../examples/multi-output.toml)。

## 壁纸

启用 `modules.wallpaper` 可创建 `ses-wallpaper` 背景层。它不接收指针输入，也不获取键盘焦点。没有独立面板、按键命令或观察主题。默认的纯黑背景无需壁纸服务或图片文件。

```toml
[modules]
wallpaper = true
```

模块开启后，`wallpaper.enable` 默认为 `true`。`enable`、`mode`、`color`、`image` 四个字段都可按输出覆盖。下面的配置只为笔记本内屏绘制背景，其他屏幕留给其他程序。

```toml
[modules]
wallpaper = true

[wallpaper]
enable = false

[outputs."eDP-1".wallpaper]
enable = true
mode = "solid"
color = "#172033"
```

使用图片时，将可读的 PNG 或 JPEG 放在 TOML 文件旁，在启用的表中把 `mode` 改成 `"fit"`，再按实际文件名添加 `image = "background.png"`。相对路径从配置文件所在目录解析，也可使用绝对路径。不会展开 Shell 变量或 `~`，也不解析网络网址。图片未覆盖处填充指定的 `#RRGGBB` 底色。

| 模式 | 效果 |
|---|---|
| `solid` | 使用纯色，忽略继承的图片。 |
| `fill` | 保持比例缩放至铺满输出，围绕中心裁掉多余部分。 |
| `fit` | 完整显示图片，必要时露出底色。 |
| `center` | 按原始物理像素大小居中，超出的部分会被裁掉。 |
| `tile` | 从左上角开始按原始物理像素大小平铺。 |

请使用 1 字节到 32 MiB 的本地普通文件，单边不超过 8192 像素，每张图不超过 33,554,432 像素。所有已启用的表都需要检查，即使对应输出尚未连接。文件不存在、缺少必需路径或文件大小超限会导致配置被拒绝。`ses check-config` 还会尝试解码图片。若守护进程已经在使用 `display.toml`，可以先验证再请求重载。

```sh
ses check-config --config display.toml && ses reload
ses stats
```

重载成功表示配置已生效。图片会单独逐个解码，不同输出使用相同路径时共享解码结果。原地替换图片后请明确运行 `ses reload`。每轮解码的总预算为 67,108,864 像素，输出缓冲区另计。支持 `wp_viewporter` 时，纯色背景可通过拉伸很小的缓冲区绘制。

如果图片显示异常，请查看 `wallpaper.loading`、`wallpaper.error` 和 `outputs[].wallpaper`。运行时解码失败会保留上一张背景，首次加载失败则使用底色。若缩放后的输出超过 33,554,432 像素的缓冲区上限，SES 会尽量回退到拉伸的纯色背景，否则省略该背景层。解码出错时可尝试更小的源图，输出尺寸太大时可改用纯色背景。也请排查是否有多个程序同时绘制背景。共享屏幕时避免使用私人照片，提交错误报告前请检查其中的图片文件名。

## 屏幕提示

`modules.osd` 启用短暂显示、允许点击穿透的提示层。它不会获取键盘焦点，也不能作为面板打开。下面的配置可观察原生设备的变化，同时禁止 SES 修改设备数值。

```toml
[modules]
osd = true

[services]
readOnly = true
```

屏幕提示跟随默认输出音量及静音状态、麦克风音量及静音状态和背光百分比的变化。至少需要一个已启用且正常工作的数据源。[音频和麦克风](audio.zh-CN.md)需要当前用户可用的 PulseAudio 兼容服务端，[亮度](power.zh-CN.md#亮度)需要可读取的系统背光设备。观察变化无需写入权限。其他程序做出的修改同样有效。首次读数、未改变的值和仍在等待执行的命令都不会触发提示。每次观察到新变化都会重新计时，数据源消失时会清除它的提示。

下例缩短提示时长，在投影仪以外的所有屏幕显示提示，并单独调整笔记本内屏的位置。请替换两个输出名称。

```toml
[modules]
osd = true

[osd]
output = "all"
position = "bottom"
margin = 36
timeoutMs = 1100

[outputs."eDP-1".osd]
position = "top-right"
margin = 32

[outputs."HDMI-A-1".osd]
enable = false
```

| 字段 | 默认值与可选值 |
|---|---|
| `osd.output` | `"active"` 依次尝试合成器焦点、当前面板所在输出、最近一次与 SES 发生指针交互的输出，最后使用第一个输出。`"all"` 选择全部输出，填写完整输出名则只选择该屏。 |
| `osd.position` | 默认为 `"bottom"`，还可选 `"top-left"`、`"top"`、`"top-right"`、`"center"`、`"bottom-left"` 和 `"bottom-right"`。 |
| `osd.margin` | 默认 48 逻辑像素，范围 0–4096。最终位置会限制在屏幕内，并避开 SES 顶栏。 |
| `osd.timeoutMs` | 默认 1500 毫秒，范围 100–10000，所有输出共用。 |

分屏设置 `osd.enable = false` 可以排除某个屏幕。`position` 和 `margin` 只对符合条件的屏幕生效。设置 `enable = true` 不能扩大全局目标范围或开启被禁用的模块。拔掉指定名称的输出后，提示不会转移到其他屏幕。

只要有已连接的屏幕可能使用屏幕提示，SES 就会持续观察已启用的数据源，即使没有顶栏。提示层本身会在超时后消失。排查时运行 `ses get audio --json`、`ses get microphone --json` 或 `ses get brightness --json`，检查 `status`。在正常调整音量或亮度后立即查看 `ses stats` 中的 `osd` 与 `outputs[].osd`。核对目标、被排除的屏幕及数据源开关。模拟模式下的按键不会经过原生观测流程。

屏幕提示没有独立的 `get` 主题。若希望由 SES 请求实际修改，可在合成器中绑定 `ses key volume-up` 或 `ses key brightness-down` 等[硬件快捷键命令](../integration/cli.zh-CN.md)，需要可写的后端及对应设备权限。提示层可能向观众暴露音量和麦克风状态。共享屏幕时，可指定私人输出或禁用屏幕提示。
