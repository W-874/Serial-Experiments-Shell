# 多显示器、壁纸与屏幕提示

[English](display.md) · [手册首页](../README.zh-CN.md) · [顶栏布局](bar.zh-CN.md) · [配置示例](../configuration/cookbook.zh-CN.md) · [合成器](../integration/compositors.zh-CN.md)

同一 Wayland 会话里，一个 SES 实例就能管理所有屏幕上的顶栏、壁纸和屏幕提示（OSD）。三项可以分别设置。壁纸和屏幕提示默认关闭，启用后在只读模式下也能显示。

![双屏使用 Tokyo Night 配色，右屏只显示时间](../../assets/screenshots/live-outputs.png)

## 多显示器

运行 `ses stats`，在 `outputs[].name` 中找到显示器名称。下面的例子要换成自己的名称，大小写也要一致。合成器还没提供完整信息时，`wl-3` 这样的名字可能只是临时名称。屏幕位置、旋转、分辨率和缩放在合成器中设置。

只想在投影仪上隐藏顶栏，可以这样写。面板、通知和音量提示仍然可能出现在投影仪上。

```toml
[outputs."HDMI-A-1"]
enable = false
```

要让顶栏**只在指定屏幕上显示**，先全局关闭，再分别打开。这个例子在笔记本上保留默认左侧布局，在外接显示器上去掉窗口标题。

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

每台显示器都继承未写出的全局设置，可以单独改 `enable`、`height`、`left`、`center`、`right` 和 `iconOnly`。列表会替换整个区域。各屏幕的[控制中心](panels.zh-CN.md)因此可能收纳不同的按钮。另见 [multi-output.toml](../../examples/multi-output.toml)。

点击哪块屏幕上的顶栏按钮，面板就在哪块屏幕上打开。命令默认选择有焦点的屏幕，无法判断时选第一块。`ses open hub --output DP-1` 可以指定屏幕，即使它的顶栏已关闭。名称不存在时返回 `output-unavailable`。打开第二个面板会关闭第一个，拔掉显示器也会关闭上面的面板。

布局采用逻辑像素。分数缩放需要 `wp_viewporter` 和 `wp_fractional_scale_manager_v1`，否则使用整数缩放。把 `ses stats` 中的 `scale120` 除以 120 就是缩放倍数，例如 150 表示 1.25 倍。各屏幕共用设备读数，但各自需要独立的图层表面和缓冲区，可查看 `surfaces` 和 `shmBytes`。

## 壁纸

如果你已经有喜欢的壁纸程序，可以继续用它。SES 默认不接管壁纸。目前 SES 自带的壁纸功能通过配置文件选图，没有选图面板。

