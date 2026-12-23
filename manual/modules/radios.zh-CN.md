# 网络与蓝牙

[English](radios.md) · [手册首页](../README.zh-CN.md) · [模块索引](README.zh-CN.md) · [音频输出](audio.zh-CN.md) · [隐私](../security.zh-CN.md)

点击顶栏右侧的 Wi-Fi 或蓝牙图标，或运行 `ses toggle network` 和 `ses toggle bluetooth`。用 Tab 或上下键选择一行，按 Enter 打开，按 Esc 返回。

要关闭 Wi-Fi 或蓝牙，右键点击顶栏图标，或选择面板标题再确认。关闭后，相关连接会断开。重新开启时选择面板里的启用项。只读模式下可以查看状态，不能修改。

## 由谁询问密码和配对码

已保存的网络和已配对设备通常可以直接使用。建立新连接时，需要选择由谁弹出提示。代替系统服务询问密码或确认配对码的程序称为代理。

- 要使用桌面上已有的代理，在 `[services]` 下设 `externalAgents = true`，并让 SES 对应的代理保持关闭。已有的代理需要自行运行。
- 想在 SES 面板中处理提示，可以按需开启下面的选项。三个开关的默认值都是 `false`。

```toml
modules.network.agent = true
modules.bluetooth.agent = true
services.externalAgents = false
```

SES 只处理当前选中的设备或网络，并通过 logind 判断会话是否处于前台且已解锁。密码填在遮蔽输入内容的输入框里，不要写进命令或 TOML。按 Backspace 修改，Enter 提交，Esc 拒绝。关闭面板、失去键盘焦点或等待超时都会取消提示，最长等待 60 秒。已经发给系统服务的操作仍有可能完成，重试前可以先看看连接状态。

## 网络

![两个同名的 Studio 网络，加密方式不同](../../assets/screenshots/network.png)

`ses open network` 列出可见的 Wi-Fi 网络和已保存的连接。顶栏百分比表示信号强度。面板里还可以查看可用的 IP、网关和 DNS 信息。打开面板时沿用已有列表，点击刷新才会重新扫描。

### 连接新网络

选中网络，核对加密方式后确认连接。新建的连接只保留到断开为止。SES 调用 NetworkManager 的 `AddAndActivateConnection2`，使用临时存储并关闭自动连接。即使是新的开放网络或 OWE 网络，也要启用一项代理选项。需要保存连接或配置企业网络时，使用 NetworkManager 自带的工具。

临时 `SecretAgent` 接受的 WPA-PSK 密码为 8–63 个可打印 ASCII 字符或 64 位十六进制数字。SAE 密码可以是 1–256 字节的 UTF-8 文本，不能包含控制字符。

### 管理已保存的网络

左键或右键点击已保存的网络可以查看详情。修改自动连接开关会写入原配置。断开连接会保留配置。**忘记网络**会删除未在使用的配置和其中保存的凭据。

不能编辑时，可以看看同一网络是否有重复配置，或配置是否只读。SES 需要唯一匹配、可写且带版本号的配置。NetworkManager 还会根据配置归属检查 `org.freedesktop.NetworkManager.settings.modify.own` 或 `org.freedesktop.NetworkManager.settings.modify.system` 权限。

## 蓝牙

![已连接的键盘和耳机旁显示了电量](../../assets/screenshots/bluetooth.png)

让设备进入配对模式，运行 `ses open bluetooth` 并点击刷新。搜索持续 12 秒。打开设备详情会停止 SES 发起的搜索，选择配对后才会开始配对。

可以只配对，也可以在设备支持时选择配对并连接。SES 临时注册的 BlueZ `Agent1` 可以显示或询问 PIN 码、数字密钥，请你比对两边的数字或允许访问服务。PIN 码为 1–16 个 ASCII 字母或数字，数字密钥为 1–6 位数字。两边显示的数字一致时再确认。SES 不会申请成为系统默认代理。

连接和断开已配对的设备都需要确认。**信任**是单独的选择，对以后的连接也有效。移除已断开的设备会删除配对信息。

`仅链路` 表示蓝牙链路已建立，设备服务可能还在启动。可以稍等服务发现完成（`ServicesResolved`）。配对成功但服务连接失败时，在设备详情里重新连接即可。耳机没有声音时，再看看[音频输出](audio.zh-CN.md)选中了哪台设备。

## 用脚本读取状态

以下命令适用于 sh、Bash、zsh 和 fish。把 `get` 换成 `subscribe` 可以跟踪变化。

```sh
ses get network --json
ses get bluetooth --json
```

- **NetworkManager**（`org.freedesktop.NetworkManager`）提供受管理的 Wi-Fi 适配器。SES 选择一个，优先用活跃的适配器。`available` 表示有无可用适配器，`connected` 表示 Wi-Fi 是否连接，`online` 反映 NetworkManager 的全局状态。有线连接和 VPN 只能查看状态。无法开启 Wi-Fi 时，可以检查硬件开关和全局网络开关。
- **BlueZ**（`org.bluez`）提供 `Adapter1`、`Device1` 和可选的 `Battery1`。SES 优先选已开启的适配器，在它仍接入且 SES 仍在监听时沿用这个选择。`unsupported` 表示没有适配器。
- 两项服务都使用系统总线。`unavailable` 可能表示服务没有运行或无法访问。每项操作还受系统权限限制。[IPC 订阅主题](../integration/ipc.zh-CN.md)只返回状态和数量，打开面板后数量可能增加。返回内容省略了名称、地址和密钥，也没有直接连接或配对的命令。关闭相应模块会同时关闭面板和订阅主题。
