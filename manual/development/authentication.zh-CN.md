# 认证组件的安全边界

[English](authentication.md) · [事件处理](architecture.zh-CN.md)

主程序管理顶栏、桌面服务和两个会话套接字。认证组件仅复用场景、字体、配色、图片解码和配置解析。列表扩展协议、桌面 IPC 和主题导出都不接触认证事务。隐藏输入只把掩码交给排版器。

锁屏依赖合成器执行 ext-session-lock-v1。先为各输出提交不透明底色，再等合成器确认锁定。niri 可以等待锁屏表面就绪。拒绝、撤销和连接中断都按失败处理。普通全屏窗口无法提供同等隔离。已锁定后客户端崩溃时，合成器应继续遮挡桌面，必要时通过独立控制台恢复。

每次解锁使用独立的非特权 PAM 工作进程，服务名固定，身份来自真实 UID。仅接受当前事务的成功结果。遵守认证延时和账户策略。信任系统内核、合成器、系统库、NSS、PAM 配置和会话账户的完整性。无法抵御同一用户注入代码、恶意 PAM 模块或特权进程读取内存。没有信号解锁、宽限期或测试口令。

登录界面运行在 Cage 中，通过 greetd_ipc 响应服务端实际发出的多轮问题。greetd 0.10.3 会把参数拼成 shell 命令，必须逐个引用可信参数。用户输入不能参与构造命令。只有 StartSession 返回成功才保存偏好并退出，交还显示设备。这时无法确认用户桌面最终启动成功。记忆文件没有授权效力。系统管理员通过 NixOS 管理 PAM、greetd 和登录背景，Home Manager 只负责用户设置。登录前不读取私人壁纸。

[英文设计记录](authentication.md)列出协议、上游源码和替代方案。用隔离服务验证协议，单独记录虚拟机与硬件结果。

## 复审记录与复测

结合[锁屏调度](../../crates/lock/src/main.rs)、[PAM 接口](../../crates/lock/src/pam.c)、[显示事件循环](../../crates/auth-ui/src/desktop.rs)、[事务通道](../../crates/auth-ui/src/conversation.rs)、[登录协议](../../crates/greeter/src/protocol.rs)和[会话策略](../../crates/greeter/src/settings.rs)复核。唯一的正常解锁调用要求合成器已确认锁定，且当前 PAM 事务成功。工作进程须完成认证、账户策略检查、最终用户名核对和 pam_end，发送完成记录并以零状态退出。桌面 IPC 无权解锁。

每次尝试有独立通道和取消标记。工作进程退出前保持占用，旧结果不能进入新会话。遇到新的可见提问会丢弃此前隐藏的预输入。超时按包含睡眠时间的时钟计算。发送 StartSession 前由界面确认事务仍有效，交接后回复不明不会自动重发。登录套接字须由 root 服务监听。输入上限为 480 字节 UTF-8。程序清理自己持有的输入及序列化响应并禁用核心转储，无法保证键盘栈、内核和 PAM 模块内部的所有副本都已擦除。

背景缓存只在内存中保留四项，处理完成后一次替换。中间图最长边 768 像素，源图限制为 32 MiB、单边 8192、总像素 20 × 1024²。每个方向三次滑动窗口均值近似高斯模糊，对应方差 r(r+1)。

复审修正了重复配置后丢失时钟画面、取消操作与旧结果之间的竞争，以及 Nix store 特殊目录权限判断。专用 PAM 服务必须存在。只有 StartSession 成功才能保存偏好。登录壁纸由管理员指定，不会自动导出用户图片。

在检出目录执行[复测命令](authentication.md#review-and-reproduction)。离屏回归测试只使用生成的场景，不接受真实凭据。[NixOS 虚拟机测试](../../nix/auth-test.nix)需要可用 KVM 的 x86-64 Linux 构建机，覆盖真实 greetd、Cage、失败重试、会话退出、记住账户、切换、锁屏认证、超时和客户端崩溃。[隔离 Wayland 测试](../../scripts/test-auth.py)覆盖不支持锁定、断连、拒绝、缩放、输出变化和崩溃。不要在日常会话中做认证实验。

```sh
nix develop .#test
cargo build --locked -p ses-lock -p ses-greeter
cargo test --locked -p ses-auth-ui -p ses-lock -p ses-greeter
bash scripts/with-test-fonts.sh python3 scripts/test-auth.py --bin target/debug --shots renders/entry-live
SES_AUTH_SHOTS=renders/entry bash scripts/with-test-fonts.sh cargo test --release --locked -p ses-auth-ui --test appearance -- --ignored --nocapture
diff -qr assets/screenshots/auth renders/entry
nix build --no-link --print-out-paths .#authTests.x86_64-linux
```

## 测量结果与发布条件

2026 年 12 月 24 日在 x86-64 发行构建上采样，使用 CPU 绘制。虚拟机分辨率 1280 × 800，使用纯色背景。空闲时没有认证工作进程。

| 组件 | RSS（KiB） | PSS（KiB） | 线程 | 文件描述符 |
| --- | ---: | ---: | ---: | ---: |
| 锁屏 | 20780 | 14068 | 2 | 9 |
| 登录页 | 16568 | 12057 | 2 | 10 |

从创建进程到收到 READY=1，临时 Sway 为 10.2 毫秒，嵌套 niri 为 88.9 毫秒。Sway 从单屏 1366 × 768 接入另一块 1920 × 1080、1.25 倍缩放的屏幕后，RSS 从 12256 增至 24460 KiB。两次静置 2 秒都未观察到进程 CPU 计时增加，采样不跨分钟。960 × 540 的生成图片首次解码和模糊耗时 43.45 毫秒，进程内缓存命中 100 次平均 0.79 微秒。另一次虚拟机测试从注入 Tab 到截图出现变化耗时不超过 53.9 毫秒，包含驱动与 PNG 编码。这些数据只代表本次测试环境。

正式部署前还要验证物理机休眠与唤醒、多因素策略、键盘布局和显卡热插拔。没有 X201、X230、X280 实测。虚拟机登录目标是 Sway，Cage 到 niri 的实机交接和 ARM 构建仍待验证。部署前先看[恢复方法](../integration/authentication.zh-CN.md)。
