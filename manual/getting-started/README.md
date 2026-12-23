# Getting started with SES

[简体中文](README.zh-CN.md) · [Configuration](../configuration/README.md) · [Migration](migration.md) · [Troubleshooting](troubleshooting.md)

SES draws a top bar and panels on a Linux Wayland desktop. Your compositor still places windows, arranges monitors and handles global shortcuts. One foreground process, `ses daemon`, owns the layers on a display. Other invocations such as `ses open audio` send it requests. Most panel labels are currently in Simplified Chinese.

For a first look, render a PNG offline. For a live trial alongside an existing shell, use the read-only, panels-only command below. Neither requires changing startup files.

## Get the source and build

Set `SES_REPOSITORY` to the clone URL from the repository's **Code** menu, or unpack a source archive and enter its top directory. All relative paths below start in the directory containing `Cargo.lock`. Set `SES_REF` to the branch or tag shown in the branch selector for this guide. Examples on the default branch may differ.

```sh
git clone --branch "$SES_REF" "$SES_REPOSITORY" ses
cd ses
```

Choose one build route. Both use the locked Rust dependencies. Allow network access for the first build unless the dependencies are already cached.

### Cargo on Linux

Install Rust 1.92 or newer with Cargo, a C toolchain including a linker, pkg-config, and the development files for libxkbcommon, D-Bus and libpulse. These libraries are required to build the binary even if you disable the corresponding modules. You can also enter `nix develop` to get the compilation tools.

```sh
rustc --version
pkg-config --modversion xkbcommon dbus-1 libpulse
cargo build --release --locked
target/release/ses check-config --config examples/standalone.toml
target/release/ses render hub --out hub.png
```

Look for `OK` and open `hub.png` in an image viewer. Pick another filename if you want to keep an existing image. Rendering needs fonts and no Wayland session. For the rest of this guide, replace `ses` with `target/release/ses` in **both** terminals. For a persistent user installation, run `cargo install --locked --path .` and put Cargo's bin directory (usually `~/.cargo/bin`) on your PATH.

### Nix flakes

With `nix-command` and `flakes` enabled, the flake supplies packages for `x86_64-linux` and `aarch64-linux`. From the checkout, try a one-off command or build a reusable executable.

```sh
nix run . -- check-config --config examples/standalone.toml
nix build .#default
./result/bin/ses render hub --out hub.png
```

Use `./result/bin/ses` for `ses` below. For declarative installation, import `ses.homeManagerModules.default` for a user or `ses.nixosModules.default` for system defaults. Set `programs.ses.enable = true;` and put TOML settings under `programs.ses.settings`. Autostart is opt-in. The [Nix guide](../integration/nix.md) covers inputs, installation, updates, rollback and examples.

## Check the session

- **Fonts**. Use Fontconfig's `fc-match` and an installed text family, or absolute font file paths in TOML. The defaults are JetBrains Mono, Noto Sans CJK SC and JetBrainsMono Nerd Font. Install Chinese glyph coverage to read the panels. Missing icon glyphs fall back to text. The package supplies no fonts.
- **Wayland**. A live daemon needs `wl_compositor`, `wl_shm`, `zwlr_layer_shell_v1` and an output to show content. Start it as your logged-in user in the graphical session with the compositor's `WAYLAND_DISPLAY` and an absolute `XDG_RUNTIME_DIR`. An X11-only session cannot run the daemon. Check the [compositor matrix](../integration/compositors.md) for workspace, title, scale and focus support.
- **Optional services**. Audio uses PulseAudio or PipeWire's Pulse server. The system bus provides NetworkManager, BlueZ, UPower, power profiles and logind where installed. Internal brightness uses Linux backlight devices and logind. The session bus connects media players (MPRIS), notifications, the tray and D-Bus application activation. Missing services can leave individual controls unavailable. A clock bar works independently of them.

## Try panels without replacing your shell

