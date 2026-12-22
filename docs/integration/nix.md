# SES with Nix

[简体中文](nix.zh-CN.md) · [Configuration fields](../configuration/README.md) · [Compositors](compositors.md)

Use the package alone to try SES, Home Manager for one account, or NixOS for system defaults. SES exports packages for `x86_64-linux` and `aarch64-linux`. The commands here use Nix with the `nix-command` and `flakes` features. They do not activate a generation.

## Try a checkout

Run from the SES root. The first two commands work without a graphical session. The third starts a foreground process on your current Wayland display. The standalone example adds no bar and leaves notification and tray ownership alone. First check that there is no other SES on that display.

```sh
nix run . -- check-config --config examples/standalone.toml
pkg=$(nix build .#default --no-link --print-out-paths)
"$pkg/bin/ses" daemon --read-only --config examples/standalone.toml
```

In a second terminal in the checkout, run `nix run . -- open audio`, press Esc to return to the terminal, then `nix run . -- quit`. For a managed service, use `systemctl --user stop ses.service` to stop it.

## Choose a module

In the **consumer** flake, add an input pointing at your Git checkout. Replace the example path. Use a committed revision so another machine can reproduce the source. For a shared repository, use its accessible Git URL instead. The `follows` line shares the consumer's nixpkgs version. Omit it to use SES's tested pin, particularly with older system channels. Append `?ref=BRANCH` to a remote Git URL, substituting the branch containing this guide.

```nix
inputs.ses.url = "git+file:///src/Serial-Experiments-Shell";
inputs.ses.inputs.nixpkgs.follows = "nixpkgs";
```

Accept `ses` in `outputs = { self, nixpkgs, ses, ... }:` alongside existing inputs. For package-only use, add `ses.packages.${system}.default` to `home.packages` or `environment.systemPackages` where both variables are in scope. For configuration, extend **one** existing module list with the corresponding block. Both module outputs also have a `.ses` alias.

**Home Manager** — in `home-manager.lib.homeManagerConfiguration`, keep your existing `pkgs` and account details. This imports the clock example. It writes a file but does not enable autostart.

```nix
modules = [
  ./home.nix
  ses.homeManagerModules.default
  ({ pkgs, ... }: {
    programs.ses = import "${ses}/examples/nix/minimal.nix" { inherit pkgs; };
  })
];
```

With Home Manager embedded in NixOS, put the module in `home-manager.users.dev.imports = [ ses.homeManagerModules.default ];` and set `home-manager.users.dev.programs.ses` instead. Replace `dev` with the account name. No SES system module is required.

**NixOS** — in `nixpkgs.lib.nixosSystem`, keep the existing host setup. This example makes read-only panels available through an opt-in user service. For package-only installation, keep just `programs.ses.enable = true;`.

```nix
modules = [
  ./configuration.nix
  ses.nixosModules.default
  {
    programs.ses = {
      enable = true;
      systemd.enable = true;
      settings = {
        bar.enable = false;
        services.readOnly = true;
      };
    };
  }
];
```

Home Manager always manages `$XDG_CONFIG_HOME/ses/config.toml` (usually `~/.config/ses/config.toml`) when enabled. Back up any existing file and choose one writer. NixOS writes `/etc/xdg/ses/config.toml` only for nonempty settings or an enabled service. Without `--config`, SES reads the first user or system XDG file it finds. It never merges those files. The NixOS service skips startup when the user file exists. A Home Manager unit of the same name takes precedence.

## Select a working configuration

Each file in [examples/nix](../../examples/nix/) returns the value of `programs.ses`. Change just the imported filename above.

| File | What starts |
| --- | --- |
| [minimal.nix](../../examples/nix/minimal.nix) | Clock only, manual start |
| [bar.nix](../../examples/nix/bar.nix) | Read-only workspaces, clock, audio and battery, with a DP-1 override, manual start |
| [panels.nix](../../examples/nix/panels.nix) | Standalone panels, manual start. Add read-only mode for a trial |
| [daily.nix](../../examples/nix/daily.nix) | User service, Mocha colors, terminal, fonts, tray, notifications, clipboard history, wallpaper, OSD and device control |

For the full profile, review [daily.toml](../../examples/daily.toml) first. Test in a separate session, then retire duplicate bars, notification daemons, tray watchers, clipboard managers and wallpaper services selectively. Preserve the compositor, lock program, audio server and system authentication agents. Keep an earlier generation for [rollback](../getting-started/migration.md). To try the complete profile without autostart, replace the anonymous module above with this one.

```nix
({ pkgs, ... }: {
  programs.ses = (import "${ses}/examples/nix/daily.nix" { inherit pkgs; }) // {
    systemd.enable = false;
  };
})
```

| Under `programs.ses` | Default and effect |
| --- | --- |
| `enable` | `false`. Install the program and apply the module |
| `package` | SES package for the host platform. Overrides must provide `bin/ses` |
| `settings` | `{}`. TOML-compatible attribute set. Omitted fields use executable defaults |
| `extraPackages` | `[]`. Additional tools such as `pkgs.foot` |
| `fontPackages` | `[]`. Installs fonts and Fontconfig tools if nonempty. Home Manager then enables font discovery by default |
| `systemd.enable` | `false`. Install the user unit |
| `systemd.target` | `"graphical-session.target"`. Set this to your session's user target |
| `integrations.{networkManager,bluetooth,upower}.enable` | NixOS only, each `false`. Set the corresponding service default to true. Explicit system policy wins |

