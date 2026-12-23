# Network and Bluetooth

[简体中文](./radios.zh-CN.md) · [Modules](./README.md) · [Configuration](../configuration/README.md) · [CLI and IPC](../integration/cli.md)

`modules.network` and `modules.bluetooth` default to on, with both icons on the right. Both need access to the system D-Bus. For a first look, this configuration keeps the two icons and disables native changes across SES.

```toml
[bar]
right = ["bluetooth", "network"]

[services]
readOnly = true
```

For a writable setup using temporary SES prompts, put Wi-Fi on the bar and pin Bluetooth in the control center. The three agent options default to `false`. Enable `services.networkAgent` for Wi-Fi prompts and `services.bluetoothAgent` for Bluetooth prompts as needed.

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

## Access and prompts

- Click a bar icon to open its panel. Bind `ses toggle network` or `ses toggle bluetooth` in the compositor. Use Tab or Up/Down to move, Enter to activate and Esc to go back. In writable mode, right-click a bar icon or select the panel heading to open a power confirmation. If off, use the enable row. **Turning off a radio interrupts its connections.**
- Existing Wi-Fi profiles and paired devices may work with the defaults. For new networks or pairing, enable the corresponding SES agent or set `services.externalAgents = true` to allow use of an existing agent. Leave the corresponding SES agent off for external prompts. These flags cannot grant system permissions or start an external agent.
- Temporary SES agents require a foreground, unlocked session verified by logind. They handle the selected target during an explicit operation. Check the target before entering a secret. Type into the masked field, use Backspace to correct it and Enter to submit. Esc rejects the prompt. Losing keyboard focus or closing the panel cancels a pending SES prompt. The prompt timeout is at most 60 seconds.
- Cancel can stop waiting while an action already sent to the service still completes. Check the new state before retrying. Never put credentials in TOML or commands. Hide network names, IP addresses, device names and pairing codes in screenshots.

```sh
ses get network --json
ses get bluetooth --json
```

Replace `get` with `subscribe` to follow changes. IPC reports flags and counts, omitting names, addresses and secrets. Counts reflect the current view and can increase when a panel opens. IPC offers no direct radio, pairing or connection commands. Set either module flag to `false` to disable its panel and topic.

## Network

Run `ses open network`. SES uses `org.freedesktop.NetworkManager`, selecting one managed Wi-Fi adapter and preferring an active one. The bar percentage is signal strength. `connected` reports a current Wi-Fi access point, while `online` follows NetworkManager's global state. Wired and VPN connections are status indicators only.

1. The bar follows the current connection through D-Bus signals. Opening the panel adds visible networks, saved profile matching and available IP, gateway and DNS details. Click refresh to request a scan. Opening the panel alone does not scan.
2. Select a network to check signal and security, then confirm connection. New profiles use `AddAndActivateConnection2` with volatile storage and autoconnect disabled. They last until disconnection. SES requires an agent option even for new open or OWE networks. Its temporary `SecretAgent` handles personal WPA-PSK and SAE passwords for the new profile. Configure enterprise or persistent profiles in NetworkManager.
3. For a saved network, click or right-click its row. Toggling autoconnect updates the saved profile. Confirming disconnect keeps it. **Forget** deletes an inactive profile and its saved credentials. Editing requires an unambiguous, writable and versioned profile plus NetworkManager's applicable `org.freedesktop.NetworkManager.settings.modify.own` or `org.freedesktop.NetworkManager.settings.modify.system` permission.

If the result is `unavailable`, check NetworkManager and the system bus. For `available = false`, check whether NetworkManager manages a Wi-Fi adapter. Check hardware blocks and global networking if enabling fails. For a disabled row, check duplicate profiles, authentication type and permissions. If the SES prompt rejects a WPA-PSK, use 8–63 printable ASCII characters or 64 hexadecimal digits. SAE accepts 1–256 UTF-8 bytes without control characters. Reopen the panel after any profile change and verify `connected`.

## Bluetooth

Run `ses open bluetooth`. SES uses BlueZ (`org.bluez`) and follows `Adapter1`, `Device1` and optional `Battery1` signals. It prefers a powered adapter initially and keeps that selection while attached and observed.

1. Put the device in pairing mode. Refresh starts a 12-second discovery session. Opening a row during discovery stops SES's own scan and shows details. Merely opening a row never pairs a device.
2. Choose pair only or, when offered, pair and connect. The temporary `Agent1` can ask for or display a PIN or passkey, ask you to compare numbers or request service authorization. Enter 1–16 ASCII letters or digits for a PIN and 1–6 digits for a passkey. Approve a comparison only when both numbers match. SES never requests the default agent role.
3. For paired devices, confirm connect or disconnect. **Trust** is a separate, persistent decision about future connections. Removing an unlinked device deletes the pairing and requires pairing again. System policy must permit each operation.

If the result is `unavailable`, check BlueZ and the system bus. `unsupported` indicates no adapter. For pairing failure, verify the device is still discoverable and an agent is available. A link alone (`仅链路`) can exist before services are ready. Wait for `ServicesResolved` and recheck `connected`. If pairing succeeded but service connection failed, try connecting services from the device details. For connected headphones or speakers, check the selected [audio output](./audio.md).