Start in a terminal on a display that has no SES instance. The process stays in the foreground. This configuration leaves the bar off, so a blank desktop with no new window is expected.

```sh
ses daemon --read-only --config examples/standalone.toml
```

From a second terminal on the same display, run the following one line at a time. After opening a panel, press Esc to return keyboard focus to the terminal before typing the next command.

```sh
ses stats
ses open audio
ses get audio --json
ses toggle hub
ses close
ses quit
```

`stats` reports outputs, panel and service state. Opening a panel temporarily gives it keyboard focus. An accepted request can show a loading or unavailable device. `close` dismisses the panel. `quit` exits only SES on that display and releases its sockets. Wait for the first terminal to return before trying another mode. If startup failed because SES was already running, leave that instance alone.

### Choose the layout and data source

The names in the left column describe setups. The first three are configurations, while the last two are daemon switches.

| Setup | How to run it | What to expect |
| --- | --- | --- |
| Minimal bar | Save the TOML below as `clock.toml` and run `ses daemon --config clock.toml` | A clock on each output, with the hub disabled. Other enabled panels can still be requested. |
| Standalone panels | `ses daemon --config examples/standalone.toml` | No bar or launcher. Native controls can change hardware. Add `--read-only` for inspection. |
| Full desktop | `ses daemon --config examples/daily.toml` | For a dedicated test login after [migration checks](migration.md). Enables wallpaper, OSD, launcher, notifications, tray, **clipboard history** and native controls. |
| Read-only | `ses daemon --read-only --config examples/read-only.toml` | Real values and a visible bar. Blocks writes, launches and workspace changes. Skips agents, clipboard capture, notification ownership and tray hosting. Can still display configured wallpaper and OSD. |
| Mock | `ses daemon --mock --fixed-time --config examples/full.toml` | Real Wayland layers with simulated desktop and device actions. No local app search or live tray, notification or clipboard service. The simulated lock provides no protection. |

```toml
[bar]
left = []
center = ["clock"]
right = []

[modules]
media = false
calendar = false
```

The daemon uses native services unless you pass `--mock`. Real controls can change your session. A CLI `--read-only` restriction lasts until exit, including across reloads. Use synthetic data in demos and keep credentials out of configuration and command lines.

## Make a configuration yours

1. Edit a copy of an [example](../../examples/). For a persistent configuration, create `ses/config.toml` under `$XDG_CONFIG_HOME` (usually `~/.config`). Check for an existing file or managed link first. Use your configuration manager for files it owns.
2. With `--config`, SES reads only that path. Otherwise it picks the first existing user file, then searches `$XDG_CONFIG_DIRS` (default `/etc/xdg`) if needed. Files never merge. With no file it uses built-in defaults. A broken link or invalid file causes a startup error.
3. Run `ses check-config --config clock.toml` for the sample above. Without `--config`, `ses check-config` prints the default path it checked, even if the file is absent and defaults were used. Start `ses daemon` without flags to use XDG lookup.
4. Save changes to the same file. SES watches its parent directory when possible. Run `ses reload` for explicit feedback or after replacing a wallpaper in place. Invalid changes leave the previous settings active. Changing only the palette keeps the panel open. Restart to select a different file.

See the [field reference and examples](../configuration/README.md), [palette exports](../integration/themes.md) and [command reference](../integration/cli.md).

## Everyday controls

