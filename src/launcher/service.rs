//! A process group alone does not survive a systemd service restart.
//! Ask the user manager to perform exec itself, before the application
//! can fork. A failed or ambiguous request must never be replayed locally.
use super::{exec::resolve, reap};
use rustix::rand::{GetRandomFlags, getrandom};
use std::{
    env, fs,
    path::PathBuf,
    process::{Command, Stdio},
};

fn user_service(cgroups: &str) -> bool {
    cgroups.lines().any(|line| {
        let Some((_, path)) = line
            .split_once("::")
            .or_else(|| line.split_once(":name=systemd:"))
        else {
            return false;
        };
        let mut units = path
            .split('/')
            .skip_while(|unit| !(unit.starts_with("user@") && unit.ends_with(".service")));
        units.next();
        units.any(|unit| unit.ends_with(".service"))
    })
}

fn unit_name(id: &str, nonce: u64) -> String {
    let name: String = id
        .trim_end_matches(".desktop")
        .chars()
        .take(80)
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("app-ses-{name}-{nonce:016x}.service")
}

// systemd-run reads values from its environment, never from command-line
// assignments. Preserve session overrides without exporting arbitrary
// service secrets. The user manager supplies its own login environment.
fn session_key(key: &str) -> bool {
    key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        && (matches!(
            key,
            "HOME"
                | "PATH"
                | "LANG"
                | "LANGUAGE"
                | "WAYLAND_DISPLAY"
                | "DISPLAY"
                | "XAUTHORITY"
                | "DBUS_SESSION_BUS_ADDRESS"
                | "SWAYSOCK"
                | "I3SOCK"
                | "NIRI_SOCKET"
                | "HYPRLAND_INSTANCE_SIGNATURE"
                | "GTK_IM_MODULE"
                | "QT_IM_MODULE"
                | "XMODIFIERS"
                | "SSH_AUTH_SOCK"
                | "PULSE_SERVER"
                | "PIPEWIRE_REMOTE"
                | "PIPEWIRE_RUNTIME_DIR"
        ) || key.starts_with("LC_")
            || (key.starts_with("XDG_") && key != "XDG_ACTIVATION_TOKEN"))
}

pub(super) fn start(cmd: &mut Command, id: &str, token: Option<&str>) -> Result<(), &'static str> {
    let runner = match env::var_os("SES_SYSTEMD_RUN") {
        Some(path) => PathBuf::from(path),
        None if fs::read_to_string("/proc/self/cgroup").is_ok_and(|s| user_service(&s)) => {
            resolve("systemd-run").ok_or("用户服务找不到 systemd-run")?
        }
        None => return reap::spawn(cmd, token).map_err(|_| "应用启动失败，请检查程序和工作目录"),
    };
    if !runner.is_absolute() {
        return Err("systemd-run 需要绝对路径");
    }
    let mut nonce = [0; 8];
    if !matches!(getrandom(&mut nonce[..], GetRandomFlags::empty()), Ok(8)) {
        return Err("无法分配应用服务名称");
    }
    let mut launch = Command::new(runner);
    launch.args([
        "--user", "--quiet", "--no-ask-password", "--collect", "--slice=app.slice",
        "--description=SES application", "--service-type=exec", "--property=ExitType=cgroup",
        "--property=TimeoutStartSec=10s", "--property=StandardOutput=null",
        "--property=StandardError=null",
        if token.is_some() {
            "--property=UnsetEnvironment=SES_SYSTEMD_RUN WAYLAND_SOCKET DESKTOP_STARTUP_ID"
        } else {
            "--property=UnsetEnvironment=SES_SYSTEMD_RUN WAYLAND_SOCKET DESKTOP_STARTUP_ID XDG_ACTIVATION_TOKEN"
        },
        "--expand-environment=no", "--same-dir",
    ]).arg(format!("--unit={}", unit_name(id, u64::from_ne_bytes(nonce))));
    if let Some(token) = token {
        launch
            .env("XDG_ACTIVATION_TOKEN", token)
            .arg("--setenv=XDG_ACTIVATION_TOKEN");
    }
    if let Some(dir) = cmd.get_current_dir() {
        launch.current_dir(dir);
    }
    for (key, _) in env::vars_os() {
        if let Some(key) = key.to_str().filter(|key| session_key(key)) {
            launch.arg(format!("--setenv={key}"));
        }
    }
    let status = launch
        .arg("--")
        .arg(cmd.get_program())
        .args(cmd.get_args())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if status.is_ok_and(|s| s.success()) {
        Ok(())
    } else {
        Err("独立启动失败，请检查用户服务、程序与工作目录")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_detection_and_unmanaged_fallback() {
        assert!(user_service(
            "0::/user.slice/user-1.slice/user@1.service/app.slice/ses.service"
        ));
        assert!(user_service(
            "1:name=systemd:/user@1.service/custom.service/delegated"
        ));
        for group in [
            "0::/",
            "0::/user@1.service/app.slice/foo.scope",
            "0::/system.slice/other.service",
        ] {
            assert!(!user_service(group));
        }
    }

    #[test]
    fn unit_names_are_bounded_unique_and_not_options() {
        assert_eq!(
            unit_name("a/中-%@.desktop", 1),
            "app-ses-a_____-0000000000000001.service"
        );
        assert_ne!(unit_name("test", 0), unit_name("test", 1));
        assert!(unit_name(&"a".repeat(512), 0).len() < 256);
        assert!(session_key("WAYLAND_DISPLAY"));
        assert!(session_key("XDG_RUNTIME_DIR"));
        for name in [
            "XDG_ACTIVATION_TOKEN",
            "XDG_KEY=value",
            "SES_SYSTEMD_RUN",
            "NOTIFY_SOCKET",
            "MY_SECRET",
        ] {
            assert!(!session_key(name));
        }
    }
}
