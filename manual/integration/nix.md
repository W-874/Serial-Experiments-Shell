# NixOS and Home Manager

[简体中文](nix.zh-CN.md) · [Installation](../getting-started/README.md) · [Configuration](../configuration/README.md) · [Compositors](compositors.md)

For a first try, run the package on its own. Use Home Manager to manage one account and NixOS to provide system defaults. The flake exports `packages.${system}.default` for `x86_64-linux` and `aarch64-linux`. The examples use Nix with `nix-command` and `flakes` enabled. The first run needs network access unless the sources and dependencies are cached.

## Try the package

Start in an [SES source checkout](../getting-started/README.md) at `v0.1.0`. These commands build the package and validate the example without starting a desktop service. Expect `OK` and the configuration path.

```sh
pkg=$(nix build .#default --no-link --print-out-paths)
"$pkg/bin/ses" check-config --config examples/standalone.toml
```

For a live trial, use a Wayland display with no SES instance. Run `"$pkg/bin/ses" daemon --read-only --config examples/standalone.toml`. No bar appears. In a second terminal in the checkout on the same display, run `nix run . -- open audio`. Press Esc, then run `nix run . -- quit` to release the trial instance. This profile leaves the existing bar, notification server and tray in place.

## Choose a complete flake

Each directory below is an independent consumer. Copy the entire directory, including `home.nix` where present. The four files directly under [examples/nix](../../examples/nix/) are reusable values for `programs.ses`.

| Goal | Consumer | What it declares |
| --- | --- | --- |
| Minimal flake | [minimal-flake](../../examples/nix/minimal-flake/flake.nix) | Forwards the two default packages. Run `nix build .#default` in its directory |
| Install only | [install-only](../../examples/nix/install-only/flake.nix) | NixOS installs `ses` without adding an XDG file or a unit |
| Manage a bar | [home-bar](../../examples/nix/home-bar/flake.nix) and [home.nix](../../examples/nix/home-bar/home.nix) | Standalone Home Manager installs fonts and a read-only bar. Start it manually |
| Run a daily shell | [daily-shell](../../examples/nix/daily-shell/flake.nix) | Home Manager inside NixOS manages the full profile and a user service |
| Share settings | [multi-host](../../examples/nix/multi-host/flake.nix) | Two Home Manager outputs share a clock and override the layout per host |
| Select a shell | [switch-shell](../../examples/nix/switch-shell/flake.nix) | Two alternative generations for one user, each declaring one shell startup service |

**Evaluate before deploying.** The sample account `demo`, its home directory and the two QEMU machine definitions let you evaluate whole configurations without access to a real host. Never switch your machine to either sample VM. Keep your existing hardware, boot, account and `stateVersion` declarations when integrating SES. The examples use `26.11` for new profiles. Updating packages does not require changing a state version.

## Start with standalone Home Manager

From the SES root, make a disposable copy outside your configuration repository. The following steps write only to the temporary directory and Nix's own storage. Subsequent relative example paths assume you stay in `home-bar`.

```sh
trial=$(mktemp -d)
cp -R examples/nix "$trial/"
cd "$trial/nix/home-bar"
nix flake lock
nix eval .#homeConfigurations.demo.activationPackage.drvPath
nix eval --json .#homeConfigurations.demo.config.programs.ses.settings
nix build --no-link .#homeConfigurations.demo.activationPackage
```

The first evaluation prints a derivation path ending in `.drv`. The second shows the merged settings, including `services.readOnly = true`. Building the generation validates the TOML on a native builder. It leaves your live account unchanged.

