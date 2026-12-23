# 首次试用 SES

[English](tutorial.md) · [手册](../README.zh-CN.md) · [安装](README.zh-CN.md) · [迁移](migration.zh-CN.md) · [故障排查](troubleshooting.zh-CN.md)

从空白配置开始，逐步搭好一条日用顶栏。前六步不会改动登录配置。最后一步可选，完整桌面会接管更多功能，请在独立测试会话中试用。

在同一 Wayland 会话中打开**两个终端**，都进入[源码根目录](README.zh-CN.md)，设置相同的 PATH。**终端 A** 在前台运行 `ses daemon`，**终端 B** 发送命令。每条启动守护进程的命令都会开始一次新的试用。启动下一个实例前，先等 A 回到命令提示符。

## 1. 从空白配置开始

这一步无需 Wayland。在 **A** 的源码目录下创建私人试用目录。如果已有 `ses-trial`，请先停下，换一个新的源码目录，避免覆盖之前的工作。

```sh
mkdir -m 700 ses-trial &&
  touch ses-trial/empty.toml &&
  ses check-config --config ses-trial/empty.toml &&
  ses render hub --config ses-trial/empty.toml --out ses-trial/hub.png
```

应看到 `OK ses-trial/empty.toml`，并生成一张信息中心的 PNG。用图片查看器打开它。空白 TOML 会选用内置默认值。显式指定 `--config` 后，试用不会读取现有的用户或系统配置。图片使用示例数据。若校验通过但绘制失败或文字缺失，请先[检查字体](README.zh-CN.md#运行环境)。

## 2. 检查显示并试用模拟顶栏

从这一步起，需要[兼容的 Wayland 会话](../integration/compositors.zh-CN.md)。如果希望保留现有顶栏的布局，完成下方检查后直接转到第 3 步。即使使用模拟数据，顶栏也会占用实际屏幕空间。

在**两个终端**中都检查可执行文件和显示环境。

```sh
command -v ses
ses --version
printenv WAYLAND_DISPLAY XDG_RUNTIME_DIR
ses stats
```

可执行文件、版本、显示名称和运行时目录应一致。首次启动守护进程前，出现 `No such file or directory` 一类 IPC 错误是正常的。**如果 stats 返回 JSON，说明已有实例在运行。** 请保留原实例，另找测试会话。若缺少环境变量、权限不足或连接超时，请先[检查会话](troubleshooting.zh-CN.md)。不要猜测显示名称或更改套接字权限。

在 **A** 中使用第 1 步创建的空白文件启动。

```sh
ses daemon --mock --fixed-time --config ses-trial/empty.toml
```

应看到默认顶栏、模拟读数和静止的时钟。模拟模式仍会绘制真实的 Wayland 图层。模拟锁屏无法保护会话。如果 A 因缺少 layer-shell 或连接失败而退出，请先用离屏预览，等有兼容会话后再继续。如果提示 `SES already running on this display`，不要再向该实例发送命令。

顶栏出现后，在 **B** 中查看试用实例并退出。

```sh
ses stats
ses quit
```

检查 `services.mode` 是否为 `mock`，以及 `outputs` 中是否有 `bar` 的矩形尺寸。退出后顶栏应消失，A 应回到命令提示符。如果进程仍在运行，请先[检查 IPC 和显示](../integration/cli.zh-CN.md)。

## 3. 和现有 Shell 共用桌面，单独打开面板

保留原来的顶栏、启动器、通知服务和托盘。确认没有 SES 实例在运行后，在 **A** 中启动 [standalone.toml](../../examples/standalone.toml)。

```sh
ses daemon --read-only --config examples/standalone.toml
```

此时应当没有新窗口或顶栏。该配置关闭了顶栏和启动器。SES 读取真实服务数据。`--read-only` 禁止写入设备、启动应用和切换工作区，也会跳过通知、托盘、剪贴板和认证代理等功能。重载配置后该限制仍然有效。换用其他配置时，只读模式仍可能绘制壁纸和屏幕提示。

先在 **B** 中检查当前实例。

```sh
ses stats
ses get audio --json
```

`services.mode` 应为 `readOnly`，每个输出的 `bar` 都应为 `null`。音频读数取决于实际可用的服务。如果 `get` 返回 `unavailable` 但 `stats` 正常，可以继续测试面板，再单独[排查音频服务](troubleshooting.zh-CN.md)。

在 **B** 中逐行执行下面的命令，每次输入完整的一行。每行会让面板显示三秒，再把焦点交还终端。请等待命令结束，期间不要点击其他位置。

```sh
ses open audio && sleep 3 && ses close
ses toggle hub && sleep 3 && ses toggle hub
```

第一行打开音频面板，再显式关闭。第二行打开信息中心，再在相同输出上切换一次将其收起。信息中心在响应中显示为 `"panel":"clock"`，关闭后显示 `"panel":null`。如果焦点仍在面板中，按 Esc 逐层退出。遇到 `disabled` 或 `no-output` 时，请核对[面板名称和输出选择](../integration/cli.zh-CN.md)。

在 **B** 中结束独立面板试用，等待 A 返回。如果只需要[与原 Shell 并用的面板](migration.zh-CN.md)，到这里就可以了。

```sh
ses quit
```

## 4. 只显示时钟

选择不会与其他顶栏争用屏幕空间的测试会话。在 **A** 中，把[时钟示例](../../examples/configs/clock.toml)复制到第 1 步创建的私人目录。该示例保留日历，关闭设备模块。

```sh
cp examples/configs/clock.toml ses-trial/bar.toml &&
  ses check-config --config ses-trial/bar.toml &&
  ses daemon --read-only --config ses-trial/bar.toml
```

每条顶栏应只在中央显示当前时间。点击时钟可打开日历，按 Esc 关闭。在 **B** 中查看各输出的状态。

```sh
ses stats
```

该示例使用默认的 26 逻辑像素栏高。若缺少某个输出，请先检查 `outputs` 和合成器。若 `bar` 一直为 `null`，请核对 A 的启动命令所选文件和[顶栏设置](../configuration/README.zh-CN.md)。**保留这个实例运行**，继续第 5 步。

## 5. 改成轻量日用顶栏

在 **B** 中，基于 [low-memory.toml](../../examples/configs/low-memory.toml) 修改配置。以下命令会在 `[bar]` 下添加一行，把高度设为 32 逻辑像素。示例在左侧显示工作区，右侧显示音频和电池，关闭窗口标题跟踪、启动器、媒体、后台历史和控制中心。

```sh
sed '/^\[bar\]$/a\
height = 32' examples/configs/low-memory.toml > ses-trial/next.toml &&
  ses check-config --config ses-trial/next.toml &&
  mv ses-trial/next.toml ses-trial/bar.toml &&
  ses reload
ses stats
```

SES 会监听启动时选定的路径，文件改名后可能已自动重载。手动重载可以取得明确响应。确认顶栏变高，`reloads` 增加。计数可能增加多次。合成器完成尺寸调整后，可再次检查栏高。工作区依赖相应的适配器，台式机可能没有电池读数。

若校验失败，请先修正 `next.toml` 再替换当前文件。后续编辑若被守护进程拒绝，上一份有效配置会继续生效，`rejected` 计数增加。**仅在需要恢复纯时钟时**，在 **B** 中执行以下命令。

```sh
cp examples/configs/clock.toml ses-trial/bar.toml &&
  ses reload &&
  ses stats
```

切换到另一个 `--config` 路径需要重启。其他布局见[笔记本](../../examples/configs/laptop.toml)、[工作站](../../examples/configs/workstation.toml)和[只读](../../examples/read-only.toml)示例。

## 6. 退出并检查清理结果

确认 A 仍在运行你的试用实例，在 **B** 中收起面板并请求正常退出。

```sh
ses close
ses quit
```

等待 A 回到命令提示符。此时 SES 的图层应已消失。在 B 中再次执行 `ses stats`，预期会出现 IPC 连接错误。正常退出会移除套接字，可能留下空的运行时目录。如果 A 未能启动或已经退出，请跳过 `quit`。若又出现一个实例，先按[故障排查](troubleshooting.zh-CN.md)确认其启动方式。

要保留这条顶栏，请保存 `ses-trial/bar.toml` 并参考[配置与自启动](README.zh-CN.md#配置与自启动)。要长期使用只读模式，可保留命令行参数，或把 `services.readOnly` 设为 true。不再需要试用文件时，先查看目录，只删除自己创建的文件。下列命令假设第 5 步已完成，且已另存需要保留的修改。

```sh
rm -- ses-trial/empty.toml ses-trial/hub.png ses-trial/bar.toml
rmdir -- ses-trial
```

若目录非空，请检查其余文件。校验失败时可能留下 `next.toml`。原桌面的启动项无需更改。

## 7. 可选的完整桌面试用

只在**独立测试登录会话**中继续。先准备好可用于恢复的终端，确认没有其他程序占用相关功能。仅嵌套一个显示仍可能共用日常会话的总线。请先阅读[迁移检查清单](migration.zh-CN.md)并检查 [daily.toml](../../examples/daily.toml)。若无法隔离会话，建议继续用独立面板或查看[截图](../gallery.zh-CN.md)。

在 **A** 中创建私人副本，先用模拟服务预览完整布局。若已有 `ses-desktop`，请换一个新的目录。应看到顶栏和纯色背景，原有壁纸可能被覆盖。模拟设备无法验证真实的托盘、剪贴板或应用索引。

```sh
mkdir -m 700 ses-desktop &&
  cp examples/daily.toml ses-desktop/config.toml &&
  ses daemon --mock --fixed-time --config ses-desktop/config.toml
```

在 **B** 中查看控制中心并退出。等 A 回到命令提示符再继续。

```sh
ses open control-center && sleep 3 && ses close
ses quit
```

试用原生模式前，再次检查测试会话的总线、壁纸程序和历史管理器。**下一条启动命令会启用真实控制、通知和托盘服务、壁纸、OSD 以及内存剪贴板历史。** 启动器历史也会保存在磁盘上。如果不希望记录剪贴板，请先编辑 `ses-desktop/config.toml`，将 `[modules]` 下的 `clipboard = true` 改为 `clipboard = false`。保留外部认证和锁屏服务。试用期间请避免复制敏感信息或确认设备与会话操作。

只有在上述功能可以交给 SES 时，才在 **A** 中启动原生示例。

```sh
ses check-config --config ses-desktop/config.toml &&
  ses daemon --config ses-desktop/config.toml
```

在 **B** 中查看模式、短暂打开启动器并检查会话服务。

```sh
ses stats
ses open launcher && sleep 3 && ses close
ses get notifications
ses get tray
```

检查 `services.mode` 是否为 `native`，顶栏和壁纸是否出现，启动器能否搜索。列表可能为空。若服务查询失败或迟迟未就绪，请先检查会话总线和[其他服务提供者](migration.zh-CN.md)。最后按第 6 步在 B 中运行 `ses quit`。进程退出后，可另存或清理 `ses-desktop` 中的试用副本。

## 恢复原桌面

若自己的前台试用实例仍在运行，请在相同显示中运行 `ses quit`。如果 IPC 失效，可以在**运行该前台进程的终端**按 Ctrl+C。不要删除正在使用的套接字或结束合成器。如果另外配置了托管启动，请按[对应的回退步骤](migration.zh-CN.md)恢复原服务和快捷键。核对原顶栏、壁纸、通知、托盘、锁屏器和授权提示。退出 SES 无法撤销已经生效的设备变更或恢复已经清空的历史。
