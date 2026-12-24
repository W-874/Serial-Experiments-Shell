# Locking and signing in

[简体中文](authentication.zh-CN.md) · [Manual](../README.md) · [NixOS and Home Manager](nix.md) · [Security boundaries](../development/authentication.md)

Use `ses-lock` to protect a running desktop when you step away. Use `ses-greeter` to sign in after boot. Each runs independently, even without the SES bar. You can keep your current login manager if all you need is a lock screen.

![Idle clock over a blurred test landscape](../../assets/screenshots/auth/idle.png)

The visual tests generate this landscape. See also the [running lock](../../assets/screenshots/auth-vm/masked.png) and [login screen](../../assets/screenshots/auth-vm/login-prompt.png) in a virtual machine. Keep a working login and recovery route while evaluating this development branch.

## Try the lock first

Check for `ext_session_lock_manager_v1` with `wayland-info | grep ext_session_lock_manager_v1`. Confirm that you can sign in on another virtual console. A missing PAM service can leave you locked out even when the compositor accepts the lock.

On NixOS add this input to your existing flake, or update the source of your current input. Import the system module once.

```nix
inputs.ses.url = "github:W-874/Serial-Experiments-Shell/codex/ses-authentication";
```

```nix
{ inputs, ... }:
{
  imports = [ inputs.ses.nixosModules.default ];
  programs.ses.lock.enable = true;
}
```

The [standalone lock module](../../examples/nix/authentication/lock.nix) expects `inputs` through `specialArgs`. It installs the client, PAM service and an on-demand user unit. Leave `programs.ses.enable` off for a lock-only installation. Building `nix build .#ses-lock` gives you the package alone. On other Linux distributions run `cargo build --release --locked -p ses-lock` at the repository root and install `target/release/ses-lock`. In addition to the [shell build dependencies](../development/README.md), install a C compiler, Linux-PAM development files and pkg-config. Run as an ordinary user. The client rejects root.

On other distributions ask the administrator to install `/etc/pam.d/ses-lock` following the distribution’s locker policy. For instance, systems with Debian’s shared PAM files and local passwords can include the existing stacks below. Check local account and multi-factor requirements first. Keep the other PAM services intact.

```text
@include common-auth
@include common-account
```

Run `ses-lock` in your Wayland session. Start typing to enter the first character immediately. Tab or a click reveals the field. Use arrow keys, Home, End, Backspace and Delete to edit. Enter submits and Esc clears and cancels. Passwords have no copy, paste, drag and drop or external input method. The field warns about Caps Lock. Click another monitor to move the only active field there.

Inside the existing niri `binds` section add this shortcut. Test it before removing a previous hyprlock binding.

```kdl
Mod+L { spawn "ses-lock"; }
```

## Idle and suspend

The on-demand NixOS service needs `WAYLAND_DISPLAY` in your user systemd environment. Test `systemctl --user start ses-lock.service` first. Merge the events below into your existing swayidle command. The third event handles logind lock requests.

```sh
swayidle -w timeout 300 'systemctl --user start ses-lock.service' \
  before-sleep 'systemctl --user start ses-lock.service' \
  lock 'systemctl --user start ses-lock.service'
```

The `Type=notify` unit waits for compositor confirmation. Other supervisors can watch standard output from `ses-lock --ready` for a line containing only `locked`. The process stays in the foreground until unlock. Sleep delay inhibitors have a system time limit. Verify the actual resume screen before relying on this arrangement. The bar sends lock requests to logind, which needs a listener. The client leaves logind’s `LockedHint` unchanged, so the bar can report an unconfirmed request.

## Appearance

Merge the fields you want into `~/.config/ses/config.toml`, or use `ses-lock --config PATH`. Settings apply at the next lock.

```toml
version = 2
theme.preset = "tokyo-night"
authentication.clock.format = "%H:%M"
authentication.clock.size = 96
authentication.clock.showDate = false
authentication.input.width = 320
authentication.input.height = 42
authentication.input.alwaysVisible = false
authentication.input.timeout = 30
authentication.wallpaper.blur = 32
authentication.wallpaper.dim = 0.35
```

For Home Manager import `inputs.ses.homeManagerModules.default` and merge these settings into the existing configuration. If you installed the lock through NixOS, you can skip the second installation. The [standalone Home Manager example](../../examples/nix/authentication/home.nix) installs the user client. The system administrator still provides PAM.

```nix
programs.ses.settings = {
  version = 2;
  theme.preset = "tokyo-night";
  authentication.input.timeout = 30;
  authentication.wallpaper = { blur = 32; dim = 0.35; };
};
```

