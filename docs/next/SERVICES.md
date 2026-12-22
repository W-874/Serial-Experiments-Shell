# M3.5 原生服务的启动、重载和恢复

## 审查结论

以 `935baf8` 的源码为起点，复核了评审中涉及原生服务的三项问题。

| 评审项 | 原有行为 | 本次处理 |
| --- | --- | --- |
| P1-2 | 任一原生订阅都会让 `Driver::start` 获取系统总线，单开音频、媒体也会常驻 logind 监听 | `Pool` 仅按实际消费者提供连接，logind 监听随系统连接销毁 |
| P1-6 的服务部分 | 所有提供者都接收音量上限和代理选项，局部改动会让无关服务丢失订阅代次 | `Settings::for_provider` 只保留该提供者消费的设置，权限或设备身份变化时仍撤销旧操作 |
| P2-3 | 托盘订阅全总线的 `NameOwnerChanged`，队列溢出会导致 host 重注册 | watcher、host、应用都按名称精确匹配，注册表和图标更新各自使用有界队列并原地恢复 |

## 服务需求与连接

所有输出、面板和 IPC 订阅共用同一个需求集合。一个总线最多打开一条原生服务连接。下表按单独启用相应消费者计算，不包括合成器和其他库自己的连接。

| 活跃消费者 | 系统 D-Bus | 会话 D-Bus |
| --- | --- | --- |
| 仅时钟，且没有其他消费者 | 0 | 0 |
| 仅音频或麦克风 | 0 | 0 |
| 仅读背光，或没有可用背光设备 | 0 | 0 |
| 需要写入且存在背光设备 | 1 | 0 |
| 电池、电源模式、网络、蓝牙或会话操作 | 1 | 0 |
| 媒体、托盘或通知 | 0 | 1 |
| 两组总线服务均有消费者 | 1 | 1 |

只读模式下不申请托盘和通知服务名称。背光通过 sysfs 发现设备并监听热插拔。最后一个可写目标消失后，若没有其他系统服务需求便释放系统连接。总线断开时清空登录授权，按 1、2、4 秒等间隔退避，上限 60 秒。已有总线但服务尚未出现时，通过该名称的所有者变化恢复。

主题调整保留原有服务。修改音量上限仅撤销原音频订阅及尚未提交的旧音量请求。外部代理开关只影响可写的网络和蓝牙服务。通知参数、托盘显示上限和面板展开等可就地调整的配置保留原订阅。最后一个消费者离开后，服务线程和订阅一并退出。

## 休眠恢复

系统总线已连接时，SES 监听 logind 唯一所有者在管理器路径发出的 `PrepareForSleep(false)`。一旦所有者变化便撤销原授权，重新识别服务。恢复时旧设备的操作和快照失效，托盘和通知保留名称、注册及已排队的新快照。

存在原生消费者但没有可用 logind 时，Linux 后端使用一个 `CLOCK_REALTIME` 的非周期 timerfd，标记为 `ABSTIME | CANCEL_ON_SET`。它不会定期采样或设置唤醒机器的闹钟。Linux 恢复时会检查实时时钟相对单调时钟的偏移量，发生不连续变化时可通过该文件描述符收到取消事件。参见 [Linux 6.12 的 timerfd_resume 与偏移量检查](https://github.com/torvalds/linux/blob/v6.12/fs/timerfd.c#L90-L123) 和 [timerfd_create(2)](https://man7.org/linux/man-pages/man2/timerfd_create.2.html)。

SES 还会比较 `CLOCK_BOOTTIME` 与 `CLOCK_MONOTONIC` 的差值，排除普通校时。前后各取一次单调时钟以覆盖调度误差。logind 恢复后关闭备用描述符。若运行环境同时屏蔽 logind 和 timerfd，仍可使用原生服务，无法保证收到休眠恢复事件。该路径不做轮询重试。

## 播放器启动

[mpv-mpris 1.3](https://github.com/hoyon/mpv-mpris/blob/1.3/mpris.c#L410-L426) 读取解码器时长成功后才给出时长，同时[对外声明可定位](https://github.com/hoyon/mpv-mpris/blob/1.3/mpris.c#L702-L706)。两项可能不同步。SES 只在拥有控制能力、曲目标识和有效时长时提供进度拖动。遵循 [MPRIS Player 接口](https://specifications.freedesktop.org/mpris/latest/Player_Interface.html) 的 CanControl 和 CanSeek。

若首次快照声称支持定位，但曲目标识或时长仍缺失，[注册表](../../src/backend/native/media.rs)立即显示已有播放状态，复用该播放器的限频机制补读一次。之后依赖事件和用户操作，直播流也不会反复查询时长。[隔离用例](../../scripts/phase2/test_media.py)固定首个回复早于时长的顺序，同时覆盖长久缺少时长、明确禁止定位和播放器退出。借助私有总线上的真实 mpv 播放无声测试文件，音频输出为 null。

## 托盘事件

- 启动时先按 KDE 和 freedesktop 两个 watcher 名称安装匹配规则，再查找所有者。已有 watcher 时只注册 host，不排队抢占。
- 动态注册先校验名称，安装精确规则，再核对当前所有者和调用者。路径形式使用发送者的唯一名称。共享一个名称的多条注册共用一条规则，最后一条移除后注销。服务端的匹配条件在本地再次检查。
- 成员变化和图标属性队列各限 128 条，本地方法队列限 32 条。成员变化溢出时，外部 watcher 重新读取权威列表，本地 watcher 核对每个名称当前的所有者。属性队列溢出时按项合并读取。只有 watcher 身份失效等需要重新建连的情况才更换注册代次。

## 复核方法与边界

在项目测试环境执行以下命令。集成脚本通过临时 Sway、D-Bus 和 Pulse 进行验证。背光测试额外使用 bubblewrap 和只读的合成 sysfs。

```sh
nix develop --offline .#test -c cargo test --locked --lib backend::native
nix develop --offline .#test -c cargo test --locked --lib backend::native::audio::tests::private_pulse_server -- --ignored --exact
nix develop --offline .#test -c cargo build --locked --bin ses
nix develop --offline .#test -c bash scripts/with-test-fonts.sh python3 scripts/phase3/test_service_scope.py --binary target/debug/ses
nix develop --offline .#test -c bash scripts/with-test-fonts.sh python3 scripts/phase3/test_tray_scope.py --binary target/debug/ses
```

- `test_service_scope.py` 检查纯时钟线程、备用描述符数量及间隔、背光移除和恢复、双屏共享、服务配置差异、模拟 logind 恢复、私有系统总线退出和重启。通过 Pulse 客户端编号、D-Bus 名称和各服务的读取次数判断无关服务是否重启。
- `test_tray_scope.py` 挂起一次 host 注册回复并制造 160 次无关名称申请和释放。修复前 host 注册和列表读取各发生两次，修复后各一次。另行阻塞列表读取并交错发送成员和图标事件，验证只补读一次列表，保留 host。还覆盖重复注册、无效名称、别名丢失、唯一所有者退出、规则回收及私有会话总线重启后的重新注册。
- 本次分支通过 `cargo fmt --all --check`、`cargo clippy --locked --lib --tests -- -D warnings` 和原生后端 65 项常规单元测试。默认忽略的独立 Pulse 测试也已在私有服务器上单独通过。两项新脚本及原有的 `test_audio.py`、`test_keys.py`、`test_tray.py`、`test_notifications.py` 均通过。
- 未挂起真实机器，也未修改宿主时钟。备用路径已检查文件描述符和切换过程，内核实际唤醒事件仍需在可安全挂起的独立设备上复核。未运行长时间性能基准。
