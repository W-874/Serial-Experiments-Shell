# NixOS and Home Manager

[简体中文](nix.zh-CN.md) · [Manual](../README.md) · [Installation](../getting-started/README.md) · [Settings](../configuration/fields.md) · [Autostart](../getting-started/autostart.md)

[Install the lock or greeter separately](authentication.md)

These examples target the development branch. Keep the version 0.1.0 instructions if you use the stable package.

In a Wayland session with layer-shell support, such as niri or Sway, try SES without editing your flake. Click the clock to open the calendar. Run `nix run github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability -- quit` in another terminal to exit.

```sh
nix run github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability -- daemon
```

You need `nix-command` and `flakes`, and network access for any uncached inputs. Packages are available for `x86_64-linux` and `aarch64-linux`. The shell commands here work in sh, Bash, zsh and fish.

## Add SES to an existing flake

Add `inputs.ses.url = "github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability";` to `flake.nix`. Include `ses` in the argument set of `outputs`. Keep your current host, hardware, account and state versions.

Choose how you want to edit the desktop.

- **Edit TOML directly.** Add `ses.packages.${system}.default` to `home.packages` or `environment.systemPackages` where `ses` and `system` are in scope. You can also import `ses.nixosModules.default` in `nixosSystem.modules` and set just `programs.ses.enable = true;`. Start `ses daemon` and edit [config.toml](../configuration/README.md) at any time. This suits frequently changing pictures or themes.
- **Manage one account.** With [standalone Home Manager](https://nix-community.github.io/home-manager/nix-flakes/standalone.html), add `ses.homeManagerModules.default` to the `modules` list in `home-manager.lib.homeManagerConfiguration`. With [Home Manager inside NixOS](https://nix-community.github.io/home-manager/nix-flakes/nixos.html), include `home-manager.nixosModules.home-manager` once and import the SES Home Manager module under `home-manager.users.<name>.imports`. For presets, pass `inputs` as shown in [A daily desktop](#a-daily-desktop).
- **Set system defaults.** Add `ses.nixosModules.default` to the module list in `nixpkgs.lib.nixosSystem`. Put `programs.ses` in a system module. Users can supply their own file.

`programs.ses.enable = true;` alone installs SES without writing a configuration file. Add `systemd.enable = true;` under `programs.ses` for a user service. Choose either `settings` for Nix or `configFile = ./config.toml;` for a complete TOML file. Setting both is an error. `settings = {};` deliberately creates an empty configuration with no bar.

### A clock and volume control

With either SES module imported, add the following to your Nix configuration. If it already has an outer attribute set, copy just the `programs.ses` assignment. Replace `DP-1` with an output name from `ses stats` or omit that line.

```nix
{
  programs.ses = {
    enable = true;
    settings = {
      version = 2;
      layout.left = [ ];
      layout.center = [ "clock" ];
      layout.right = [ "audio" ];
      outputs."DP-1".layout.height = 30;
      services.readOnly = true;
    };
  };
}
```

Nix combines your settings and writes one TOML file. SES reads it the same way as a handwritten file. You can share defaults across hosts, install fonts and roll back a generation together. You only maintain the Nix version. Here is the equivalent TOML for comparison.

```toml
version = 2

[layout]
left = []
center = ["clock"]
right = ["audio"]

[outputs."DP-1".layout]
height = 30

[services]
readOnly = true
```

## Use a preset

Each preset is an ordinary Nix attribute set. It includes `version = 2`. Pick one as the value of `programs.ses.settings`.

| Preset | What you get |
| --- | --- |
| [`default`](../../examples/nix/default.nix) | The same settings as starting SES with no configuration file |
| `minimal` | Workspaces, a clock, audio and battery status |
| [`clock`](../../examples/nix/clock.nix) | A clock with a local calendar, without device subscriptions |
| [`standalone`](../../examples/nix/panels.nix) | Panels on demand alongside another bar. Try `ses toggle audio` |
| [`daily`](../../examples/nix/daily-shell/ses.nix) | A full bar, notifications, system tray, launcher, media controls, OSD and wallpaper |
| [`lowMemory`](../../examples/nix/low-memory.nix) | Workspaces, clock and battery, without artwork or clipboard history |
| [`multiMonitor`](../../examples/configs/displays.toml) | Separate layouts and wallpapers. Replace `DP-1`, `HDMI-A-1` and `DP-2` with names from `ses stats`, or use this [two-screen module](../../examples/nix/outputs.nix) |

### A daily desktop

`daily` requests ownership of notifications and the tray. Stop other providers before using it. SES keeps clipboard history in memory, records launcher usage and can answer Bluetooth prompts during pairing. To skip clipboard capture, add `modules.clipboard.enable = false;` to the [override](../../examples/nix/override.nix) below.

Bind the flake inputs by naming the argument set, e.g. `outputs = inputs@{ nixpkgs, home-manager, ses, ... }: ...`. In [standalone Home Manager](../../examples/nix/home-bar/flake.nix), pass `extraSpecialArgs = { inherit inputs; };` to `homeManagerConfiguration`. In [NixOS with Home Manager](../../examples/nix/daily-shell/flake.nix), set `home-manager.extraSpecialArgs = { inherit inputs; };`. Add `inputs.ses.homeManagerModules.default` and `./ses.nix` to the user's imports. Save this as `ses.nix`, then add the file to Git.

```nix
{ inputs, ... }:
{
  programs.ses = {
    enable = true;
    systemd.enable = true;
    settings = inputs.ses.presets.daily;
  };
}
```

To change only a few values, replace the contents of `ses.nix` with the following. `lib.recursiveUpdate` keeps other fields, including the wallpaper fallback. Lists are replaced in full. Setting `layout.right = [ ];` clears that region. Explicitly disabling Bluetooth wins even if the inherited list names it.

```nix
{ inputs, lib, ... }:
{
  programs.ses = {
    enable = true;
    systemd.enable = true;
    settings = lib.recursiveUpdate inputs.ses.presets.daily {
      theme = {
        preset = "ses";
        accent = "#7dcfff";
      };
      layout.height = 26;
      modules = {
        bluetooth.enable = false;
        wallpaper.enable = true;
      };
    };
  };
}
```

If you prefer an editable copy, run the first command to create a new module or the second for just the settings. Use an unused filename. The generated module assumes you have imported the SES Home Manager module and leaves autostart off. For the second form, set `programs.ses.settings = import ./ses-settings.nix;`.

```sh
ses config defaults --preset daily --format nix > ses.nix
ses config defaults --preset daily --format nix --settings-only > ses-settings.nix
```

## Apply your changes

Home Manager writes `~/.config/ses/config.toml` only with `settings` or `configFile`. Move a handwritten file to a backup location before handing it over, or install SES alone to keep editing it yourself.

From your own flake directory, build and switch using the command pair for your setup. Substitute your output name for `alice` or `laptop`. Standalone Home Manager uses the first pair.

```sh
home-manager build --flake '.#alice'
home-manager switch --flake '.#alice'
```

NixOS, including configurations with embedded Home Manager, uses the second pair. The switch applies the whole system.

```sh
nixos-rebuild build --flake '.#laptop'
sudo nixos-rebuild switch --flake '.#laptop'
```

Run `ses daemon` from the desktop unless you enabled [autostart](#autostart). After editing Nix, switch again. `ses reload` only rereads the installed file. If it fails, SES keeps the previous working settings. Restart after changing the executable, environment or configuration path.

## Image files

The `daily` preset already supports `ses wallpaper set ~/Pictures/lake.jpg`. With a custom [wallpaper module](../../examples/nix/wallpaper.nix), use `programs.ses.settings.modules.wallpaper.enable = true;` and run `ses wallpaper set ~/Pictures/lake.jpg`. To pin a file in Nix, add an image instead.

```nix
programs.ses.settings = {
  version = 2;
  modules.wallpaper.image = ./wallpaper.png;
};
```

A Nix path such as `./wallpaper.png` or its interpolation `"${./wallpaper.png}"` adds a Store dependency. Track the file in Git if the flake uses Git. With `image = "/mnt/pictures/lake.jpg";` the path stays a string. SES reads it at login, even if the build sandbox cannot see it. A relative string starts at the installed configuration link, e.g. `~/.config/ses/`. It has no knowledge of the original Nix source directory. The build runs `ses check-config --schema-only`. Use `ses check-config` in your session for resource warnings.

## Enable the tray

Include `tray` in `layout.right`. SES asks for the tray watcher name when necessary. A tray with no registered applications takes no space. Leave read-only mode to receive items.

```nix
programs.ses.settings = {
  version = 2;
  layout.right = [ "tray" "audio" ];
};
```

## Autostart

For [compositor startup](compositors.md), leave `systemd.enable` off. For instance, niri can start `ses` with `spawn-at-startup "ses" "daemon"`. This works well with multiple sessions under one account.

If your session starts and stops a graphical user target, set `programs.ses.systemd.enable = true;` and omit the compositor startup command. Keep your shortcuts. `ses.service` starts with the selected target, after `graphical-session-pre.target`, and stops with it. The user manager needs `WAYLAND_DISPLAY` before starting the unit. For a custom niri session missing those variables, run the following in that session, leaving out unset names.

```sh
dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_CURRENT_DESKTOP PATH NIRI_SOCKET
systemctl --user start ses.service
```

### Which file is in use?

Home Manager installs a managed file under `$XDG_CONFIG_HOME/ses/config.toml`. NixOS uses `/etc/xdg/ses/config.toml`. Autostart alone creates neither file.

A service with managed settings specifies the installed path. Otherwise it uses the [normal search order](../configuration/README.md#file-locations). The NixOS user unit skips accounts with their own configuration only when a managed system file is present. Check `systemctl --user cat ses.service` for the exact arguments.

## Module options

All names below are relative to `programs.ses`. See the [shared options](../../nix/common.nix), [Home Manager](../../nix/home-manager.nix) and [NixOS](../../nix/nixos.nix) modules. Both exports also have a `.ses` alias.

| Option | Default | Purpose |
| --- | --- | --- |
| `enable` | `false` | Install SES and use this module |
| `settings` | `null` | Native Nix attributes |
| `configFile` | `null` | Import one TOML file |
| `package` | Flake package for `pkgs.stdenv.hostPlatform.system` | Provide `bin/ses` for the session and build-time checks |
| `extraPackages` | `[ ]` | Install other programs such as `pkgs.foot` |
| `fontPackages` | `[ ]` | Install fonts and Fontconfig tools. Home Manager also enables font discovery by default. Choose families under `settings.theme` |
| `systemd.enable` | `false` | Install a user service |
| `systemd.target` | `"graphical-session.target"` | Choose the user target that owns the session |
| `integrations.networkManager.enable` | `false` | NixOS only. Default `networking.networkmanager.enable` to true |
| `integrations.bluetooth.enable` | `false` | NixOS only. Default `hardware.bluetooth.enable` to true |
| `integrations.upower.enable` | `false` | NixOS only. Default `services.upower.enable` to true |

Explicit NixOS settings take priority over the integration defaults. Enabling a button in the bar leaves system services alone. For audio, Wi-Fi agents, D-Bus and screen locking, see [runtime dependencies](../getting-started/README.md).

The module checks the generated file with `ses check-config --schema-only` when the builder can run the package. Otherwise run the check on the target machine. An unknown field can fail the build. Missing runtime images are handled at login. Use `nix log` with the failing derivation or add `--show-trace` to `nix eval` to locate a missing module or input.

## Complete flake examples

Each example stands on its own. The two NixOS machines are sample VMs. Copy the parts you need into your real configuration. The example account `demo` and `stateVersion` are for new profiles only.

- [Minimal flake](../../examples/nix/minimal-flake/flake.nix) exposes the packages for both supported architectures. Run `nix build .#default` in its directory.
- [Install only](../../examples/nix/install-only/flake.nix) adds SES to NixOS and leaves both configuration directories alone.
- [Home bar](../../examples/nix/home-bar/flake.nix) and [home.nix](../../examples/nix/home-bar/home.nix) install a read-only bar and fonts. Replace [bar.nix](../../examples/nix/bar.nix) with [minimal.nix](../../examples/nix/minimal.nix) for a clock or [panels.nix](../../examples/nix/panels.nix) for panels with device controls.
- [Daily shell](../../examples/nix/daily-shell/flake.nix) embeds Home Manager in NixOS. It imports [ses.nix](../../examples/nix/daily-shell/ses.nix). An optional [customized profile](../../examples/nix/daily.nix) adds Mocha colors, fonts and foot.
- [Multiple hosts](../../examples/nix/multi-host/flake.nix) shares a clock. A laptop adds battery charge and a taller internal bar. A workstation hides the HDMI bar. `lib.recursiveUpdate` preserves adjacent fields but replaces a list as a whole. Plain `//` replaces whole top-level tables.
- [Switch shells](../../examples/nix/switch-shell/flake.nix) chooses one of two user services with `choose true` for SES or `choose false` for [Dux Shell](https://github.com/NixOS/nixpkgs/blob/278fc0985ac9e8660f513971a9192699f0b63dd1/pkgs/by-name/du/dux-shell/package.nix). The latter links the packaged [dms.service](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/assets/systemd/dms.service). On this pin [`pkgs.dms`](https://github.com/NixOS/nixpkgs/blob/278fc0985ac9e8660f513971a9192699f0b63dd1/pkgs/by-name/dm/dms/package.nix) is a media server. Keep your current DMS setup as a fallback and check [other startup entries](../getting-started/migration.md) before switching.

From `switch-shell`, run `nix build --no-link .#homeConfigurations.ses.activationPackage` to build the SES generation. Replace `ses` with `dms` to build the other one. Before using `home-manager switch --flake '.#ses'`, adapt the example account, home directory and state version to your setup.

In `home-bar` you can build a generation without activating it. Keep both files together.

```sh
nix eval --json .#homeConfigurations.demo.config.programs.ses.settings
nix build --no-link .#homeConfigurations.demo.activationPackage
```

### Import TOML and customize a build

For the next two examples, pass `extraSpecialArgs = { inherit inputs ses; };` as in [home-bar](../../examples/nix/home-bar/flake.nix).

This alternative `home.nix` imports the [read-only configuration](../../examples/read-only.toml). For your own file, use `configFile = ./ses.toml;`. The optional package override retains some [debug information](https://doc.rust-lang.org/cargo/reference/profiles.html).

```nix
{ pkgs, ses, ... }:
let
  package = ses.packages.${pkgs.stdenv.hostPlatform.system}.default;
in
{
  programs.ses = {
    enable = true;
    package = package.overrideAttrs (_: {
      CARGO_PROFILE_RELEASE_DEBUG = "1";
      CARGO_PROFILE_RELEASE_STRIP = "none";
      dontStrip = true;
    });
    configFile = "${ses}/examples/read-only.toml";
  };
}
```

### Export colors for other applications

This example uses the daily profile with manual startup and generates `ses/palette.css` from its colors. Omit `format` for JSON. [Custom templates](themes.md) support other applications. The builder must be able to run SES. Rebuild after changing colors, then reload the consuming application.

```nix
{ config, pkgs, ses, ... }:
let
  daily = ses.presets.daily;
in
{
  programs.ses = {
    enable = true;
    settings = daily;
  };
  xdg.configFile."ses/palette.css".source = ses.lib.exportTheme {
    inherit pkgs;
    package = config.programs.ses.package;
    configFile = config.xdg.configFile."ses/config.toml".source;
    format = "css";
  };
}
```

### Applications launched from the service

The unit sets `SES_SYSTEMD_RUN` to an absolute path and keeps helpers in the unit with `KillMode=control-group`. Direct launches and terminal entries get their own transient services in `app.slice` with `ExitType=cgroup`. They inherit selected desktop and locale variables and survive an SES restart. [systemd-run 254 or newer](https://www.freedesktop.org/software/systemd/man/latest/systemd-run.html) supports `--expand-environment=no`. D-Bus activation uses the session bus. Outside a service, SES can start applications in separate process groups. Logout may still end them.

## Updates and rollback

The [flake input](https://nix.dev/manual/nix/stable/command-ref/new-cli/nix3-flake.html) accepts a tag or full Git revision. Keep `flake.lock` in version control. The examples follow `ses/nixpkgs`. To share your existing host package set instead, use `inputs.ses.inputs.nixpkgs.follows = "nixpkgs";` in one direction only.

To move off a pinned tag, change the input and run [`nix flake update ses`](https://nix.dev/manual/nix/stable/command-ref/new-cli/nix3-flake-update.html). Review `git diff -- flake.nix flake.lock`, particularly when other packages follow the same input. Build before switching.

To go back, restore both the source and lock file. With standalone [Home Manager](https://nix-community.github.io/home-manager/usage/rollbacks.html), use `home-manager generations` to find the previous generation. Run the `activate` script in that generation’s store directory. If Home Manager is part of NixOS, roll back the system generation. With [NixOS](https://nixos.org/manual/nixos/stable/), select an earlier boot generation or run `sudo nixos-rebuild switch --rollback` to roll back the entire system. Keep the old generation until the new session works.