- **Navigation**. Click another entry to switch panels. Esc backs out of a submenu, then closes the panel. Use Tab, Shift+Tab, arrows and Enter to navigate. Many long lists also accept Page Up and Page Down. Hover over clipped text to see a tooltip.
- **Clock and media**. Click the clock or run `ses open hub`. Change months with the arrows and click the month heading to return to today. Click the player title to cycle sources and the progress bar to seek when supported.
- **Control center**. Run `ses open control-center`. Entries omitted from the bar can appear here. Click the icon beside a slider for the full panel. Scroll on bar volume or brightness to adjust by two percentage points, middle-click volume to mute, or drag a slider. Choose input, output and per-application volume in the audio panel. Click the battery reading for power and health details.
- **Applications**. Run `ses toggle launcher` with the launcher enabled. Type a name or keyword, select with arrows, press Enter to launch or Tab to see Desktop Actions. The index uses visible XDG desktop entries. Only install entries from trusted sources. Use `launcher.terminal = ["foot", "--"]` at the TOML root if terminal applications need foot. The IME commits a candidate before it changes the query.
- **Wireless devices**. Use the network or Bluetooth panel to refresh and inspect details. Check the selected target before confirming. New connections or pairing may require an external agent or the respective SES agent. For Bluetooth, choose pair only (仅配对) or pair and connect (配对并连接), compare codes and cancel on mismatch. Trust is separate. Pairing alone does not guarantee usable audio. Closing the panel cancels pending prompts but cannot undo a request already sent.
- **Notifications and tray**. With these roles enabled, use `ses open notifications` for history. The moon suppresses popups while recording continues. Delete removes the selected entry. Click a tray icon for the application menu and the arrow for overflow. Legacy XEmbed icons need a separate bridge.
- **Clipboard**. Only opt in if you want subsequent copies stored in memory. In `ses open clipboard`, type to filter, press Enter to restore a selection, then paste in the destination. Delete removes one entry, F3 clears all, F2 clears and pauses or resumes capture. Pause before copying secrets. Filters can miss sensitive data and other managers run independently.
- **Session**. `ses open session` displays actions that require confirmation. Check for unsaved work and other logged-in users first. A trusted external locker must handle the logind lock request. Verify it in a recoverable test session before relying on it.

## Start automatically or uninstall

Choose one startup method. Without systemd, put `ses daemon` in the compositor's startup commands, using an absolute executable path if needed. Leave it in the foreground under the compositor or session supervisor. The [integration guide](../integration/compositors.md) has examples. With systemd, Nix users can enable `programs.ses.systemd.enable`. For a manual Cargo installation with the default path and XDG configuration, a user unit in `~/.config/systemd/user/ses.service` can look like this.

```ini
[Unit]
Description=Serial Experiments Shell
After=graphical-session-pre.target
PartOf=graphical-session.target
ConditionEnvironment=WAYLAND_DISPLAY

[Service]
Type=exec
KillMode=control-group
Environment=SES_SYSTEMD_RUN=/usr/bin/systemd-run
ExecStart=%h/.cargo/bin/ses daemon
ExecReload=%h/.cargo/bin/ses reload
Restart=on-failure
RestartSec=3s

[Install]
WantedBy=graphical-session.target
```

Use this only if your session starts the graphical target and passes its display environment to the user manager. Adjust both executable paths to match `command -v ses` and `command -v systemd-run`. For service launches, SES uses transient application services, so helper processes can stop with SES while launched apps keep running. See [launcher troubleshooting](troubleshooting.md) for systemd requirements. End a manual trial before running `systemctl --user daemon-reload` and `systemctl --user enable --now ses.service`. Check with `systemctl --user status ses.service` and `ses stats`.

To remove SES, reverse only the steps you took.

1. Run `ses quit` for a manual instance. Remove its compositor startup command and bindings. For a manually installed unit, run `systemctl --user disable --now ses.service`, remove that unit file and run `systemctl --user daemon-reload`.
2. Use `cargo uninstall ses` for a Cargo installation. For a local build, remove just the disposable checkout or the Nix `result` link. For NixOS or Home Manager, remove the declaration through the same manager or return to the previous generation.
3. If you want to discard all settings and usage history, review and remove your own `config.toml`, any explicitly selected configuration, and `${XDG_STATE_HOME:-$HOME/.local/state}/ses/launcher.json`. Setting `launcher.history = false` stops reads and writes but keeps old data. Notification and clipboard history disappear when SES exits.
4. Restore the former shell's startup, shortcuts and any services you handed over. See [rollback](migration.md) for the order of operations.
