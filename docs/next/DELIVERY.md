# SES 交付报告与版本复审

**2026-12-22 · 审核代码 [`3a08833`](https://github.com/W-874/Serial-Experiments-Shell/tree/3a088333cfd36f350a96e8c0c90154350bc21b49) · [相对上次交付的差异](https://github.com/W-874/Serial-Experiments-Shell/compare/d4d65d642ed1afbacdde9ea5bf34ed802b185b05...3a088333cfd36f350a96e8c0c90154350bc21b49) · [复审核对表](REVIEW.md) · [复验方法](PROGRESS.md#复验本版)**

M3.5 至 M5 完成了服务、合成器和静态主题的整合。上次报告 `d4d65d6` 之后的 10 个提交集中在四条日用路径。优先复核蓝牙误报连接、通知优先级、启动器重复提交，以及顶栏变宽或缩窄后的点击位置。第 11 节区分了自动化证据与实机观察。

| 日用变化 | 本版行为 | 复核入口 |
| --- | --- | --- |
| 蓝牙 | 区分临时链路、已配对和服务已连接。支持仅配对、配对并连接，以及配对成功后单独重试连接。信任仍需单独确认 | [连接状态](../../src/backend/native/bluetooth.rs) · [身份核对](../../src/backend/native/bluetooth/bond.rs) · [配对与重试](../../scripts/phase2/test_bluetooth_pairing.py) |
| 通知 | 弹窗铃铛和标题按低、普通、紧急分别使用 `secondary`、`accent`、`danger`，默认灰、蓝、红。历史和详情保留优先级，无额外等级文字 | [显示与超时](../phase3/NOTIFICATIONS.md#优先级配色) · [替换、历史和勿扰](../../scripts/phase3/test_notifications.py) |
| 启动器 | 合成器可绑定 `ses toggle launcher`。发起启动后结果列表保持原位，等待时抑制重复提交，失败保留查询 | [快捷键](../phase3/LAUNCHER.md#快捷键) · [启动过程](../../src/ui/search.rs) · [交互测试](../../scripts/phase3/test_launcher.py) |
| 顶栏与托盘 | Wi-Fi、音量、亮度、电池按可见读数调整宽度，支持全局及按输出设置 `iconOnly`。纯图标与蓝牙等宽，托盘单独分组 | [布局](../../src/layout.rs) · [命中与绘制](../../src/ui/bar.rs) · [分屏示例](../../examples/multi-output.toml) · [缩放回归](../../tests/render.rs) |

以下三张图取自隔离的 Sway 会话，左侧均为同一组模拟托盘应用。纯图标按钮宽 35 个逻辑像素，带一至三位百分比时分别为 50、58、66。0% 保留读数。托盘每格 28，两组之间最多留 8，空间不足时先缩小间距。

| 显示状态 | 同一输出的右侧区域 |
| --- | --- |
| 不同位数 | ![音量 9%，电量 66%](../screenshots/native/bar-values.png) |
| 隐藏百分比 | ![纯图标与蓝牙等宽](../screenshots/native/bar-icons.png) |
| 未插电且低电量 | ![电量 9% 呈红色](../screenshots/native/bar-low.png) |

## 1. 使用变化

- Wi-Fi 详情可[确认断开](../../scripts/phase2/test_disconnect.py)当前连接。目标不明确、权限不足或身份已变化时拒绝请求。系统网络策略仍可自动重连。
- [通知和电源模式](../USAGE.md)统一为显式启用。需要这两项时设置 `modules.notifications = true` 和 `modules.power-profiles = true`。模拟守护进程也遵守开关。
- [服务](SERVICES.md)跟随消费者启停。修改配色保留面板、字体与后端。无效重载保留旧配置。[剪贴板](../phase3/CLIPBOARD.md)恢复后跳过已有选择，短数字规则可配置，敏感 MIME 始终拒收。

## 2. 上轮 Gemini 评审与本次复审

[上轮 17 项逐条核对](REVIEW.md#上轮评审的逐项核对)以 `935baf8` 为起点。六项 P1 均已处理。P2 中已处理模块声明、调色板、托盘监听和数字误判，Nix 仍由 Rust 校验字段。P3 的私有场景清理已加强。本版的[待复核问题](REVIEW.md#本版待复核问题)单列，尚待新一轮独立评审。

## 3. 依赖变化

原有 System 同步到 State、两套设备面板和 App 直接持有 niri 的路径已移除。当前由消费者合并 [Demand](../../src/backend/model.rs)，适配器发布快照，Shell 生成场景。[Feed](../../src/wayland/desktop.rs)统一交付桌面事件。[配置重载](../../src/wayland/reload.rs)在后台验证后按差异应用。

## 4. 源码导航

[目录与职责](MODULES.md)列出从 CLI、IPC 和配置，到设备、界面、渲染与协议的入口。测试与历史资料见[文档索引](../README.md)。

## 5. 新增标准模块

以电源模式为例，在 [modules!](../../src/config.rs) 声明标识及能力，绑定提供者，接入视图、动作和私有测试。复用现有提供者时无需新增设备连接。详见[接入步骤](MODULES.md#模块示例)。

## 6. Mock 和 Native

两者共享 State、[设备视图](../../src/ui/services.rs)、命中范围、确认和过期目标检查。模拟器处理合成数据与动作结果，原生适配器执行服务调用和回读。[对照测试](../../tests/services.rs)比较相同输入下的场景和动作。独占协议另用私有服务测试。

## 7. 合成器

| 模式 | 行为 |
| --- | --- |
| auto | 初次 niri 握手失败或超时回退 Wayland。已确认的连接断开后退避重连 |
| niri | 通过 EventStream 显示工作区、标题与焦点。无套接字时降级 |
| wayland | 按需使用 ext-workspace-v1 和 wlroots foreign-toplevel。缺少焦点证据时不推断标题，不支持激活时只展示 |
| --mock | 固定数据和进程内工作区切换 |

各图形模式均需 layer-shell。详见[多屏和降级矩阵](COMPOSITOR.md)及[合成器按键示例](../phase3/bindings.kdl)。

## 8. 调色板和实际渲染

共十套静态预设。默认 `ses`，另有 `material-3`、Catppuccin 的 Latte、Frappé、Macchiato、Mocha 和 Tokyo Night 的原版、Storm、Moon、Day。[十张实际截图](GALLERY.md)采用相同的合成内容。配色来源和许可见[主题说明](THEMES.md)及[DMS 调研](DMS-THEMES.md)。不自动从壁纸取色。

![默认 SES 信息中心](themes/ses.png)
![Catppuccin Latte 信息中心](themes/catppuccin-latte.png)

## 9. 导出与声明式配置

```sh
ses theme list
ses theme check --config examples/daily.toml
ses theme export --preset tokyo-night-moon
ses theme export --preset material-3 --format css
ses theme export --preset catppuccin-mocha --template examples/themes/foot.ini.tmpl
```

默认写到标准输出。模板只替换颜色。导入 Home Manager 模块后可声明 `programs.ses.settings.theme.preset = "catppuccin-mocha";`。已有扁平颜色键优先于预设。参见[构建期导出](THEMES.md#home-manager-构建期导出)、[三种示例](../../examples/nix/)和[离线检查](../phase3/NIX.md#离线检查)。

## 10. 日用差异

| 类别 | 处理 |
| --- | --- |
| A 桌面常用功能 | 顶栏、启动器、通知、托盘、壁纸、剪贴板、OSD、设备控制及会话确认由 SES 提供 |
| B 合成器 | 窗口策略、布局、输入、动画与快捷键保留在合成器 |
| C 外部工具 | 锁屏、认证、输入法、动态取色等按现有工具组合 |
| D 排除 | 保持声明式配置，不增加图形设置中心 |
| E 实机验证 | 主力机配置同步状态、扩展坞、挂起、解锁及真实设备操作仍需现场核对 |

[DMS 功能逐项对照](DAILY.md)给出各项证据、限制与迁移顺序。

## 11. 版本验证

以下结果对应 `3a08833`。计数按各套测试分别列出，套件之间存在重叠。[复验方法](PROGRESS.md#复验本版)包含构建命令、字体要求和截图差异说明。

| 检查 | 结果 |
| --- | --- |
| Rust | 格式与全目标 Clippy 严格检查通过。工作区 175 项通过。另行执行的私有 Pulse 与图标覆盖检查均通过，本机 43 个应用条目均解析到图标 |
| [私有集成](../../scripts/test-native.sh) | Cargo 发布版和 Nix 打包版各通过 28 组，包含新增的蓝牙配对流程。覆盖服务退出、权限、过期目标、按需订阅、独占名称共存、剪贴板、跨屏、输入法与会话确认 |
| [资源释放](../../scripts/phase2/test_lifecycle.py) | 100 次面板开关后工作线程和观察者释放，文件描述符数量与顶栏缓冲回到初始值 |
| [渲染](../../scripts/review.py)及 [Wayland](../../scripts/test-wayland.py) | 两个版本均逐字节复现 65 张基线，包括 23 张面板、6 张审阅图、13 张变体和 23 张 Wayland 截图。[11 项几何](../screenshots/geometry.csv)和[协议快照](../protocols.json)一致。覆盖 1、1.25、1.5、2 倍缩放。另核对十套预设的热切换和实际画面 |
| [真实客户端](../../scripts/phase3/test_clients.py) | 私有环境下的 [mpv](../../scripts/phase2/test_media.py)、[Fcitx5/Rime](../../scripts/phase3/test_fcitx.py)、foot、notify-send 操作和托盘菜单通过。六个[应用配置解析器](../../scripts/test-theme-apps.py)通过全部 60 种组合 |
| Nix | x86_64-linux 的构建和 flake check 通过，包内 160 项通过。NixOS 和 Home Manager 生成的配置一致，服务单元和[三种配置](../../scripts/phase3/test_nix_profiles.py)通过检查。另验证全局隐藏、单屏只隐藏音量和空列表恢复，打包版复现上方三张图。aarch64-linux 仅求值 |

### 实机观察与待验证范围

在获授权的临时 niri 会话中，DMS 暂停，SES 提供顶栏、壁纸、通知和托盘，启动器使用 Super + 空格。使用者在蓝牙修复后确认能实际连接。通知测试经标准桌面通道发送。应用是否在前台发送完成提醒由发送端决定，SES 的接收测试只覆盖实际送达的请求。

本轮保留宿主原有的 Nix 和 niri 配置。自动化用例中的配对、断网、关机、注销、锁屏和挂起均在隔离环境模拟。实机试用关闭剪贴板监听。跨设备蓝牙兼容性、实际音频路由、唤醒、物理扩展坞、其他 GPU 与目标主力机仍需单独验证。长时间性能测试继续暂停。

## 12. Git 与交接

分支 `codex/ses-reliability-compositor-themes` 从 `935baf8` 创建。截至受测代码 `3a08833` 累计 56 个提交。上轮报告为 `d4d65d6`，上次推送的代码为 `ed63ce5`。本报告随单独的文档提交发布。复核代码时可固定以下范围，避免分支后续移动影响结果。

```sh
git log --reverse --oneline d4d65d6..3a08833
git diff --stat d4d65d6 3a08833
git diff ed63ce5 3a08833 -- src tests scripts
git status --short --branch
```

## 13. 保留的技术债

多屏脏事件仍可能重算全部输出，损伤区使用单一外接矩形。字形缓存按条数限制，顶栏百分比按字符列预留宽度，自定义字体仍需检查。Nix 缺少逐字段 Schema。私有数据尽力清零，已交给合成器的缓冲与第三方库副本不受 SES 完全控制。详见[审查边界](REVIEW.md)。

实机更新还暴露出应用进程归属问题。启动器创建的辅助进程可能留在 SES 的 systemd 控制组，随服务重启被终止。本次试用在重启前将两个辅助进程临时移到独立 scope，确认二者继续运行。通用的进程隔离仍待处理。

## 14. M6 与 M7

M6 先在单独的登录环境验证可信锁屏器、认证代理、输入法、实际热插拔和唤醒。按模块移交独占服务，保留回退入口。M7 再以相同电源、字体、输出和功能组合分别测量最小栏与完整桌面的启动、唤醒、内存、交互和多屏重绘。旧性能数据仅供追溯。
