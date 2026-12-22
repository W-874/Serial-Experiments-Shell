# 从 DMS 分步迁移

## 依据与边界

核对过本机安装的 Dux Modular Shell 2.1.2、现有 DMS 设置和 niri 的绑定类别、可见的宿主 NixOS 配置，以及 [X280 前序实测](../phase2/X280.md)。设置文件只声明了少数主题、光标等选项，无法据此确定用户的每个顶栏小组件。下表以可见绑定、用户明确描述的操作和现有系统服务为依据。绑定存在不能说明使用频率。

宿主仓库的 ThinkPad X280 和公共模块声明了 niri、DMS 用户服务与登录界面、UPower、power-profiles-daemon、剪贴板工具和 Fcitx5/Rime。还可见 work-pc 配置，无法确认它就是同步过的主力机。没有复制个人绑定、设备标识、配置值或剪贴板内容。历史验证与本轮执行结果分开记录，见[进度](PROGRESS.md)。

## 功能对照

A 是 SES 要承担的日用功能。B 由合成器管理。C 交给现有工具。D 超出 SES 的设计范围。E 需要独立实机条件。证据列给出可复查的实现、配置或测试入口，具体已执行范围以进度为准。

| 操作 | 类别 | 当前行为、差异与证据 |
| --- | --- | --- |
| 顶栏与控制中心 | A | 按输出设置位置和入口，支持收纳、独立面板和纯时钟。[用法](../USAGE.md) |
| 工作区、窗口标题 | A/B | 显示状态、按能力激活。重命名、焦点和布局由合成器处理。[矩阵](COMPOSITOR.md) |
| 启动、查找应用 | A | XDG 条目、图标、中文关键词、模糊查询、键盘和常用排序。[启动器](../phase3/LAUNCHER.md) |
| Desktop Actions、终端 | A | 子操作和终端参数按条目解析。[集成用例](../../scripts/phase3/test_launcher.py) |
| 中文、Fcitx5/Rime | A/C | SES 处理预编辑、提交和光标。保留宿主词库、候选和切换键。[协议](../../scripts/phase3/test_ime.py)及[私有 Fcitx](../../scripts/phase3/test_fcitx.py) |
| 通知、历史、勿扰 | A | 显式开启，信息中心查看和操作，不抢现有名称。[通知](../phase3/NOTIFICATIONS.md) |
| 托盘和 DBusMenu | A | 图标直达菜单，只折叠放不下的图标。按名称跟踪退出和重注册。[托盘](../phase3/TRAY.md) |
| 剪贴板 | A/C | 内存文本和图片、检索、删除、隐私模式及过滤。若保留 cliphist，先禁用 SES 监听。旧工具可独立保存历史。[边界](../phase3/CLIPBOARD.md) |
| 壁纸 | A/B | 支持各输出、重载、热插拔和五种显示模式。niri 工作区过渡背景使用[图层规则](../phase3/wallpaper.kdl) |
| OSD | A/B | 音量、麦克风、背光随事件提示，按输出设置位置。合成器绑定硬件键。[显示说明](../phase3/DISPLAY.md) |
| 音频与麦克风 | A | 输入输出路由、静音、默认设备变化和设备退出。[音频测试](../../scripts/phase2/test_audio.py) |
| 应用音量 | A | 按音频流调整并核对目标，沿用系统混音服务。[适配器](../../src/backend/native/audio.rs) |
| 电池与背光 | A | 外接电源强调色，低电量警示，详情与亮度控制按能力显示。[电源测试](../../scripts/phase2/test_power.py) |
| 电源模式 | A | 显式开启，独立或从电池面板进入，确认后写入。[测试](../../scripts/phase2/test_profiles.py) |
| NetworkManager | A | 网络和已保存配置、切换、断开。主动断开只针对核验过的活动连接，系统可自动重连。[测试](../../scripts/phase2/test_disconnect.py) |
| BlueZ | A | 扫描、仅配对、配对并连接、断开、信任和移除。日用示例按次注册 SES 代理。[配对与连接](../../scripts/phase2/test_bluetooth_pairing.py) · [信任与移除](../../scripts/phase2/test_bluetooth_details.py) |
| MPRIS | A | 播放器生命周期、切换和媒体操作随服务能力变化。[测试](../../scripts/phase2/test_media.py) |
| 多屏 | A/B/E | 输出共享设备订阅，布局和分辨率留给合成器。隔离双屏已覆盖，实际扩展坞需复测。[需求测试](../../scripts/phase3/test_service_scope.py) |
| 会话操作 | A/E | 菜单确认后走 logind，拒绝失效目标。只向私有服务提交测试动作。[测试](../../scripts/phase3/test_session.py) |
| 锁屏器 | C/E | 依赖可信会话锁。迁出 DMS 前验证 logind 的 Lock 处理与 PAM。单凭 LockedHint 不能证明安全。[配置](../phase3/SESSION.md) |
| 热重载 | A | 单份配置，校验失败保留上一份。单改颜色保留字体和服务。[实现](../../src/wayland/reload.rs) |
| 外部工具共存 | A/C | 可只启用面板。已有通知、托盘、壁纸、OSD 和历史工具按职责逐项交接。[独立示例](../../examples/standalone.toml) |
| 输出、输入、窗口规则、快捷键和自启 | B | [niri 绑定](../phase3/bindings.kdl)调用 CLI。[外观示例](../phase3/niri.kdl)可选，直角、2 像素边框和 4 像素间距 |
| 取色、记事、进程、夜色、阻止空闲、登录界面 | C | 在合成器中直接启动已有工具，例如绑定终端运行 btop，或为特定程序使用 systemd-inhibit。保留原有夜色和登录服务 |
| 从壁纸取色与应用刷新 | C | 可由外部工具生成静态颜色覆盖，再显式导出并刷新目标应用。[配色接口](THEMES.md) |
| 图形设置中心、复制 DMS 样式 | D | 保持 TOML、Nix 和 DESIGN.md 单一契约，避免第二份可编辑状态 |
| 主力机、真实休眠与独显 | E | 在目标系统独立会话确认显卡、缩放、热插拔、真实挂起恢复和用户授权，不能从本机配置推断结果 |

