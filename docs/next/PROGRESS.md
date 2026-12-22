# SES M3.5 至 M5 开发记录

本地分支 `codex/ses-reliability-compositor-themes`，从已推送的 `935baf8` 开始。原分支和历史证据保留。此次仅做本地提交。设计依据为 [DESIGN.md](../../DESIGN.md)，前序参考 [M2/M3 交接](../phase2/PROGRESS.md)、[验收](../phase2/VALIDATION.md)及[未验证范围](../phase2/KNOWN_ISSUES.md)。仓库未提供 AGENTS.md。

## 范围与顺序

1. M3.5 进行中。将设备快照和能力作为唯一 UI 契约，保留独立的模拟执行器。补齐真实 Wi-Fi 断开，统一模块门控及快捷键、查询、面板行为。核对配置重载、总线、托盘、剪贴板与渲染生命周期。使用合成设备、私有总线、私有 Wayland 与固定字体测试。
2. M4 待接入。让事件循环只消费合成器适配器。区分自动、通用、niri 和模拟。集中模块元数据，梳理代码、测试和文档入口。
3. M5 待接入。先核查 DMS 源码与许可，再实现静态配色、导出和 Nix 组合。核对日用需求、做全局复审、独立恢复 Git bundle。

## 起点核实

- [State](../../src/backend/mod.rs) 原先以可选 System 区分后端。电池、通知、播放器各有重复副本。菜单中模拟设备在 [menus](../../src/ui/menus.rs)，真实设备在 [services](../../src/ui/services.rs)。仅模拟路径执行 Disconnect。
- 原先通知默认配置和实际名称申请条件不同，功耗模式嵌套显示和独立调用也有不同默认值。保留通知服务显式启用的安全边界。
- 主循环直接存储 niri，封面在配置存在时触发重建。服务设置整体比较、剪贴板退出与托盘总线过滤将分别验证。
- 现有设备与协议覆盖不等于已验证真实硬件写入。使用隔离测试，不读登录桌面的剪贴板，不申请其独占服务，不更改用户配置。长期性能与对照测试继续暂停。

## 验证与继续

当前记录只描述源码审查。各阶段结果在实测后更新。开发环境使用 `nix develop .#test`，项目命令见[原验收入口](../phase2/VALIDATION.md)。编译缓存、日志、工作树和候选图片放在 Git 忽略目录。以 `git status -sb` 及 `git log --oneline 935baf8..HEAD` 确认最新进度。

### M3.5 网络

主动断开使用 NetworkManager 的 [DeactivateConnection](https://networkmanager.dev/docs/api/latest/gdbus-org.freedesktop.NetworkManager.html) 指定单个已激活的 Wi-Fi 连接。进入确认页、确认提交与服务执行前均核对目标。重新读取对象后验证唯一所有者、设备、接入点、活动路径、配置与 UUID。不会调用影响整块网卡自动连接策略的 [Device.Disconnect](https://networkmanager.dev/docs/api/latest/gdbus-org.freedesktop.NetworkManager.Device.html)。网络管理器仍可按既有策略重新连接。身份不完整或配置有歧义时不提供误导性的操作。操作收到回复和实际断开事件才报告成功。

通过 8 项网络单元用例、8 项服务 UI 合约用例和私有 `disconnect`、`network_details`、`radios`。原歧义用例曾预期后端在提交后报过期，现同时断言无连接按钮、伪造动作被拒、无请求且操作状态不变。另保留已提交操作遇到旧身份时的拒绝检查。

### M3.5 状态和面板

- [领域模型](../../src/backend/model.rs) 直接持有按提供者拆分的快照。移除可选 System、重复的通知和电池副本以及从 System 向旧 State 的同步。模拟和真实设备都经 [services](../../src/ui/services.rs)、[hub](../../src/ui/hub.rs)、同一命令确认与脱敏查询路径。模拟凭据仅计算字符数，模拟器不能调用宿主设备。
- [面板对照测试](../../tests/services.rs) 将相同观测分别送入模拟和录制适配器，比较场景、文字、控件范围和动作。另覆盖发现中、断线、权限不足、错误、不支持。旧交互测试已改走设备详情、确认、取消、失效表单、密码长度验证与显式断开。
- 通知与功耗模式均显式启用。演示场景显式展示通知和电源模式，尊重用户的禁用值。默认守护进程及模拟守护进程不会自行开启这两项。音频有多个输入时显示路由选项，单输入仍有独立麦克风面板。电池行打开详情，模式保留在一级。已保存和已配对状态在设备详情显示。
- 首轮对比发现直接采用原生菜单会改变音频和电池几何。按 DESIGN.md 恢复一级尺寸，保留详细状态与控制。固定字体的离屏逐像素测试已通过，未替换原 PNG。完整 Wayland 验证与集成检查待后续一起复核。