Use `settings = builtins.fromTOML (builtins.readFile ./ses.toml);` to reuse TOML. Module visibility and system services are separate. Removing a bar entry changes layout. Setting `settings.modules.bluetooth = false;` disables that SES feature. Asset paths such as `settings.wallpaper.image = ./public.png;` enter the Nix store. Use only public material. Never put credentials, private images or personal data in store inputs.

## Session and application lifetime

Choose either compositor autostart or the user unit. For niri, merge the bindings from [niri.kdl](../../examples/compositors/niri.kdl) into the existing config. Omit its daemon startup when using systemd. The SES modules never edit compositor settings. If one account has concurrent independent displays, prefer a foreground daemon per compositor over a shared service.

The unit requires `WAYLAND_DISPLAY` in the user manager before the selected target starts. For a custom session, run the following inside the intended display if its session manager does not already import these variables. Pass only variables used by your session. Never import a temporary test bus.

```sh
dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_CURRENT_DESKTOP PATH NIRI_SOCKET
systemctl --user start ses.service
```

The supplied unit keeps `KillMode=control-group` for SES helpers. For direct application launches it sets the absolute `SES_SYSTEMD_RUN` path. Use systemd 254 or newer for `--expand-environment=no`. Desktop actions and terminal launches use independent transient services in `app.slice` with `ExitType=cgroup`. They inherit the user manager environment plus selected display, locale, input and session variables. They survive an SES restart and their units are collected after the processes exit. An ambiguous failure is reported without launching a second copy. D-Bus activation stays with the bus. Outside a user service, SES can launch directly into a separate process group and reap children. An enclosing session supervisor may still stop its entire group at logout.

After applying changes through your normal deployment process, use `ses reload` or `systemctl --user reload ses.service`. SES watches the chosen file, including link replacement, and retains the previous valid settings on a failed reload. Restart after changing the executable, environment or configuration path.

## Export without starting SES

In a Home Manager module with `ses` in scope, reuse the installed configuration source. The following generates an example CSS fragment. Include it from the destination application if it accepts the syntax.

```nix
({ config, pkgs, ... }: {
  xdg.configFile."ses/palette.css".source = ses.lib.exportTheme {
    inherit pkgs;
    package = config.programs.ses.package;
    configFile = config.xdg.configFile."ses/config.toml".source;
    format = "css";
  };
})
```

Omit `format` for JSON or replace the `format` line with `template = "${ses}/examples/themes/foot.ini.tmpl";`. See [formats and templates](themes.md). The helper returns a store file. It runs no reload hooks.

Nix checks TOML-compatible shapes. The native build runs the same `ses check-config` parser used by the CLI for field names, values and asset validation. This avoids a second option schema. If the builder cannot execute the target binary, the module only generates TOML. Run `ses check-config --config /etc/xdg/ses/config.toml` on the target or substitute the user path. Theme export requires executing SES and rejects that cross build at evaluation. Generate the fragment with native `pkgs` and a matching native SES version.

## Pin, test and recover

In the consumer flake, commit `flake.lock` alongside the input. To pin an exact Git revision, append `?rev=<full-commit>` to the Git URL. To track new revisions, remove the fixed revision, run `nix flake update ses`, inspect `git diff -- flake.lock` and test before deployment. For rollback restore the previous input and lock file together and rebuild, or select a previous generation with your usual deployment tool. Replace `dev` and `host` and run the applicable command.

```sh
nix build --no-link --show-trace .#homeConfigurations.dev.activationPackage
nix build --no-link --show-trace .#nixosConfigurations.host.config.system.build.toplevel
```

In the **SES** checkout, these checks exercise both module interfaces, generated profiles, unit settings, and JSON, CSS and template export. Set `system` to the local architecture. The default check uses real NixOS and a small typed Home Manager interface. To exercise actual Home Manager, add the second block to a consumer flake's outputs with the named inputs in scope. Both checks avoid activation.

```sh
system=x86_64-linux
out=$(nix build --no-link --print-out-paths ".#checks.$system.modules")
nix run . -- check-config --config "$out/profiles/daily.toml"
```

```nix
checks.${system}.ses-home-manager = import "${ses}/nix/check.nix" {
  inherit system;
  self = ses;
  nixpkgs = ses.inputs.nixpkgs;
  homeManager = home-manager;
};
```

- **Evaluation fails.** Run `nix flake show --show-trace`. Check module placement, input revisions, architecture and files missing from Git.
- **Build fails.** Read `nix log` for the failing derivation. Compare the reported field with the [reference](../configuration/README.md). Check asset paths and sandbox access.
- **Service is skipped or exits.** Inspect `systemctl --user status ses.service`, `systemctl --user cat ses.service` and `journalctl --user -u ses.service -b -n 50`. Check the selected target, display environment and competing user file. Remove private values before sharing diagnostics.