## 声明式入口

独立包使用 `nix build .#default`。使用者选择 [Home Manager 或 NixOS](../phase3/NIX.md) 一个入口。Home Manager 管理个人 XDG 配置，NixOS 可以提供系统默认值。每份 TOML 都使用包内 Rust 校验器。不要在 Nix store 中放凭据。

以下片段假定 flake 输入名为 ses，已通过 extraSpecialArgs 传入。NixOS 用户可改为导入 `ses.nixosModules.default` 并通过 specialArgs 传入。

```nix
{ pkgs, ses, ... }:
{
  imports = [ ses.homeManagerModules.default ];
  programs.ses = import "${ses}/examples/nix/minimal.nix" { inherit pkgs; };
}
```

| 替换导入文件 | 作用 |
| --- | --- |
| [minimal.nix](../../examples/nix/minimal.nix) | 只显示时钟，不启用自启动 |
| [panels.nix](../../examples/nix/panels.nix) | 关闭顶栏，单次启动 daemon 后用 ses toggle audio 调用 |
| [daily.nix](../../examples/nix/daily.nix) | 完整桌面，启用用户服务、字体、终端、通知和剪贴板等。只在已交接的会话使用 |

宿主若定义 `desktop.shell`，可以在宿主模块内用 `lib.mkIf (config.desktop.shell == "ses")` 包住完整的 SES 设置，并在 DMS 分支反向约束其用户服务。登录界面和锁屏器要单独核对。SES flake 不声明宿主选择项，也不会自动停掉其他桌面。

## M6 实机迁移和回退

1. 保留原桌面与绑定，在隔离会话验证目标字体、调色板、启动器和中文输入。与现有桌面并用时先用无顶栏配置和只读模式。
2. 先确认锁屏器、认证代理、快捷键和回退入口独立可用。逐个接管 OSD、壁纸、通知和托盘。只启用一套历史工具，检查隐私开关作用范围。
3. 在单独的测试登录中选择完整配置，核对多屏、声卡重连、网络、蓝牙、锁屏和唤醒。真实写入与会话动作另行授权。出现问题时退出测试实例并恢复原服务和绑定。
4. 记录已验证设备、协议及未支持的动作。M7 再在电源稳定、场景一致的条件下测量启动、空闲唤醒、内存、交互和多屏重绘，分别保留最小栏和完整桌面的结果。历史性能记录继续保留。
