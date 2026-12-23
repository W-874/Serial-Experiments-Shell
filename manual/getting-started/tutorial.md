# Your first SES session

[简体中文](tutorial.zh-CN.md) · [Manual](../README.md) · [Installation](README.md) · [Migration](migration.md) · [Troubleshooting](troubleshooting.md)

Start with an empty file and finish with a working bar. The first six steps leave your login configuration alone. The optional full desktop takes over more roles and belongs in a separate test login.

Use **two terminals** in the same Wayland session. Enter the root of the [source tree](README.md) and set the same PATH in both. **A** runs `ses daemon` in the foreground. **B** sends it commands. Each daemon command starts a new trial. Wait for A's prompt to return before starting another one.

## 1. Start with no SES configuration

You can do this step without Wayland. In **A**, create a private directory inside the checkout. If `ses-trial` already exists, stop and use a fresh checkout so the tutorial cannot overwrite earlier work.

```sh
mkdir -m 700 ses-trial &&
  touch ses-trial/empty.toml &&
  ses check-config --config ses-trial/empty.toml &&
  ses render hub --config ses-trial/empty.toml --out ses-trial/hub.png
```

Expect `OK ses-trial/empty.toml` and a PNG of the hub. Open it in an image viewer. Empty TOML selects built-in defaults. Explicit `--config` keeps any existing user and system configuration out of this trial. The PNG uses sample data. If the check passes but drawing fails or labels are missing, [check fonts](README.md#runtime-requirements) before continuing.

## 2. Check the display and try a simulated bar

For this and all later steps, use a [compatible Wayland session](../integration/compositors.md). If you want to keep an existing bar untouched, go straight to step 3 after the checks below. Even a simulated bar can reserve screen space.

In **both terminals**, check the executable and the display.

```sh
command -v ses
ses --version
printenv WAYLAND_DISPLAY XDG_RUNTIME_DIR
ses stats
```

Expect the same executable, version, display and runtime directory. Before the first daemon starts, an IPC error such as `No such file or directory` is expected. **If stats returns JSON, an instance is already running.** Leave it alone and use a different test session. For missing variables, permission errors or timeouts, [diagnose the session](troubleshooting.md) first. Do not guess a display name or change socket permissions.

In **A**, start with the empty file from step 1.

```sh
ses daemon --mock --fixed-time --config ses-trial/empty.toml
```

Expect a default bar with simulated readings and a clock that stays still. Mock mode still draws real Wayland layers. The simulated lock offers no protection. If A exits with a layer-shell or connection error, use the offline preview until you have a compatible session. If it says `SES already running on this display`, do not send further commands to that instance.

After the bar appears, in **B** inspect the trial and quit it.

```sh
ses stats
ses quit
```

Look for `services.mode` equal to `mock` and a `bar` rectangle in `outputs`. The bar should disappear and A should return to the prompt. If it stays open, [check IPC and the display](../integration/cli.md) before proceeding.

## 3. Open standalone panels beside another shell

Leave the old bar, launcher, notification server and tray running. In **A**, start [standalone.toml](../../examples/standalone.toml) after confirming there is no active SES instance.

```sh
ses daemon --read-only --config examples/standalone.toml
```

No new window or bar should appear. This configuration disables the bar and launcher. SES reads live service data. The flag blocks device writes, app launches and workspace changes and keeps SES out of notification, tray, clipboard and authentication roles. It remains in force across reloads. A different configuration can still draw wallpaper or on-screen indicators in read-only mode.

In **B**, inspect this instance first.

```sh
ses stats
ses get audio --json
```

Expect `services.mode` equal to `readOnly` and `bar` equal to `null` on each output. The audio response depends on the available server. If `get` returns `unavailable` but `stats` works, continue with the panel test and [check the audio server](troubleshooting.md) separately.

In **B**, run each of the next two lines as a whole. Each leaves the panel visible for three seconds and returns focus to your terminal. Let the command finish without clicking elsewhere.

```sh
ses open audio && sleep 3 && ses close
ses toggle hub && sleep 3 && ses toggle hub
```

The first line opens the audio panel and explicitly closes it. The second opens the hub and toggles it shut on the same output. The hub's reply uses `"panel":"clock"`. A closed panel gives `"panel":null`. If a panel retains focus, press Esc to back out, repeating as needed. For `disabled` or `no-output`, check [panel names and output selection](../integration/cli.md).

In **B**, end the standalone trial and wait for A. You can stop here if all you need is [panels alongside another shell](migration.md).

```sh
ses quit
```

## 4. Show only a clock

Use a test session where another bar will not compete for space. In **A**, copy the [clock example](../../examples/configs/clock.toml) into the private directory from step 1. The example keeps the calendar available and disables the device modules.

```sh
cp examples/configs/clock.toml ses-trial/bar.toml &&
  ses check-config --config ses-trial/bar.toml &&
  ses daemon --read-only --config ses-trial/bar.toml
```

Only the current time should appear in the center of each bar. Click it for the calendar, then press Esc. In **B**, inspect the outputs.

```sh
ses stats
```

The example inherits a bar height of 26 logical pixels. If an output is missing, check `outputs` and the compositor first. If `bar` stays `null`, verify the file in A's command and the [bar settings](../configuration/README.md). **Leave this instance running** for step 5.

## 5. Turn the clock into a lightweight daily bar

In **B**, adapt [low-memory.toml](../../examples/configs/low-memory.toml). This adds a height of 32 logical pixels under `[bar]`. The example puts workspaces on the left and audio and battery on the right. It leaves title tracking, the launcher, media, background histories and the control center off.

```sh
sed '/^\[bar\]$/a\
height = 32' examples/configs/low-memory.toml > ses-trial/next.toml &&
  ses check-config --config ses-trial/next.toml &&
  mv ses-trial/next.toml ses-trial/bar.toml &&
  ses reload
ses stats
```

SES watches the startup path and can notice the rename automatically. Explicit reload provides a reply. Look for a larger bar and an increase in `reloads`. The count can increase more than once. Check the bar height again after the compositor has resized it. Workspaces require a supported adapter. Battery information may be absent on a desktop.

If validation fails, correct `next.toml` before replacing the active file. If a later edit is rejected by the daemon, the last good settings stay active and `rejected` increases. To return to the clock, in **B** run the following commands **only if needed**.

```sh
cp examples/configs/clock.toml ses-trial/bar.toml &&
  ses reload &&
  ses stats
```

Changing to a different `--config` path requires a restart. For other layouts, see the [laptop](../../examples/configs/laptop.toml), [workstation](../../examples/configs/workstation.toml) and [read-only](../../examples/read-only.toml) examples.

## 6. Stop and check cleanup

While A still hosts your trial, use **B** to close any panel and request a clean exit.

```sh
ses close
ses quit
```

Wait for A's prompt. The SES layers should vanish. Run `ses stats` again in B. An IPC connection error is expected now. Normal exit removes the sockets. An empty runtime directory may remain. If A never started or has already exited, skip `quit`. If another instance appears, check its startup route in [troubleshooting](troubleshooting.md) before doing anything else.

To keep this bar, save `ses-trial/bar.toml` and follow [configuration and startup](README.md#configuration-and-startup). For permanent read-only operation, keep the CLI flag or set `services.readOnly` to true. When you no longer need the trial files, inspect the directory and remove only files you created. The following assumes step 5 completed and you have saved any edits worth keeping.

```sh
rm -- ses-trial/empty.toml ses-trial/hub.png ses-trial/bar.toml
rmdir -- ses-trial
```

If the directory is still populated, review the remaining files. A failed validation can leave `next.toml` there. No change to the original desktop's startup is needed.

## 7. Optional full desktop

Proceed only in a **separate test login** with a recovery terminal and no competing providers. A nested display alone may share your usual session bus. Read the [migration checklist](migration.md) and review [daily.toml](../../examples/daily.toml) first. If you cannot isolate the login, keep the standalone trial or use the [gallery](../gallery.md).

In **A**, make a private copy and preview the full layout with simulated services. Use a fresh directory if `ses-desktop` already exists. Expect a bar and a solid background. This can cover another wallpaper. Simulated devices cannot exercise the live tray, clipboard or application index.

```sh
mkdir -m 700 ses-desktop &&
  cp examples/daily.toml ses-desktop/config.toml &&
  ses daemon --mock --fixed-time --config ses-desktop/config.toml
```

In **B**, inspect the control center, then quit. Wait for A's prompt before continuing.

```sh
ses open control-center && sleep 3 && ses close
ses quit
```

For the native trial, recheck the test login's bus, wallpaper and history managers. **This next command enables real controls, notification and tray services, wallpaper, OSD and in-memory clipboard history.** It also enables launcher history on disk. If you do not want capture, edit `ses-desktop/config.toml` first and change `clipboard = true` to `clipboard = false` under `[modules]`. Keep external authentication and lock services available. Avoid copying sensitive material or confirming device or session actions during the trial.

In **A**, start the native example only when those roles are available.

```sh
ses check-config --config ses-desktop/config.toml &&
  ses daemon --config ses-desktop/config.toml
```

In **B**, inspect the mode, open the launcher briefly and check the session services.

```sh
ses stats
ses open launcher && sleep 3 && ses close
ses get notifications
ses get tray
```

Look for `services.mode` equal to `native`, a bar and wallpaper, and a searchable launcher. Empty lists are possible. If the service queries fail or never become ready, check the session bus and [other providers](migration.md) before proceeding. Finish with `ses quit` in B, as in step 6. Save or remove the trial copy in `ses-desktop` once the process exits.

## Recover the original desktop

If your foreground trial still runs, use `ses quit` from the same display. If IPC fails, press Ctrl+C in **its own foreground terminal**. Do not remove live sockets or terminate the compositor. If you separately enabled a managed startup, use [the matching rollback steps](migration.md) and restore the original providers and bindings. Verify the original bar, wallpaper, notifications, tray, locker and authentication prompts. Device changes already applied and history already discarded cannot be undone by quitting SES.
