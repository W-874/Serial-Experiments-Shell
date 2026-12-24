# 会话菜单与锁屏

[English](session.md) · [手册首页](../README.zh-CN.md) · [模块索引](README.zh-CN.md) · [电源模式](power.zh-CN.md) · [快捷键](../integration/compositors.zh-CN.md)

点击电源按钮或运行 `ses toggle session`。选中一项会先显示说明，确认后才发送请求。注销、重启或关机前记得保存工作，注销会直接结束当前登录会话。如果只想退出 SES，用 `ses quit`。

## 会话菜单

菜单由 `modules.power` 控制。`ses open power` 和 `ses open session` 打开同一个面板，IPC 返回的面板名为 `power`。

| 按钮 | 作用 | logind 方法 |
| --- | --- | --- |
| 锁定 | 请求锁定当前会话，需要开启 `modules.lock` 并有可用的锁屏程序 | `Session.Lock` |
| 睡眠 | 系统支持时挂起到内存 | `Manager.Suspend` |
| 休眠 | 系统支持时休眠，否则隐藏按钮 | `Manager.Hibernate` |
| 注销 | 结束本次登录会话 | `Session.Terminate` |
| 重启 | 重新启动计算机 | `Manager.Reboot` |
| 关机 | 关闭计算机 | `Manager.PowerOff` |

用 Tab 或方向键移动，Home 和 End 跳到首尾，按 Enter 或空格选择。没有选中项时，第一次按 Enter 会先移动焦点。进入确认页后需要重新选择。

确认之前，按 Esc 或点击返回箭头可以取消，也可以点击面板外部或运行 `ses close`。已经发送的操作无法通过关闭面板撤销。系统要求认证时，面板可以把键盘焦点交给认证窗口。

## 锁屏

[控制中心](panels.zh-CN.md)的挂锁、会话菜单中的锁定和 `ses open lock` 都会先询问是否锁屏。如果想直接在顶栏右侧放一把锁，在 `[layout]` 下写 `right = ["lock"]`。

**保留可用的锁屏程序和直接启动它的快捷键。** SES 通过 logind 请求锁屏，实际遮住屏幕和验证身份由独立的锁屏程序负责。只打开确认面板时，桌面仍可操作。

发送请求后，SES 最多等待三秒，查看 logind 的 `LockedHint` 是否变为已锁定。如果出现「未确认锁定，请检查会话锁屏器」，说明会话还没有确认锁屏。离开电脑前，先直接调用已有的锁屏程序，并检查它与 logind 的配合。即使收到已锁定的信号，SES 也无法判断每块屏幕是否都已遮住。

## 选择要保留的按钮

如果快捷键已经直接调用锁屏程序，可以只给会话菜单绑定 `ses toggle power`，去掉菜单中的锁屏项。下面的配置还会隐藏顶栏。

```toml
version = 2
layout.enable = false
modules.power.enable = true
modules.lock.enable = false
```

如果只想在控制中心保留锁屏按钮，可以关闭会话菜单，固定挂锁。`ses open lock` 仍然可用。关掉 `power` 也会停用 `session` 订阅主题。锁屏没有独立的订阅主题，也没有跳过确认的按键命令。

```toml
version = 2
layout.right = ["control-center"]
modules.power.enable = false
modules.lock.enable = true
layout.control-center = ["lock"]
```

## 有些操作不可用

只读模式会阻止会话操作，并停用单独的锁屏面板。其他情况下，SES 需要通过 `org.freedesktop.login1` 找到活跃且未锁定的会话。它调用 `GetSession("auto")`，读取 `Active` 和 `LockedHint`。睡眠、休眠、重启和关机分别要求 `CanSuspend`、`CanHibernate`、`CanReboot` 和 `CanPowerOff` 返回 `yes` 或 `challenge`。本机策略、其他应用的阻止请求或缺少认证代理仍可能让操作无法完成。

启用 `power` 后，可以在 sh、Bash、zsh 或 fish 中用以下命令查看可用操作。命令不会触发会话操作。按 Ctrl+C 停止订阅。

```sh
ses get session --json
ses subscribe session --json
```

打开面板或查询订阅主题时才会请求这些信息。只显示顶栏按钮不会一直订阅。`active`、`suspend`、`hibernate`、`reboot` 和 `shutdown` 表示当前会话和操作的可用性，都不能用来确认是否已经锁屏。

执行前，SES 会核对所选操作、服务归属、当前会话和权限是否发生变化。切换会话、请求超时或服务重启后，可以重新打开菜单，看看操作是否已经完成，再决定要不要重试。
