# 媒体播放

[English](media.md) · [手册首页](../README.zh-CN.md) · [模块索引](README.zh-CN.md) · [音量](audio.zh-CN.md) · [日历与通知](panels.zh-CN.md)

点击时钟可以看到当前曲目、封面和播放控件。只想看播放器时，运行 `ses open media`。曲目、艺人、专辑和播放位置来自同一会话总线上支持 MPRIS 的应用。

![日历左侧显示播放器和通知历史](../../assets/screenshots/media.png)

## 选择播放器

同时打开多个播放器时，点击标题区域可以依次切换，悬停可以查看详情。只要 SES 还在跟踪选中的播放器，就会优先显示它。如果没有其他程序订阅媒体状态，关闭面板后再打开，选中的播放器可能会变。

默认优先显示正在播放的应用，其次是已暂停的，最后是已停止的。同一状态下优先显示最近有活动的应用。已停止的播放器需要提供曲目 ID 或标题才会出现。没有曲目时，信息中心可能直接隐藏播放器。单独打开媒体面板可以看到更具体的提示。

## 控制播放和进度

点击上一首、播放或暂停、下一首。用键盘时，按 Tab 或上下键移动焦点，按 Enter 或空格操作。点击或拖动进度条可以跳转。选中进度条后，左右键每次移动总时长的 5%。焦点在信息中心的其他位置时，左右键可以切换月份。

在[合成器](../integration/compositors.zh-CN.md)中绑定 `ses key previous`、`ses key play-pause` 和 `ses key next` 可以控制选中的播放器。选择播放器和拖动进度需要打开面板。只读模式下仍可切换查看不同的播放器。

直播等内容可能没有总时长或当前位置。缺失的时间显示为 `--:--`。要跳转进度，播放器需要允许控制和定位，并提供有效的 `mpris:trackid` 和大于零的 `mpris:length`。其他按钮能否使用也取决于播放器提供的功能。

## 单独使用播放器

保留原来的顶栏，把 `ses toggle media` 绑到快捷键，再用下面的配置启动 SES。此时 `ses toggle hub` 也只显示媒体。如果要从 SES 顶栏进入播放器，在 `layout.center` 里放 `clock`。`media` 不能直接放进顶栏。关闭 `modules.media` 会同时停用媒体面板和相关 IPC 控制。

```toml
layout.enable = false
modules.media.enable = true
modules.calendar.enable = false
modules.notifications.enable = false
```

## 封面

播放器卡片宽度达到 320 个逻辑像素才会显示封面。SES 接受指向本地普通 PNG 或 JPEG 文件的 `file:` 地址，大小上限为 4 MiB，尺寸上限为 2048 × 2048 像素。符号链接和远程地址会跳过。可以用 `theme.mediaCover` 指定同样大小限制内的本地 PNG 作为备用封面。相对路径以配置文件所在目录为起点。

封面可能比标题晚一点出现。SES 在后台一次解码一张图片，保留边长不超过 256 像素的缩略图。`hasArt` 指的是已解码的播放器封面。

## MPRIS 与脚本

下列命令适用于 sh、Bash、zsh 和 fish。按 Ctrl+C 结束订阅。

```sh
ses get media --json
ses subscribe media --json
```

可以查看 `count`、`hasTrack`、`playing` 和 `canSeek`。返回内容省略了标题、路径和图片。找不到播放器时，看看应用是否启用了 MPRIS，以及它和 SES 是否使用同一条会话总线。

SES 最多跟踪 32 个 `org.mpris.MediaPlayer2.*` 名称，同一连接上的别名会合并。SES 通过 `/org/mpris/MediaPlayer2` 上的 `org.mpris.MediaPlayer2.Player` 接口读取信息，监听服务归属、属性和播放位置跳转信号。播放时，可见的进度条每秒在本地更新一次，无需每秒查询播放器。
