# SES M3.5 至 M5 本地交付

本轮完成状态与服务收敛、合成器适配、静态主题和日用集成。按使用者后续指示结束旧的临时试用，重新加载原 niri 配置并恢复 DMS。后续验证使用隔离会话。未切换宿主 Nix 配置，未推送，未做长时间性能对照。

## 1. 使用变化

- Wi-Fi 详情可[确认断开](../../scripts/phase2/test_disconnect.py)当前连接。目标不明确、权限不足或身份已变化时拒绝请求。系统网络策略仍可自动重连。
- [通知和电源模式](../USAGE.md)统一为显式启用。需要这两项时设置 `modules.notifications = true` 和 `modules.power-profiles = true`。模拟守护进程也遵守开关。
- [服务](SERVICES.md)跟随消费者启停。修改配色保留面板、字体与后端。无效重载保留旧配置。[剪贴板](../phase3/CLIPBOARD.md)恢复后跳过已有选择，短数字规则可配置，敏感 MIME 始终拒收。

## 2. Gemini 评审

[17 项逐条核对](REVIEW.md)以 935baf8 源码为依据。六项 P1 均已处理。P2 中已处理模块声明、调色板、托盘监听和数字误判，Nix 仍由 Rust 校验字段。P3 的私有场景清理已加强。保留的工程取舍见第 13 节。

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

## 11. 验证

| 检查 | 结果 |
| --- | --- |
| Rust | 格式、全目标 Clippy 严格检查通过。工作区 166 项通过，默认忽略的私有 Pulse 和本机图标覆盖另行通过，43 个应用条目均解析到图标 |
| [私有集成](../../scripts/test-native.sh) | 调试版和 Nix 正式包各通过 27 组。覆盖服务退出、权限、过期目标、按需订阅、独占名称共存、剪贴板、跨屏、输入法与会话确认 |
| [资源释放](../../scripts/phase2/test_lifecycle.py) | 100 次面板开关后工作线程和观察者释放，文件描述符数量与顶栏缓冲回到初始值 |
| [渲染](../../scripts/review.py)及 [Wayland](../../scripts/test-wayland.py) | 23 张面板、6 张审阅图、13 张变体、22 张 Wayland 截图逐字节一致，11 行几何和[协议快照](../protocols.json)一致。覆盖 1、1.25、1.5、2 倍缩放。十套预设均通过热切换、像素和布局核对 |
| [真实客户端](../../scripts/phase3/test_clients.py) | 私有环境下的 [mpv](../../scripts/phase2/test_media.py)、[Fcitx5/Rime](../../scripts/phase3/test_fcitx.py)、foot、notify-send 操作和托盘菜单通过。六个[应用配置解析器](../../scripts/test-theme-apps.py)通过全部 60 种组合 |
| Nix | 三阶段 x86_64-linux 构建及 flake check 通过。M5 包内 153 项通过。NixOS 与 Home Manager 26.11 均实际求值并检查服务单元。[三种用例](../../scripts/phase3/test_nix_profiles.py)通过，生成配置逐字节一致。aarch64-linux 只求值 |

[复验记录](PROGRESS.md)保留阶段差异及修复经过。早期用例把空配置当作已启用通知，现分别断言默认禁用和显式启用，未更新旧基线。早期 mpv 一次无法定位，在私有服务复现了时长迟到的同类问题并修复。M5 首次 Nix 构建收到终止信号，重跑成功。Nix 对自定义输出 homeManagerModules 的提示由单独的模块检查覆盖。

未在真实登录环境执行关机、注销、锁屏、挂起、网络断开、配对或硬件写入，未读取实际剪贴板。真实唤醒、物理扩展坞、其他 GPU 和目标主力机尚未验证。

## 12. Git 与交接

本地分支 `codex/ses-reliability-compositor-themes` 从 `935baf8` 创建，共 46 个本地提交。阶段快照为 `2523c55`、`449eccc`，最后的运行时代码修复为 `ec6ac17`。新 Nix 示例测试见 `6e455f0`。精确交付提交见包内 RESTORE.md，完整顺序见 COMMITS.txt。运行 `sha256sum -c SHA256SUMS` 后按恢复说明在空目录克隆。使用 `git status -sb` 和 `git log --reverse --oneline 935baf8..HEAD` 核对工作区与提交。将最后一条记录的提交与 HEAD 对照，交付时本地工作区干净。

## 13. 保留的技术债

多屏脏事件仍可能重算全部输出，损伤区使用单一外接矩形。字形缓存按条数限制，部分文字宽度用估算值。Nix 缺少逐字段 Schema。私有数据尽力清零，已交给合成器的缓冲与第三方库副本不受 SES 完全控制。详见[审查边界](REVIEW.md)。

## 14. M6 与 M7

M6 先在单独的登录环境验证可信锁屏器、认证代理、输入法、实际热插拔和唤醒。按模块移交独占服务，保留回退入口。M7 再以相同电源、字体、输出和功能组合分别测量最小栏与完整桌面的启动、唤醒、内存、交互和多屏重绘。旧性能数据仅供追溯。
