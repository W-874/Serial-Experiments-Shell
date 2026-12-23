# 网络与蓝牙

[English](./radios.md) · [模块](./README.zh-CN.md) · [配置](../configuration/README.zh-CN.md) · [CLI 与 IPC](../integration/cli.zh-CN.md)

`modules.network` 和 `modules.bluetooth` 默认都开启，图标显示在顶栏右侧。两者都需要访问系统 D-Bus。初次试用时，以下配置可以保留这两个图标，并禁止 SES 通过原生后端执行修改。

```toml
[bar]
right = ["bluetooth", "network"]

[services]
readOnly = true
```

若要允许修改并使用 SES 的临时认证提示，可以把 Wi-Fi 放在顶栏，将蓝牙固定在控制中心。三个代理选项默认为 `false`。可按需启用 `services.networkAgent` 处理 Wi-Fi 认证，或启用 `services.bluetoothAgent` 处理蓝牙认证。

```toml
[bar]
right = ["network", "control-center"]
iconOnly = ["network"]

[controlCenter]
pinned = ["bluetooth"]

[services]
networkAgent = true
bluetoothAgent = true
externalAgents = false
```

## 访问与认证提示

- 点击顶栏图标打开面板。也可在合成器中绑定 `ses toggle network` 或 `ses toggle bluetooth`。用 Tab 或上下键移动焦点，Enter 执行，Esc 返回。允许修改时，右键点击顶栏图标或选择面板标题即可打开开关确认页。若已关闭，选择“点击开启”一行。**关闭 Wi-Fi 或蓝牙会中断它的现有连接。**
- 使用已保存的 Wi-Fi 配置或连接已配对设备时，默认设置可能已满足要求。连接新网络或配对新设备时，启用对应的 SES 代理，或设 `services.externalAgents = true` 以允许使用已有代理。若想使用外部认证提示，请保持相应的 SES 代理关闭。这些选项无法授予系统权限，也不会启动外部代理。
- SES 的临时代理需要 logind 确认会话处于前台且未锁定，只处理你为本次操作选定的目标。输入凭据前先核对目标。在掩码输入框中键入内容，按 Backspace 修改，按 Enter 提交。按 Esc 拒绝请求。失去键盘焦点或关闭面板会取消待处理的 SES 提示。每个提示最多等待 60 秒。
- 取消操作可以停止等待，已发给服务的请求仍可能完成。重试前请先核对当前状态。不要把凭据放入 TOML 或命令。截图时请遮盖网络名、IP 地址、设备名和配对码。

```sh
ses get network --json
ses get bluetooth --json
```

将 `get` 换成 `subscribe` 可持续观察变化。IPC 提供状态标志和计数，省略名称、地址和凭据。计数取决于当前视图，打开面板后可能增加。IPC 没有直接切换无线开关、配对或连接的命令。将任一模块开关设为 `false` 即可禁用对应的面板和主题。

## 网络

运行 `ses open network`。SES 使用 `org.freedesktop.NetworkManager`，从其管理的 Wi-Fi 网卡中选择一块，优先选择已连接的网卡。顶栏百分比表示信号强度。`connected` 表示当前是否有已连接的 Wi-Fi 接入点，`online` 取自 NetworkManager 的全局状态。有线网络和 VPN 只显示状态。

1. 顶栏通过 D-Bus 信号跟踪当前连接。打开面板后，还能看到可见网络、已保存配置的匹配结果，以及可用的 IP、网关和 DNS 信息。点击刷新可请求扫描。单独打开面板不会发起扫描。
2. 选中网络查看信号与安全状态，再确认连接。新配置通过 `AddAndActivateConnection2` 创建，采用临时存储，关闭自动连接，断开后失效。即使是新的开放网络或 OWE 网络，SES 也要求启用一个认证代理选项。临时 `SecretAgent` 负责新配置的个人网络 WPA-PSK 或 SAE 密码。企业网络或需要长期保存的配置请在 NetworkManager 中设置。
3. 点击或右键点击已保存网络所在行。切换自动连接会更新保存的配置。确认断开会保留配置。**忘记网络**会删除未使用的配置和已保存的凭据。编辑时，配置必须能唯一确定、允许写入且带版本号，还需具备 NetworkManager 对应的 `org.freedesktop.NetworkManager.settings.modify.own` 或 `org.freedesktop.NetworkManager.settings.modify.system` 权限。

遇到 `unavailable` 时，检查 NetworkManager 和系统总线。若 `available = false`，检查 NetworkManager 是否管理着 Wi-Fi 网卡。无法开启时，检查硬件禁用状态和全局网络开关。若某行不可用，检查重复配置、认证方式和权限。若 SES 提示 WPA-PSK 格式不正确，请检查是否为 8–63 个可打印的 ASCII 字符或 64 位十六进制数。SAE 接受 1–256 字节的 UTF-8 文本，不能含控制字符。修改配置后重新打开面板，核对 `connected`。

## 蓝牙

运行 `ses open bluetooth`。SES 使用 BlueZ（`org.bluez`），监听 `Adapter1`、`Device1` 和可选的 `Battery1` 信号。首次选择时优先使用已开启的适配器。在持续观察期间，只要该适配器仍在，就会沿用它。

1. 让设备进入配对模式。点击刷新将启动持续 12 秒的设备发现。扫描期间打开设备行会停止 SES 自己的扫描并显示详情。单独打开设备行不会发起配对。
2. 选择仅配对，或在提供相应选项时选择配对并连接。临时 `Agent1` 可请求输入或显示 PIN 码、配对数字，也可要求核对数字或授权服务。输入 PIN 码时可使用 1–16 个 ASCII 字母或数字，配对数字则为 1–6 位。两端数字一致时才确认。SES 不会申请成为默认代理。
3. 对已配对的设备，可确认连接或断开。**信任设备**需要单独确认，它会持续影响今后的连接。移除没有活动链路的设备会删除配对记录，下次使用前需重新配对。各项操作都需要系统策略允许。

遇到 `unavailable` 时，检查 BlueZ 和系统总线。`unsupported` 表示没有适配器。配对失败时，检查设备是否仍可被发现，以及认证代理是否可用。设备可能先建立链路（`仅链路`），随后服务才就绪。等待 `ServicesResolved`，再核对 `connected`。若配对成功但服务连接失败，可在设备详情中尝试连接服务。耳机或音箱已连接却没有声音时，检查选中的[音频输出](./audio.zh-CN.md)。