Set `alwaysVisible = true` to keep the field visible. The timeout clears input and cancels an unfinished challenge after the specified number of seconds. Use `blur = 0` to turn off blur and `dim = 0` to retain brightness. All [built-in palettes](palettes.md) work. The lock follows [desktop wallpaper selection](../modules/display.md), including global and per-output copies saved by `ses wallpaper set`. A system rebuild leaves those files in user data. Images fill the screen with cropping. If the image cannot load, the theme supplies a solid color. See the [field reference](../configuration/fields.md).

## Install the login screen

Check console login and recovery first. NixOS uses the same system module, with no bar or lock required. Disable your previous display manager in your own configuration and remove any conflicting greetd `default_session` declaration before switching. For a trial, use the repository’s VM test.

```nix
{ inputs, ... }:
{
  imports = [ inputs.ses.nixosModules.default ];
  programs.niri.enable = true;
  services.ses.greeter = {
    enable = true;
    defaultSession = "niri";
    rememberUser = true;
    rememberSession = false;
    theme.preset = "ses";
    authentication.input.timeout = 30;
  };
}
```

The [two-session example](../../examples/nix/authentication/greeter.nix) enables niri and offers Sway. Under greetd, the separate greeter account runs Cage. Cage exits before greetd starts the user desktop. SES creates one fullscreen login window. Cage controls output placement and may mirror displays.

On other Linux systems install greetd, Cage and the target desktop. Build with `cargo build --release --locked -p ses-greeter` and install the binary at `/usr/local/bin/ses-greeter`. Have the administrator create `/etc/ses/greeter.toml`. Adjust the paths for the installed sessions and remove unavailable entries.

```text
defaultSession = "niri"
rememberUser = true
rememberSession = false
discover = false

[sessions]
niri = ["/usr/bin/niri-session"]
sway = ["/usr/bin/sway"]
```

Verify with `ses-greeter --config /etc/ses/greeter.toml --check`. Root must own the configuration and session executables. Ordinary users must have no write access to their directories. Create the preference directory with `install -d -m 0700 -o greeter -g greeter /var/lib/ses-greeter`. Substitute your distribution’s greeter account consistently. Back up `/etc/greetd/config.toml`, keep the terminal and PAM settings and replace only the default frontend.

```text
[default_session]
command = "/usr/bin/cage -- /usr/local/bin/ses-greeter"
user = "greeter"
```

At first login type your username and press Enter, then follow the prompts. Next time you can start entering the remembered account’s password. Esc returns to the username field. F2 opens session selection. Use the arrows and Enter to choose an administrator-defined session. When `discover` is omitted, the standalone Linux policy also searches system Wayland session directories. The NixOS module defaults to explicit entries. Usernames accept letters, numbers, dot, underscore, hyphen and @. A dot or hyphen cannot come first.

Set `rememberUser = false` to stop remembering the account or `rememberSession = true` to remember the desktop. Preferences go into `/var/lib/ses-greeter/last` only once greetd accepts the start request. The desktop can still fail later. Remove that file while the greeter is stopped to forget earlier preferences.

The login screen reads neither your personal desktop settings nor your private wallpaper. On NixOS set `services.ses.greeter.wallpaper = "/etc/ses/login.png";` for a system image. Elsewhere put `wallpaper = "/etc/ses/login.png"` and `appearance = "/etc/ses/appearance.toml"` above `[sessions]` in the policy file. Use the same v2 appearance fields shown earlier. Choose a root-owned image readable by the greeter. Nix paths can copy files into the normally public store. Keep private photos out of the login configuration.

## Troubleshooting and recovery

- **The lock does not respond.** Check `journalctl --user -u ses-lock`, keyboard layout and Caps Lock. Inspect system PAM logs for `ses-lock`. Verify the service name, account expiry and distribution PAM helpers. Fingerprint, U2F and hardware token prompts depend on system PAM policy. Physical hardware testing is pending.
- **Login returns to the greeter.** From a virtual console check `journalctl -b -u greetd`, Cage seat access, the default session path and the desktop startup logs. Running the frontend from a regular terminal will lack the greetd socket.
- **The lock client crashed.** A confirmed lock can continue hiding all screens. Killing a process cannot be relied on for recovery. Sign in on a separate TTY and identify the graphical session with `loginctl list-sessions`. If your compositor cannot replace the locker, `loginctl terminate-session ID` is a last resort that loses unsaved work in that session.
- **Rollback.** Restore your old hyprlock binding and idle commands before uninstalling the lock module. From a TTY restore your greetd backup, or boot the previous NixOS generation and restore the old display manager. Restarting a display manager can destroy unsaved work.
