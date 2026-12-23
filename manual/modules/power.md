# Battery, power profiles and brightness

[简体中文](./power.zh-CN.md) · [Modules](./README.md) · [Configuration](../configuration/README.md) · [CLI and IPC](../integration/cli.md)

Battery and brightness are enabled on the right by default. Power profiles are off by default. The separate `power` panel handles session actions.

For a laptop, keep the two readings and add profile selection. This replaces the right side of the bar.

```toml
[bar]
right = ["brightness", "battery"]

[modules]
power-profiles = true
```

For a compact bar, hide the backlight percentage and show brightness changes on the OSD. This example moves both entries into the control center on one output. Replace `HDMI-A-1` with a name from `ses stats`. Output rules change placement only. The controls still address the same hardware.

```toml
[bar]
right = ["brightness", "battery", "control-center"]
iconOnly = ["brightness"]

[modules]
battery = true
brightness = true
power-profiles = true
osd = true

[outputs."HDMI-A-1"]
right = ["control-center"]
```

With the daemon running, inspect each service independently. Use `ses subscribe battery --json` to follow changes. Each topic also accepts `subscribe`. In panels use Tab or Up/Down to focus a row, Enter to activate and Esc to go back or close. Bind panel and key commands in the compositor. `--read-only` on the daemon blocks changes.

```sh
ses get battery --json
ses get power-profiles --json
ses get brightness --json
```

## Battery

Click the battery or run `ses open battery`, then select the charge row. The details can include external power, time to full or empty, health and the number of system batteries. A bolt indicates external power even when charging has stopped. On battery, UPower's low, critical and action levels trigger the `danger` color. With no usable warning level, the threshold is 20% or less.

- SES needs read access to `org.freedesktop.UPower` on the system bus. It reads composite charge from `DisplayDevice`. Health uses a single battery's valid nonzero `Capacity` or the ratio of total full to design energy when all batteries report both. Missing estimates are omitted.
- SES combines bursts of device and property signals over 60 ms. It has no battery write command. IPC reports readings without device identifiers.
- If `get` returns `unsupported`, UPower found no present system battery. SES hides the bar entry. For `unavailable`, check the system bus and UPower, then repeat the query. Set `modules.battery = false` to stop requesting battery data.

## Power profiles

With `modules.power-profiles = true`, use `ses open power-profiles` even on a machine without a battery. When the service is ready, the same choices appear in the battery panel. There is no separate bar entry. Click a mode or select it with Enter to request it immediately. Check the marked row or the `active` field in the query result.

- The system bus service `org.freedesktop.UPower.PowerProfiles` or its legacy name `net.hadess.PowerProfiles` must advertise at least one of `power-saver`, `balanced` and `performance`. Only advertised modes appear. SES reports `unsupported` for an empty list of recognized modes and `unavailable` for a missing service.
- System policy must allow setting `ActiveProfile`. SES writes once, reads back the result and follows property changes. It never holds a profile. IPC exposes `active`, `count` and `degraded`, omitting applications and hold reasons. There is no key command to set a mode.
- If performance is limited, check `degraded` and the provider's restrictions. If selection fails, check read-only mode and authorization, then reopen the panel to see current choices.

## Brightness

Click the sun or run `ses open brightness`. Click or drag the slider. Scroll over the bar icon or slider, or press Left/Right on the focused slider, for two percentage points per step. Bind `ses key brightness-up` and `ses key brightness-down` for five-point steps. Native requests are limited to 5–100% and rounded to hardware units.

- Reads need access to `/sys/class/backlight`. SES picks one valid device, preferring `raw`, then `platform`, then `firmware`. The displayed percentage uses `actual_brightness` when valid, otherwise `brightness`. Kernel events and file watches trigger updates. SES combines queued slider changes.
- Writes go through logind's `org.freedesktop.login1.Session.SetBrightness` on the system bus. If the reading works but adjustment fails, check `writable`, read-only mode and session authorization. A detected logind service can still refuse the request. Leave sysfs permissions intact. IPC omits the device path.
- Without a backlight, SES reports `unsupported` and shows a dim icon without a percentage. External monitor DDC/CI control is unavailable. Use `modules.brightness = false` to hide this control. Night light is a mock feature.
