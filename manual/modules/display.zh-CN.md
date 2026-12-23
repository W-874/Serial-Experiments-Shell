# 多显示器、壁纸与屏幕提示

[English](display.md) · [手册首页](../README.zh-CN.md) · [顶栏布局](bar.zh-CN.md) · [配置示例](../configuration/cookbook.zh-CN.md) · [合成器](../integration/compositors.zh-CN.md)

同一 Wayland 会话里，一个 SES 实例就能管理所有屏幕上的顶栏、壁纸和屏幕提示（OSD）。三项可以分别设置。壁纸和屏幕提示默认关闭，启用后在只读模式下也能显示。

![双屏使用 Tokyo Night 配色，右屏只显示时间](../../assets/screenshots/live-outputs.png)

## 多显示器

运行 `ses stats`，在 `outputs[].name` 中找到显示器名称。下面的例子要换成自己的名称，大小写也要一致。合成器还没提供完整信息时，`wl-3` 这样的名字可能只是临时名称。屏幕位置、旋转、分辨率和缩放在合成器中设置。

```toml
[modules.wallpaper]
enable = true

[layout]
center = ["clock"]

[outputs.DP-1.layout]
left = ["launcher", "workspaces"]
right = ["tray", "audio", "network"]

[outputs.HDMI-A-1.layout]
left = ["workspaces"]
right = ["window-title"]

[outputs.HDMI-A-1.modules.wallpaper]
color = "#192f40"

[outputs.DP-2]
enable = false
```

`outputs.DP-2.enable = false` 关闭该屏的所有 SES 界面。`outputs.DP-1.layout.enable = false` 只关顶栏，`outputs.DP-1.modules.wallpaper.enable = false` 只关壁纸。剪贴板、托盘和通知服务在各屏之间共享。

## 壁纸

只需开启一次壁纸功能。Home Manager 写 `programs.ses.settings.modules.wallpaper.enable = true;`。直接用 TOML 就写下面这一行。

```toml
modules.wallpaper.enable = true
```

以后换图无需重建系统。第一条设置全局背景，第二条单独给 DP-1 选图。重置 DP-1 后恢复全局背景。

```sh
ses wallpaper set ~/Pictures/lake.jpg
ses wallpaper set ~/Pictures/dusk.webp --output DP-1
ses wallpaper get --output DP-1
ses wallpaper reset --output DP-1
ses wallpaper reload
```

SES 先验证 PNG、JPEG 或静态 WebP，再原子替换 `$XDG_DATA_HOME/ses/wallpapers/current`，通常是 `~/.local/share/ses/wallpapers/current`。分屏副本保存在旁边的 `outputs/` 下。移动原图、重启、切换 Home Manager 配置都不会删掉副本。`get` 显示该范围内的托管文件，`reset` 只删这个副本。

关闭屏幕或壁纸模块优先。接下来依次看该屏声明的图片或纯色、该屏保存的图片、全局声明的图片或纯色、全局保存的图片、背景底色。声明覆盖了你的选择时，命令会提示。只写 `color` 表示纯色，要给图片加底色可以同时写 `mode = "fit"`。

想跟随某个文件的变化，就指定 `modules.wallpaper.image`。原地更新、替换和修复文件都会触发刷新。找不到文件或图片损坏时保留上次有效图片，第一次加载则显示底色。使用不超过 32 MiB、单边不超过 8192 像素且总计不超过 33,554,432 像素的本地文件。可以用 `ses stats` 查看 `wallpaper.error`。

### 图片如何铺放

`mode` 只管图片的显示方式。指定 `image` 或只开启壁纸功能时默认用 `fill`。显式选择 `solid` 会忽略图片。要关闭背景，用 `enable = false`。壁纸层 `ses-wallpaper` 不接收鼠标和键盘输入。

| 模式 | 效果 |
| --- | --- |
| `solid` | 只显示纯色，即使继承了图片也会忽略 |
| `fill` | 等比放大或缩小，居中裁切，铺满屏幕 |
| `fit` | 完整显示图片，必要时留边 |
| `center` | 按原始物理像素居中，超出屏幕的部分裁掉 |
| `tile` | 按原始物理像素从左上角开始平铺 |

## 屏幕提示

开启 `modules.osd` 后，音量、麦克风音量、静音状态或背光亮度变化时会出现短暂的提示。在其他应用里调节也会触发。鼠标点击可以穿过提示，键盘焦点不受影响。

![音量提示出现在屏幕上方](../../assets/screenshots/osd.png)

下面的设置让投影仪以外的屏幕都显示提示。笔记本上的提示放在右上角，其他屏幕放在底部。

```toml
[modules.audio]
enable = true

[modules.brightness]
enable = true

[modules.osd]
enable = true
output = "all"
position = "bottom"
margin = 36
timeoutMs = 1100

[outputs."eDP-1".modules.osd]
position = "top-right"
margin = 32

[outputs."HDMI-A-1".modules.osd]
enable = false
```

- `output` 默认为 `"active"`，依次尝试合成器报告的焦点屏幕、当前面板所在屏幕、上次用鼠标操作 SES 的屏幕，最后选第一块屏幕。`"all"` 选择全部屏幕。写具体名称就只在那块屏幕上显示，拔掉后不会转移到别处。
- `position` 默认为 `"bottom"`，还可以选 `"top-left"`、`"top"`、`"top-right"`、`"center"`、`"bottom-left"` 和 `"bottom-right"`。
- `margin` 默认为 48 个逻辑像素，可设为 0–4096。SES 会让提示留在屏幕内，并避开自己的顶栏。
- `timeoutMs` 默认 1500 毫秒，可设为 100–10000，使用当前活动屏幕的设置。每次读数变化都会重新计时。

用 `outputs.DP-1.modules.osd.enable = true` 可以明确为这块屏幕开启提示，覆盖全局目标。设为 `false` 只关掉这块屏幕上的提示。

只要有已连接的屏幕可以显示提示，SES 就会监听已启用的[音频设备](audio.zh-CN.md)和[背光](power.zh-CN.md)，即使顶栏已关闭。只有读数发生变化才显示提示。第一次读取、数值不变或操作仍在等待时都不会弹出。设备消失时对应的提示也会消失。没有提示时，可以检查目标屏幕，再用 `ses get audio`、`ses get microphone` 或 `ses get brightness` 查看相应读数。屏幕提示没有独立的订阅主题。监听读数不需要写权限，用[硬件按键](../integration/compositors.zh-CN.md)调节设备则需要。