手写 TOML 时，可以直接使用图片原来的位置。把下面的 `image` 换成自己的 PNG 或 JPEG 的绝对路径。用 NixOS 或 Home Manager 生成配置时，见 [Nix 中的图片文件](../integration/nix.zh-CN.md#图片文件)。

```toml
[modules]
wallpaper = true

[wallpaper]
mode = "fill"
image = "/mnt/pictures/mountains.png"
```

保存后，各屏幕都会居中裁切这张图，铺满屏幕。也可以用相对路径，这时才从配置文件所在目录开始查找。路径不展开 `~` 或 Shell 变量，也不支持网址。图片没有覆盖的地方用 `color` 指定的 `#RRGGBB` 底色填充。

### 只关闭一块屏幕的壁纸

例如，想让投影仪继续用原来的壁纸程序，把下面两行加到文件末尾。把 `HDMI-A-1` 换成投影仪的名称。其他屏幕不受影响。

```toml
[outputs."HDMI-A-1".wallpaper]
enable = false
```

反过来，如果只想让笔记本显示 SES 壁纸，可以把所有屏幕的默认值设为关闭，再给内屏单独开启。

```toml
[modules]
wallpaper = true

[wallpaper]
enable = false

[outputs."eDP-1".wallpaper]
enable = true
color = "#172033"
```

`[wallpaper]` 下的 `enable` 默认为 `true`，只有想改变各屏幕继承的默认值时才需要写。单屏设置可以覆盖 `enable`、`mode`、`color` 和 `image`。要让所有屏幕都停用 SES 壁纸，包括单独开启的屏幕，在 `[modules]` 下改为 `wallpaper = false`。

### 图片如何铺放

`mode` 只管图片的显示方式，不能填 `false`。默认的 `solid` 会忽略图片，所以只写 `image` 时看到的仍是纯色。壁纸层 `ses-wallpaper` 不接收鼠标和键盘输入，没有独立面板或 IPC 订阅主题。

| 模式 | 效果 |
| --- | --- |
| `solid` | 只显示纯色，即使继承了图片也会忽略 |
| `fill` | 等比放大或缩小，居中裁切，铺满屏幕 |
| `fit` | 完整显示图片，必要时留边 |
| `center` | 按原始物理像素居中，超出屏幕的部分裁掉 |
| `tile` | 按原始物理像素从左上角开始平铺 |

### 图片限制和替换方法

使用本地普通文件，大小在 1 字节到 32 MiB 之间，每边不超过 8192 像素，总计不超过 33,554,432 像素。所有已启用的图片路径都会检查，包括暂时没接上的屏幕。缺少路径、找不到文件或文件大小不合要求时，热重载会失败。`ses check-config` 还会尝试解码图片。只替换了图片时，运行 `ses reload` 即可。

配置生效后，SES 在后台逐张解码。路径相同的屏幕共用解码结果。每份配置的总解码上限为 67,108,864 像素，显示缓冲区另计。解码失败时保留上一张图，首次加载失败则显示底色。可以查看 `ses stats` 的 `wallpaper.loading`、`wallpaper.error` 和 `outputs[].wallpaper`。

如果屏幕缩放后的缓冲区超过 33,554,432 像素，SES 会尽量用 `wp_viewporter` 拉伸纯色背景，无法拉伸时跳过这一层。大屏幕用纯色背景可以节省缓冲区内存。如果看到的是其他壁纸，可以看看是否还有另一个壁纸程序在运行。

## 屏幕提示

开启 `modules.osd` 后，音量、麦克风音量、静音状态或背光亮度变化时会出现短暂的提示。在其他应用里调节也会触发。鼠标点击可以穿过提示，键盘焦点不受影响。

![音量提示出现在屏幕上方](../../assets/screenshots/osd.png)

下面的设置让投影仪以外的屏幕都显示提示。笔记本上的提示放在右上角，其他屏幕放在底部。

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

- `output` 默认为 `"active"`，依次尝试合成器报告的焦点屏幕、当前面板所在屏幕、上次用鼠标操作 SES 的屏幕，最后选第一块屏幕。`"all"` 选择全部屏幕。写具体名称就只在那块屏幕上显示，拔掉后不会转移到别处。
- `position` 默认为 `"bottom"`，还可以选 `"top-left"`、`"top"`、`"top-right"`、`"center"`、`"bottom-left"` 和 `"bottom-right"`。
- `margin` 默认为 48 个逻辑像素，可设为 0–4096。SES 会让提示留在屏幕内，并避开自己的顶栏。
- `timeoutMs` 默认 1500 毫秒，可设为 100–10000，对全部屏幕生效。每次读数变化都会重新计时。

单独的屏幕可以覆盖位置和边距，也可以关闭提示。把某个屏幕的 `enable` 设为 `true`，并不能扩大全局选定的范围，也不会启用已关闭的模块。

只要有已连接的屏幕可以显示提示，SES 就会监听已启用的[音频设备](audio.zh-CN.md)和[背光](power.zh-CN.md)，即使顶栏已关闭。只有读数发生变化才显示提示。第一次读取、数值不变或操作仍在等待时都不会弹出。设备消失时对应的提示也会消失。没有提示时，可以检查目标屏幕，再用 `ses get audio`、`ses get microphone` 或 `ses get brightness` 查看相应读数。屏幕提示没有独立的订阅主题。监听读数不需要写权限，用[硬件按键](../integration/compositors.zh-CN.md)调节设备则需要。
