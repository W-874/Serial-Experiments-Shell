# Authentication boundaries

[简体中文](authentication.zh-CN.md) · [Architecture](architecture.md)

## Decisions before implementation

The bar owns services, layers and two session sockets. None of these can authorize a login. The list contract in ses-components is for extensions and has no role in authentication. Link the SES library for its scene primitives, CPU renderer, font fallback, theme resolution and bounded image decoder. No second toolkit, daemon subscription or extension process is required. Keep shared appearance in the v2 resolver, independent of layout. Keep credentials outside scenes, text metrics, theme exports and IPC. Only a mask reaches the renderer for hidden prompts.

Use [ext-session-lock-v1](https://wayland.app/protocols/ext-session-lock-v1), [SCTK](https://docs.rs/smithay-client-toolkit/0.21.1/smithay_client_toolkit/session_lock/) and [wayland-client](https://docs.rs/wayland-client/0.31.15/wayland_client/). The compositor is trusted to enforce exclusion, cover outputs with no client buffer and preserve a confirmed lock across client death. Submit opaque surfaces before confirmation. [niri](https://github.com/YaLTeR/niri/blob/main/src/handlers/mod.rs) can wait for these surfaces. Only the locked event permits a ready signal. A denied or revoked lock is an error. A layer window would give no such guarantee. Restore access through a trusted separate console if a replacement locker is unavailable.

Compare [swaylock](https://github.com/swaywm/swaylock/blob/master/pam.c) and [hyprlock](https://github.com/hyprwm/hyprlock/blob/main/src/auth/Pam.cpp) for conversation ownership. Use a disposable unprivileged worker for [Linux PAM](https://man7.org/linux/man-pages/man3/pam_conv.3.html), with a fixed service and real UID, one transaction per worker. Only the current worker may complete a lock. Keep PAM module delays and account checks. Treat disconnects, malformed responses, cancellation and crashes as failure. Trust the administrator's PAM stack, kernel, compositor, system libraries, NSS and the integrity of the session user. Same-UID code injection, a compromised compositor, privileged memory inspection and hostile PAM modules are outside this boundary. No signal unlock, grace period or debug password.

Use a fullscreen xdg toplevel in [Cage](https://github.com/cage-kiosk/cage) for login. [greetd](https://git.sr.ht/~kennylevinsen/greetd/tree/0.10.3/item/greetd/src/session/worker.rs) joins command arguments before shell evaluation. Protect each trusted argument and never derive commands from answers. Use [greetd_ipc](https://docs.rs/greetd_ipc/0.10.3/greetd_ipc/) types with bounded native-endian JSON framing. Follow the prompt sequence, cancel abandoned sessions and exit after StartSession succeeds so Cage relinquishes the seat. This acknowledges acceptance only. Compare [tuigreet](https://github.com/apognu/tuigreet) for user memory and [gtkgreet](https://git.sr.ht/~kennylevinsen/gtkgreet) for compositor ownership. The greeter runs as a separate account with administrator settings. Its writable state conveys a UI preference only. No user home, session configuration or private background is imported at the login screen.

NixOS owns [PAM rules](https://github.com/NixOS/nixpkgs/blob/278fc0985ac9e8660f513971a9192699f0b63dd1/nixos/modules/security/pam.nix) and [greetd](https://github.com/NixOS/nixpkgs/blob/278fc0985ac9e8660f513971a9192699f0b63dd1/nixos/modules/services/display-managers/greetd.nix). Home Manager can supply presentation settings only. Use disposable servers for protocol tests. A screenshot, a successful build and a real login exercise different properties.

## Review and reproduction

Inspect [lock dispatch](../../crates/lock/src/main.rs), [PAM ownership](../../crates/lock/src/pam.c), the [Wayland loop](../../crates/auth-ui/src/desktop.rs), [transaction channels](../../crates/auth-ui/src/conversation.rs), [greetd framing](../../crates/greeter/src/protocol.rs) and [session policy](../../crates/greeter/src/settings.rs) together. There is one explicit unlock site. It needs a confirmed protocol lock and acceptance from the current PAM conversation. A completion record alone is insufficient. The worker must also exit normally with status zero after authentication, account management, the final user check and pam_end. No lock grant comes through SES IPC.

Each attempt has separate channels and a cancellation flag. A reservation remains held while the worker finishes. A new visible prompt discards hidden type-ahead. A boot-time deadline includes suspend. Greeter handoff has a final acknowledgement from the event loop before StartSession. Once handed off, an ambiguous reply must never trigger an automatic retry. The Linux socket peer must be root. Input is limited to 480 UTF-8 bytes. Zeroization covers application-owned input and serialized answers, with no guarantee about all copies made by the keyboard stack, kernel or PAM modules. The lock and greeter disable core dumps. Static backgrounds stay in an in-process four-image cache. A completed image replaces its predecessor. It has a maximum long edge of 768 pixels. The decoder caps sources at 32 MiB, 8192 per side and 20 megapixels in binary units. Three sliding box passes per axis approximate Gaussian variance r(r+1).

The post-implementation review corrected premature loss of a clock frame on repeated configure, cancellation races and assumptions about the sticky Nix store directory. The dedicated PAM service must exist. Only a successful StartSession reply permits preference writes. Login backgrounds require administrator approval. No personal image export service is installed.

Run from a checkout in the test shell. The capture target accepts no credentials. It draws synthetic states with the production scene renderer. The VM target requires an x86-64 Linux builder with KVM. It boots real greetd and Cage and creates temporary test credentials inside the guest.

```sh
nix develop .#test
cargo build --locked -p ses-lock -p ses-greeter
cargo test --locked -p ses-auth-ui -p ses-lock -p ses-greeter
bash scripts/with-test-fonts.sh python3 scripts/test-auth.py --bin target/debug --shots renders/entry-live
SES_AUTH_SHOTS=renders/entry bash scripts/with-test-fonts.sh cargo test --release --locked -p ses-auth-ui --test appearance -- --ignored --nocapture
diff -qr assets/screenshots/auth renders/entry
nix build --no-link --print-out-paths .#authTests.x86_64-linux
```

The [VM test](../../nix/auth-test.nix) covers failed login, retry, desktop exit, remembered login, account switching, lock failure, successful unlock, timeout and client death. The [isolated Wayland test](../../scripts/test-auth.py) covers an unsupported registry, disconnection, refusal, scale, output changes and crash behavior. Do not run password experiments in your daily session.

## Measurements and release limits

One x86-64 release sample on 24 December 2026, with CPU rendering. The NixOS VM used a 1280 × 800 display and no image. The worker is absent at idle.

| Client | RSS (KiB) | PSS (KiB) | Threads | File descriptors |
| --- | ---: | ---: | ---: | ---: |
| Lock | 20780 | 14068 | 2 | 9 |
| Greeter | 16568 | 12057 | 2 | 10 |

In disposable sessions the time from spawning to receiving READY=1 was 10.2 ms on Sway and 88.9 ms on nested niri. This includes process startup. A Sway hotplug from 1366 × 768 to two screens with a 1920 × 1080 output at 1.25× raised RSS from 12256 to 24460 KiB. Both compositors observed zero process CPU ticks over two quiet seconds. This interval excludes a clock rollover. A 960 × 540 generated PNG took 43.45 ms for first decode and blur. An in-process hit averaged 0.79 µs across 100 lookups. A separate VM run took at most 53.9 ms from injecting Tab to capturing a changed screenshot, including the driver and PNG encoding. These are samples, not performance guarantees.

Keep release gated on testing a physical seat and suspend, multi-factor policies, different keyboard layouts and GPU hotplug. No measurements were taken on a ThinkPad X201, X230 or X280. The VM exercises a Sway user session. A physical niri login through Cage and ARM builds still need verification. Check the [recovery steps](../integration/authentication.md) before deployment.
