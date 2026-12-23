# NixOS and Home Manager

[简体中文](nix.zh-CN.md) · [Manual](../README.md) · [Installation](../getting-started/README.md) · [Settings](../configuration/fields.md) · [Autostart](../getting-started/autostart.md)

In a Wayland session with layer-shell support, such as niri or Sway, try SES without editing your flake. Click the clock to open the calendar. Run `nix run github:W-874/Serial-Experiments-Shell/v0.1.0 -- quit` in another terminal to exit.

```sh
nix run github:W-874/Serial-Experiments-Shell/v0.1.0 -- daemon
```

You need `nix-command` and `flakes`, and network access for any uncached inputs. Packages are available for `x86_64-linux` and `aarch64-linux`. The shell commands here work in sh, Bash, zsh and fish.

## Add SES to an existing flake

Add `inputs.ses.url = "github:W-874/Serial-Experiments-Shell/v0.1.0";` to `flake.nix`. Include `ses` in the argument set of `outputs`. Keep your current host, hardware, account and state versions.

Choose how you want to edit the desktop.

- **Edit TOML directly.** Add `ses.packages.${system}.default` to `home.packages` or `environment.systemPackages` where `ses` and `system` are in scope. You can also import `ses.nixosModules.default` in `nixosSystem.modules` and set just `programs.ses.enable = true;`. Start `ses daemon` and edit [config.toml](../configuration/README.md) at any time. This suits frequently changing pictures or themes.
- **Manage one account.** With [standalone Home Manager](https://nix-community.github.io/home-manager/nix-flakes/standalone.html), add `ses.homeManagerModules.default` to the `modules` list in `home-manager.lib.homeManagerConfiguration`. With [Home Manager inside NixOS](https://nix-community.github.io/home-manager/nix-flakes/nixos.html), include `home-manager.nixosModules.home-manager` once and import the SES Home Manager module under `home-manager.users.<name>.imports`. A separate `home.nix` can receive `ses` via `extraSpecialArgs = { inherit ses; };` (under `home-manager` on NixOS).
- **Set system defaults.** Add `ses.nixosModules.default` to the module list in `nixpkgs.lib.nixosSystem`. Put `programs.ses` in a system module. Users can supply their own file.

### A clock and volume control

With either SES module imported, add the following to your Nix configuration. If it already has an outer attribute set, copy just the `programs.ses` assignment. Replace `DP-1` with an output name from `ses stats` or omit that line.

```nix
{
  programs.ses = {
    enable = true;
    settings = {
      bar.left = [ ];
      bar.center = [ "clock" ];
      bar.right = [ "audio" ];
      outputs."DP-1".height = 30;
      services.readOnly = true;
    };
  };
}
```

Nix combines your settings and writes one TOML file. SES reads it the same way as a handwritten file. You can share defaults across hosts, install fonts and roll back a generation together. You only maintain the Nix version. Here is the equivalent TOML for comparison.

```toml
[bar]
left = []
center = ["clock"]
right = ["audio"]

[outputs."DP-1"]
height = 30

[services]
readOnly = true
```

### Apply your changes

Home Manager manages `~/.config/ses/config.toml` even with empty `settings`. If you wrote that file by hand, back it up and move it out of the way before switching. If you set `XDG_CONFIG_HOME`, look there instead of `~/.config`.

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

For a public image you want to deploy with your system, put `wallpaper.png` next to the Nix file containing this example, or change the Nix path to point elsewhere in the flake. In a Git flake, add the image to the index. Files imported this way are copied into the Nix store and may be readable by other users.

```nix
programs.ses.settings = {
  modules.wallpaper = true;
  wallpaper = {
    mode = "fill";
    image = "${./wallpaper.png}";
  };
};
```

`"${./wallpaper.png}"` tells Nix to supply the file. A plain string like `"wallpaper.png"` survives unchanged. SES resolves that string beside the generated TOML, which lives in the store during the build. The builder generally cannot open an absolute path inside your home directory either. This is why an image beside `home.nix` can still produce a file-not-found error.

For a private or frequently changed image, use the package-only setup above and put the path in [your own TOML](../modules/display.md#wallpaper). You can replace the file at the same location and run `ses reload`. In either setup `modules.wallpaper` turns on the wallpaper service. `wallpaper.enable` already defaults to true for all screens. `mode` defaults to `"solid"`, which ignores the image.

## Enable the tray

If you started with the clock and audio example, remove `services.readOnly = true;`. If you passed `--read-only` at startup, restart SES without it. Replace any existing `modules.tray = false;`.

In an existing settings block, add `modules.tray = true;` and include `"tray"` in one of the bar lists. The first starts the service, the second places the icons. Merge the example with your current list to keep the other buttons.

```nix
programs.ses.settings = {
  modules.tray = true;
  bar.right = [ "tray" "network" "audio" "control-center" ];
};
```

If one screen has its own `outputs` layout, include `"tray"` in that screen’s list too. An empty [tray](../modules/tray.md) can also mean no application has registered an icon.

## Autostart

For [compositor startup](compositors.md), leave `systemd.enable` off. For instance, niri can start `ses` with `spawn-at-startup "ses" "daemon"`. This works well with multiple sessions under one account.

If your session starts and stops a graphical user target, set `programs.ses.systemd.enable = true;` and omit the compositor startup command. Keep your shortcuts. `ses.service` starts with the selected target, after `graphical-session-pre.target`, and stops with it. The user manager needs `WAYLAND_DISPLAY` before starting the unit. For a custom niri session missing those variables, run the following in that session, leaving out unset names.

```sh
dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_CURRENT_DESKTOP PATH NIRI_SOCKET
systemctl --user start ses.service
```

### Which file is in use?

Home Manager always manages `$XDG_CONFIG_HOME/ses/config.toml` (usually `~/.config/ses/config.toml`) when enabled. The NixOS module creates `/etc/xdg/ses/config.toml` only with nonempty settings or an enabled user service.

Manual startup follows the [file search order](../configuration/README.md#file-locations). The NixOS unit explicitly selects the system file and skips users with `%E/ses/config.toml`. A Home Manager user unit takes precedence. SES reads a single file. If an edit seems to have no effect, compare `ses check-config` with `ExecStart` in `systemctl --user cat ses.service`. See `journalctl --user -u ses.service -b -n 50` for startup errors.

## Module options

All names below are relative to `programs.ses`. See the [shared options](../../nix/common.nix), [Home Manager](../../nix/home-manager.nix) and [NixOS](../../nix/nixos.nix) modules. Both exports also have a `.ses` alias.

| Option | Default | Purpose |
| --- | --- | --- |
| `enable` | `false` | Install SES and use this module |
| `settings` | `{ }` | Set any [configuration field](../configuration/fields.md). Omitted fields use SES defaults |
| `package` | Flake package for `pkgs.stdenv.hostPlatform.system` | Provide `bin/ses` for the session and build-time checks |
| `extraPackages` | `[ ]` | Install other programs such as `pkgs.foot` |
| `fontPackages` | `[ ]` | Install fonts and Fontconfig tools. Home Manager also enables font discovery by default. Choose families under `settings.theme` |
| `systemd.enable` | `false` | Install a user service |
| `systemd.target` | `"graphical-session.target"` | Choose the user target that owns the session |
| `integrations.networkManager.enable` | `false` | NixOS only. Default `networking.networkmanager.enable` to true |
| `integrations.bluetooth.enable` | `false` | NixOS only. Default `hardware.bluetooth.enable` to true |
| `integrations.upower.enable` | `false` | NixOS only. Default `services.upower.enable` to true |

Explicit NixOS settings take priority over the integration defaults. Enabling a button in the bar leaves system services alone. For audio, Wi-Fi agents, D-Bus and screen locking, see [runtime dependencies](../getting-started/README.md).

The module checks the generated file with `ses check-config` when the builder can run the package. Otherwise run the check on the target machine. A failed build often points to an unknown field or an inaccessible image. Use `nix log` with the failing derivation or add `--show-trace` to `nix eval` to locate a missing module or input.

## Complete flake examples

Each example stands on its own. The two NixOS machines are sample VMs. Copy the parts you need into your real configuration. The example account `demo` and `stateVersion` are for new profiles only.

- [Minimal flake](../../examples/nix/minimal-flake/flake.nix) exposes the packages for both supported architectures. Run `nix build .#default` in its directory.
- [Install only](../../examples/nix/install-only/flake.nix) adds SES to NixOS and leaves both configuration directories alone.
- [Home bar](../../examples/nix/home-bar/flake.nix) and [home.nix](../../examples/nix/home-bar/home.nix) install a read-only bar and fonts. Replace [bar.nix](../../examples/nix/bar.nix) with [minimal.nix](../../examples/nix/minimal.nix) for a clock or [panels.nix](../../examples/nix/panels.nix) for panels with device controls.
- [Daily shell](../../examples/nix/daily-shell/flake.nix) embeds Home Manager in NixOS. The [profile](../../examples/nix/daily.nix) adds a user service, Mocha colors, fonts and foot to [daily.toml](../../examples/daily.toml). It takes over notifications, tray, wallpaper and OSD, and records clipboard history in memory.
- [Multiple hosts](../../examples/nix/multi-host/flake.nix) shares a clock. A laptop adds battery charge and a taller internal bar. A workstation hides the HDMI bar. `lib.recursiveUpdate` preserves adjacent fields but replaces a list as a whole. Plain `//` replaces whole top-level tables.
- [Switch shells](../../examples/nix/switch-shell/flake.nix) chooses one of two user services with `choose true` for SES or `choose false` for [Dux Shell](https://github.com/NixOS/nixpkgs/blob/278fc0985ac9e8660f513971a9192699f0b63dd1/pkgs/by-name/du/dux-shell/package.nix). The latter links the packaged [dms.service](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/assets/systemd/dms.service). On this pin [`pkgs.dms`](https://github.com/NixOS/nixpkgs/blob/278fc0985ac9e8660f513971a9192699f0b63dd1/pkgs/by-name/dm/dms/package.nix) is a media server. Keep your current DMS setup as a fallback and check [other startup entries](../getting-started/migration.md) before switching.

From `switch-shell`, run `nix build --no-link .#homeConfigurations.ses.activationPackage` to build the SES generation. Replace `ses` with `dms` to build the other one. Before using `home-manager switch --flake '.#ses'`, adapt the example account, home directory and state version to your setup.

In `home-bar` you can build a generation without activating it. Keep both files together.

```sh
nix eval --json .#homeConfigurations.demo.config.programs.ses.settings
nix build --no-link .#homeConfigurations.demo.activationPackage
```

### Import TOML and customize a build

This alternative `home.nix` imports the [read-only configuration](../../examples/read-only.toml). For your own file, pass `./ses.toml` to `builtins.readFile`. The optional package override retains some [debug information](https://doc.rust-lang.org/cargo/reference/profiles.html).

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
    settings = builtins.fromTOML (builtins.readFile "${ses}/examples/read-only.toml");
  };
}
```

### Export colors for other applications

This example uses the daily profile with manual startup and generates `ses/palette.css` from its colors. Omit `format` for JSON. [Custom templates](themes.md) support other applications. The builder must be able to run SES. Rebuild after changing colors, then reload the consuming application.

```nix
{ config, pkgs, ses, ... }:
let
  daily = import "${ses}/examples/nix/daily.nix" { inherit pkgs; };
in
{
  programs.ses = daily // {
    systemd = daily.systemd // { enable = false; };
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