1. Open `flake.nix`. The [flake input](https://nix.dev/manual/nix/stable/command-ref/new-cli/nix3-flake.html) `ses.url` selects `github:W-874/Serial-Experiments-Shell/v0.1.0`. To pin a commit, replace `v0.1.0` with its full 40-character Git revision. In a clone containing the tag, `git rev-parse 'v0.1.0^{commit}'` resolves the commit even for an annotated tag. Keep `flake.lock` under version control.
2. The examples follow `ses/nixpkgs` and pin Home Manager to a matching revision. When adding SES to an existing flake, keep your host's own `nixpkgs` input and add `ses` to the arguments of `outputs`. By default SES builds with its own pin. To deliberately share your host's package set, set `inputs.ses.inputs.nixpkgs.follows` to `"nixpkgs"` **instead of** following `ses/nixpkgs` in the other direction.
3. For a package alone, put `ses.packages.${system}.default` in `home.packages` or `environment.systemPackages` where `ses` and `system` are in scope. For declarative settings, put `ses.homeManagerModules.default` in the `modules` list of `home-manager.lib.homeManagerConfiguration`. [Standalone Home Manager](https://nix-community.github.io/home-manager/nix-flakes/standalone.html) passes `ses` to the separate `home.nix` via `extraSpecialArgs` in this example.
4. To use the example as your first configuration, copy `home-bar` to a permanent location, set the architecture, output name, `home.username` and `home.homeDirectory` to match your account, and build the renamed output. Back up any existing `ses/config.toml` and choose one writer. In a Git flake, track the files you import. If you already have a home configuration, merge the SES declarations into it to preserve your other programs.

After applying your own reviewed configuration, run `ses check-config` and `ses daemon` from your Wayland session. [bar.nix](../../examples/nix/bar.nix) shows workspaces, clock, audio and battery with a separate `DP-1` layout. To start smaller, change the imported filename in `home.nix` to [minimal.nix](../../examples/nix/minimal.nix) for the clock or [panels.nix](../../examples/nix/panels.nix) for panels on demand. The latter allows device writes unless started with `--read-only`.

## NixOS and embedded Home Manager

Inspect the two NixOS outputs without activating either.

```sh
nix eval ../install-only#nixosConfigurations.demo.config.system.build.toplevel.drvPath
nix eval ../daily-shell#nixosConfigurations.demo.config.system.build.toplevel.drvPath
nix eval --json ../daily-shell#nixosConfigurations.demo.config.home-manager.users.demo.programs.ses.settings
```

- **NixOS**. Add `ses.nixosModules.default` to your `nixpkgs.lib.nixosSystem` modules and set `programs.ses.enable` to `true`. Only nonempty `settings` or an enabled unit create `/etc/xdg/ses/config.toml`. The optional service is a **user** unit available system-wide.
- **[Embedded Home Manager](https://nix-community.github.io/home-manager/nix-flakes/nixos.html)**. Include `home-manager.nixosModules.home-manager` once. Import `ses.homeManagerModules.default` inside the target user's module and set that user's `programs.ses`. The example passes `ses` through the enclosing flake function. For a separate module file use `home-manager.extraSpecialArgs`. No system SES module is required.
- **File precedence**. Home Manager always manages `$XDG_CONFIG_HOME/ses/config.toml` (usually `~/.config/ses/config.toml`) when enabled. Manual startup reads the explicit `--config` path or the first user or system XDG file. SES never merges the files. The NixOS unit uses the system file explicitly and skips startup if `%E/ses/config.toml` exists in the user's configuration directory. A Home Manager unit of the same name takes precedence. Avoid enabling two startup routes.

## Map TOML to module options

Both module outputs have a `.ses` alias. The following options live under `programs.ses`. See the [shared definitions](../../nix/common.nix), [NixOS module](../../nix/nixos.nix) and [Home Manager module](../../nix/home-manager.nix).

| Option | Default | Effect when enabled or set |
| --- | --- | --- |
| `enable` | `false` | Installs the package and applies the module |
| `package` | SES default for `pkgs.stdenv.hostPlatform.system` | Selects the package for installation, service and native validation. Must supply `bin/ses` |
| `settings` | `{}` | TOML-compatible attribute set. SES supplies omitted defaults |
| `extraPackages` | `[]` | Installs tools, for example `pkgs.foot` for terminal entries |
| `fontPackages` | `[]` | Installs fonts and Fontconfig tools. Home Manager then enables font discovery by default. Select families under `settings.theme` |
| `systemd.enable` | `false` | Declares `ses.service` in the user manager |
| `systemd.target` | `"graphical-session.target"` | User session target to start and stop the service |
| `integrations.networkManager.enable` | `false` | NixOS only. Sets `networking.networkmanager.enable` by default |
| `integrations.bluetooth.enable` | `false` | NixOS only. Sets `hardware.bluetooth.enable` by default |
| `integrations.upower.enable` | `false` | NixOS only. Sets `services.upower.enable` by default |

Explicit system policy wins over integration defaults. Check existing network configuration before changing providers. Showing a module in SES has no effect on host service selection. Audio needs PulseAudio or a compatible PipeWire server. The daily profile also expects session and system D-Bus, an external Wi-Fi agent and a working external locker. See [runtime dependencies](../getting-started/README.md).

For example, this TOML specifies a read-only clock and volume bar with a taller bar on one output.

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

The following complete replacement for `home.nix` generates equivalent settings. Lists use spaces between elements. Preserve case and quote output names. Substitute a name from `ses stats`.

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

Nix checks the value shape. The native build uses `ses check-config` for [field names, limits and assets](../configuration/README.md). When a cross-builder cannot execute the target program it only generates TOML. Validate the installed path on the target with `ses check-config --config /etc/xdg/ses/config.toml` or the corresponding user path. Use Nix paths for public assets that must exist in the sandbox. Paths, file contents and settings can enter the Nix store. Keep credentials and private images out of it.

## Reuse TOML or customize a build

This alternative `home.nix` imports the [read-only profile](../../examples/read-only.toml) directly. To import your own file, replace the argument of `builtins.readFile` with `./ses.toml` and put it beside `home.nix`. The optional package override asks [Cargo](https://doc.rust-lang.org/cargo/reference/profiles.html) to retain limited debug information and disables stripping for this build. Omit `package` to keep the release defaults.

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

## Prepare the daily profile and export colors

Review [daily.nix](../../examples/nix/daily.nix) and [daily.toml](../../examples/daily.toml) before enabling them. They select a complete bar, launcher, wallpaper, OSD, tray, notifications, **in-memory clipboard history** and device controls. The Nix profile adds fonts, foot, Mocha colors and autostart. To build the profile with **manual startup**, use the following `home.nix`. Starting this configuration can still take over desktop roles. Use a dedicated test login.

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

The CSS comes from the same validated file. Omit `format` for JSON or use a [template for another application](themes.md). Export requires a builder that can execute SES and runs no application reload hooks. Regenerate through Nix after changing the palette.

## Share settings across hosts

```sh
nix eval --json ../multi-host#homeConfigurations.laptop.config.programs.ses.settings
nix eval --json ../multi-host#homeConfigurations.workstation.config.programs.ses.settings
```

Both outputs inherit the read-only clock. The laptop adds a battery and sets `eDP-1` to height 30. The workstation omits the battery and hides the bar on `HDMI-A-1`. The example uses `lib.recursiveUpdate` to replace only the nested fields specified by each host. A list such as `bar.right` is replaced as a whole. Plain `//` replaces entire top-level tables and can discard sibling settings.

## Choose one startup path

- **Compositor**. Leave `systemd.enable` false. In niri, merge the startup line and desired bindings from [niri.kdl](../../examples/compositors/niri.kdl) into the existing configuration, resolving shortcut conflicts. Ensure `ses` is on the compositor's PATH. Prefer this route for concurrent displays under one account or sessions without a systemd user target.
- **User service**. Keep the bindings and omit `spawn-at-startup "ses" "daemon"`. The target pulls in `ses.service` via `WantedBy`. `PartOf` ties its lifetime to that target, and startup is ordered after `graphical-session-pre.target`. Set `systemd.target` to the actual user target your session starts and stops. The module does not create a compositor session.

`WAYLAND_DISPLAY` must reach the user manager before the target starts. Check the display and `XDG_RUNTIME_DIR` in the intended session. If a custom niri session does not import its environment, the following commands are for that login alone. Pass only variables set by that session. Avoid changing a shared manager from a nested display or a temporary bus.

```sh
dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_CURRENT_DESKTOP PATH NIRI_SOCKET
systemctl --user start ses.service
systemctl --user status ses.service
ses stats
```

The unit sets an absolute `SES_SYSTEMD_RUN` path and keeps helpers under `KillMode=control-group`. Direct application and terminal launches use separate transient services in `app.slice` with `ExitType=cgroup`. They receive selected session, display, input and locale variables, survive an SES restart and are collected on exit. Use [systemd-run 254 or newer](https://www.freedesktop.org/software/systemd/man/latest/systemd-run.html) for `--expand-environment=no`. D-Bus activation stays with the bus. Outside a service SES can launch directly in a separate process group. A session supervisor may still terminate applications at logout.

## Switch between SES and DMS

In the [switchable consumer](../../examples/nix/switch-shell/flake.nix), `choose true` imports the SES daily profile. `choose false` selects [Dux Shell from the pinned nixpkgs](https://github.com/NixOS/nixpkgs/blob/278fc0985ac9e8660f513971a9192699f0b63dd1/pkgs/by-name/du/dux-shell/package.nix) and links its packaged [dms.service](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/assets/systemd/dms.service) into the user configuration and `graphical-session.target.wants`. On this pin, [`pkgs.dms` is a media server](https://github.com/NixOS/nixpkgs/blob/278fc0985ac9e8660f513971a9192699f0b63dd1/pkgs/by-name/dm/dms/package.nix). Keep your existing DMS module and version in the fallback branch if they differ. All selection happens in the consumer.

```sh
nix eval ../switch-shell#homeConfigurations.ses.activationPackage.drvPath
nix eval ../switch-shell#homeConfigurations.dms.activationPackage.drvPath
```

1. Save your existing generation, compositor bindings and startup entries. Verify a separate terminal shortcut, trusted locker, idle handling and authentication agents. Test in a separate account. A second display can share the same session bus and user manager.
2. Keep DMS running for a read-only panels trial. Before a full handover, check for independent system-wide services, compositor commands, notification activation, tray hosts, wallpaper, clipboard capture and duplicate OSD providers. Selecting a generation cannot turn these off elsewhere.
3. In the test configuration select one output, `ses` or `dms`, for the same account. Start a clean test session with that generation. Check the chosen user unit and test shortcuts. For SES, inspect `ses stats`, `ses get notifications` and `ses get tray`. Keep your previous login available.
4. To revert, stop the test unit with `systemctl --user stop ses.service` or use `ses quit` for a foreground trial. Restore the previous generation and its bindings. Verify notifications, tray, locker and agents. Exiting SES discards its clipboard and notification histories. See the [migration checklist](../getting-started/migration.md).

## Apply, update and recover

- **Apply**. In your own reviewed flake, build the selected activation package or NixOS `config.system.build.toplevel` first. For a standalone configuration named after your user, `home-manager switch --flake .` activates it. For a real NixOS configuration named after the host, `sudo nixos-rebuild switch --flake .` applies the whole system, including embedded Home Manager. These commands change the live configuration. Keep them out of the sample directories.
- **Regenerate**. Edit the Nix source or imported TOML, rebuild and apply. Avoid editing the immutable generated link. SES watches link replacement. Both modules declare reload triggers. Check the result with `ses reload` or `systemctl --user reload ses.service`, then `ses stats`. An invalid reload leaves the previous valid settings active. Restart after changing the executable, environment or chosen configuration path.
- **Update**. To leave a pinned revision, first change the input to another reviewed tag or commit. Run [`nix flake update ses`](https://nix.dev/manual/nix/stable/command-ref/new-cli/nix3-flake-update.html) in the consumer and review `git diff -- flake.nix flake.lock`. Following `ses/nixpkgs` can update other packages too. Build before deploying.
- **Recover**. Restore the previous source and lock file together. On [standalone Home Manager](https://nix-community.github.io/home-manager/usage/rollbacks.html) check `home-manager generations` and use `home-manager switch --rollback` for the preceding generation on the version used here. On [NixOS](https://nixos.org/manual/nixos/stable/) select an earlier boot generation or use `sudo nixos-rebuild switch --rollback` only if you intend to roll back the whole system. Verify your fallback before garbage collection.

## Check the examples and diagnose failures

From a Git checkout of SES, the first command evaluates temporary copies of all six consumers and the manual's Nix examples using the local source and real Home Manager. It never activates a generation. Add `--published` to use the release tag instead, `--offline` when all inputs are cached, or `--binary result/bin/ses` to validate evaluated settings with an existing binary.

```sh
python3 scripts/check-nix-examples.py
nix flake check --no-write-lock-file
```

The second command also **builds** the local system's checks. The [module check](../../nix/check.nix) uses NixOS and a small typed Home Manager interface. It checks the four reusable profiles, generated TOML, service settings and theme export. Evaluation alone does not test login, physical hardware or application startup.

| Symptom | Check and recovery |
| --- | --- |
| Unknown option or missing attribute | Use `nix eval --show-trace` with the failing output. Check the module scope, architecture, pins and files tracked by Git |
| Build fails | Read `nix log` for the failed derivation. Check the reported field and verify all public assets are accessible to the builder |
| Unit skipped or repeatedly exits | Inspect `systemctl --user cat ses.service` and `journalctl --user -u ses.service -b -n 50`. Check the session target, display environment, user file and competing instance. Redact personal data before sharing |
| Config changed but UI did not | Check `ses check-config`, compare its path with `ExecStart` and verify the active generation. See [troubleshooting](../getting-started/troubleshooting.md) |
