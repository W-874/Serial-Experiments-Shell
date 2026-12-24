# Network and Bluetooth

[简体中文](radios.zh-CN.md) · [Manual](../README.md) · [Modules](README.md) · [Audio output](audio.md) · [Privacy](../security.md)

Click the network or Bluetooth icon, or use `ses toggle network` and `ses toggle bluetooth`. Use Tab or Up and Down to choose a row, Enter to open it and Esc to go back.

To turn a radio off, right-click its bar icon or select the heading and confirm. This disconnects devices using that radio. When it's off, use the enable row. Read-only mode lets you look without making changes.

## Who asks for a password or pairing code?

Saved networks and paired devices often work with the defaults. For a new connection choose who handles prompts. An *agent* is the program that asks for a password or confirms a pairing code on behalf of the system service.

- To use an agent already running on your desktop, set `externalAgents = true` under `[services]`. Leave the corresponding SES agent off. SES won't start another program for you.
- To have SES ask while the panel is open, enable the relevant option below. All three switches default to `false`.

```toml
version = 2
modules.network.agent = true
modules.bluetooth.agent = true
services.externalAgents = false
```

SES handles only the device or network you selected. It needs logind to confirm that your session is active and unlocked. Enter secrets in the masked field, never in a command or TOML file. Backspace corrects a mistake and Enter submits. Esc rejects the prompt. Closing the panel, losing keyboard focus or waiting up to 60 seconds cancels a pending prompt. An operation already sent to the service can still finish. Look at the current state before trying again.

## Network

![Two Wi-Fi networks named Studio with different security settings](../../assets/screenshots/network.png)

The bar follows the main physical connection. A USB Ethernet adapter can show a wired icon even when Wi-Fi is off. The Wi-Fi percentage indicates signal strength. A working local network may still need a portal login or have limited internet access. SES uses NetworkManager’s connectivity assessment.

Run `ses open network` and select the active wired link or Wi-Fi network for details. Depending on the connection, you can see its name, interface, speed, IP address, gateway and DNS servers. Wi-Fi lists show the connected network first, then saved networks in range, then other networks by signal strength. Check the security type if two names match. Click refresh to scan.

### Join a network

Choose the network, check the security type and confirm. A new connection lasts until you disconnect. SES uses NetworkManager's `AddAndActivateConnection2` with volatile storage and autoconnect off. Even a new open or OWE network needs an agent option enabled. For persistent or enterprise profiles, use NetworkManager's own tools.

The temporary `SecretAgent` accepts WPA-PSK passwords of 8–63 printable ASCII characters or 64 hexadecimal digits. SAE accepts 1–256 UTF-8 bytes without control characters.

### Manage a saved network

Click or right-click a saved network to open its details. Changing autoconnect updates the saved profile. Disconnecting preserves it. **Forget** removes an inactive profile and its saved credentials.

If edits are unavailable, look for duplicate profiles or a read-only profile. SES needs one matching, writable profile with a version number. NetworkManager also checks `org.freedesktop.NetworkManager.settings.modify.own` or `org.freedesktop.NetworkManager.settings.modify.system` as appropriate.

## Bluetooth

![Connected keyboard and headphones with battery readings](../../assets/screenshots/bluetooth.png)

With no Bluetooth adapter, SES hides its button. If the adapter is powered off, the button remains available to turn it on. Put your device in pairing mode and click refresh in `ses open bluetooth`. Discovery runs for 12 seconds. Opening a row stops the scan. Choose pair to begin pairing.

Select pair only or, if offered, pair and connect. SES's temporary BlueZ `Agent1` can display or request a PIN or passkey, ask you to compare numbers or authorize a service. A PIN takes 1–16 ASCII letters or digits, a passkey 1–6 digits. Confirm a comparison only if the numbers match. SES never asks to be the system's default agent.

Connecting and disconnecting a paired device each require confirmation. **Trust** is a separate choice that persists for future connections. Removing a disconnected device deletes the pairing.

`仅链路` means the link exists but services may still be starting. Wait for service discovery (`ServicesResolved`). If pairing succeeded but the service didn't connect, try connecting from the device details. For a headset, also check the [selected audio output](audio.md).

## Read status from a script

These commands work in sh, Bash, zsh and fish. Replace `get` with `subscribe` to follow changes.

```sh
ses get network --json
ses get bluetooth --json
```

- **NetworkManager** (`org.freedesktop.NetworkManager`) reports the primary link in `primary` and internet access in `connectivity`. `available` and `connected` refer specifically to Wi-Fi. Check `wired` and `vpn` separately. An Ethernet connection with `connectivity = "portal"` requires a login. `unknown` means the service cannot tell yet. If Wi-Fi won’t turn on, check hardware blocks and global networking.
- **BlueZ** (`org.bluez`) supplies `Adapter1`, `Device1` and, where supported, `Battery1`. SES prefers a powered adapter and keeps it while attached and observed. `unsupported` means there is no adapter.
- Both services use the system bus. `unavailable` can mean the service is absent or inaccessible. Local policy still applies to each operation. The [IPC topics](../integration/ipc.md) report flags and counts, which can grow when a panel opens. They omit names, addresses and secrets and have no connection or pairing commands. Each module switch disables its panel and topic.
