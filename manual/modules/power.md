# Battery, power profiles and brightness

[简体中文](power.zh-CN.md) · [Manual](../README.md) · [Modules](README.md) · [Session menu](session.md) · [On-screen display](display.md)

SES hides the battery button when the computer has no battery and the sun button when there is no supported Linux backlight. If a backlight exists but access is restricted, check the device and your session permissions below. To disable brightness controls even on laptops, set `modules.brightness.enable = false` in your existing file.

On a laptop, put brightness and battery on the bar and the profile switcher in the control center.

```toml
version = 2
layout.right = ["brightness", "battery", "control-center"]
layout.control-center = ["power-profiles"]
modules.power-profiles.enable = true
```

![Battery details with the balanced power profile selected](../../assets/screenshots/battery.png)

## Battery

Click the battery, then select the charge row for details. `ses open battery` opens the same panel. Depending on the hardware, you'll see external power, estimated time to full or empty, battery health and the number of system batteries.

The bolt means external power is connected, even when charging has stopped. On battery, UPower's low, critical and action warnings use the danger color. Without a usable warning level, SES uses a threshold of 20% or less.

SES reads combined charge from UPower's `DisplayDevice` over the system bus. For one battery, health can come from a valid, nonzero `Capacity`. When all batteries report both full and design energy, SES can divide total full energy by total design energy. Missing estimates stay blank. Battery readings are read-only. Related changes arriving within 60 ms are grouped together.

`ses get battery --json` returns `unsupported` if UPower finds no present system battery. For `unavailable`, check access to `org.freedesktop.UPower` on the system bus. Setting `modules.battery.enable = false` stops battery requests.

## Power profiles

Power profiles work independently of the battery. On a desktop, use `layout.right = ["power-profiles"]` or `ses open power-profiles` with the module enabled. The battery panel can also show the modes. The `power` button opens the [session menu](session.md).

Click a mode or select it and press Enter to switch immediately. SES requests the change once, reads back the active profile and follows subsequent changes. It doesn't hold the profile or offer a key command to set one. Read-only mode and system policy can prevent changes.

The provider must publish `org.freedesktop.UPower.PowerProfiles` or the older `net.hadess.PowerProfiles` on the system bus. Only advertised modes among `power-saver`, `balanced` and `performance` appear. `ses get power-profiles --json` reports `active`, `count` and `degraded`. If performance is limited, check the provider's restrictions. A missing provider gives `unavailable`, and a list with no recognized modes gives `unsupported`.

## Brightness

Click the sun or use `ses open brightness`. Click or drag the slider. Scrolling over the bar icon or slider changes brightness by two percentage points, as do Left and Right on the focused slider. For [keyboard shortcuts](../integration/compositors.md), `ses key brightness-up` and `ses key brightness-down` use five-point steps. Requests are limited to 5–100% and rounded to the nearest hardware unit.

SES selects one valid device from `/sys/class/backlight`, preferring `raw`, then `platform`, then `firmware`. It reads `actual_brightness` when valid and otherwise uses `brightness`. Kernel events and file changes update the reading. A separate monitor connected by DDC/CI needs its own tool. Use the compositor or a color temperature utility for night light.

Adjustments go through logind's `org.freedesktop.login1.Session.SetBrightness`. Rapid slider movements can be combined. If you can see the value but can't change it, look at `writable` in `ses get brightness --json` and check session authorization. Even with a write path available, logind can refuse a request. You don't need to change sysfs permissions.

## A compact bar on the second monitor

This hides the percentage, enables the on-screen indicator and moves both controls into the control center on the second monitor. Replace `HDMI-A-1` with a name from `ses stats`. Both screens still control the same backlight.

```toml
version = 2
layout.right = ["brightness", "battery", "control-center"]
layout.iconOnly = ["brightness"]
modules.power-profiles.enable = true
modules.osd.enable = true
outputs.HDMI-A-1.layout.right = ["control-center"]
outputs.HDMI-A-1.layout.control-center = ["brightness", "battery", "power-profiles"]
```

For updates, replace `get` with `subscribe`, for example `ses subscribe battery --json`. The [topics](../integration/ipc.md) omit battery identifiers, backlight paths and the applications holding power profiles.
