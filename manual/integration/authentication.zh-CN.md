# 锁屏与登录

[English](authentication.md) · [手册](../README.zh-CN.md) · [NixOS 与 Home Manager](nix.zh-CN.md) · [安全边界](../development/authentication.zh-CN.md)

离开电脑时想锁住当前桌面，选 `ses-lock`。想在开机后用图形界面登录，选 `ses-greeter`。两者可以分开安装，也都能在没有 SES 顶栏时运行。登录页需要管理员配置 greetd。只想换锁屏时，保留现有登录管理器即可。

![空闲时钟和经过模糊的示例背景](../../assets/screenshots/auth/idle.png)

这里的壁纸由回归测试生成。另有虚拟机里的[实际锁屏](../../assets/screenshots/auth-vm/masked.png)和[实际登录页](../../assets/screenshots/auth-vm/login-prompt.png)。这些功能在开发分支上，先保留可用的登录方式和系统回退入口。

## 先试锁屏

锁屏需要合成器支持 `ext-session-lock-v1`。在终端运行 `wayland-info | grep ext_session_lock_manager_v1` 检查。先确认能从另一个虚拟终端登录。缺少 PAM 配置时，能锁住屏幕也可能无法解锁。

在 NixOS 上，给现有 flake 增加以下输入。已经有同名输入就更新它的来源。将模块导入系统配置一次。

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

[独立锁屏模块](../../examples/nix/authentication/lock.nix)需要通过 `specialArgs` 传入 `inputs`。它安装程序、PAM 服务和按需启动的用户单元，无需开启 `programs.ses.enable`。单独构建 `nix build .#ses-lock` 只产生软件包。普通 Linux 可在源码目录运行 `cargo build --release --locked -p ses-lock`，安装 `target/release/ses-lock`。除[主程序构建依赖](../development/README.zh-CN.md)外，还需要 C 编译器、Linux-PAM 开发文件和 pkg-config。用普通账户启动，程序会拒绝 root 身份。

普通 Linux 上请让管理员参照发行版现有锁屏程序设置 `/etc/pam.d/ses-lock`。例如，采用 Debian 公共 PAM 栈且使用本地密码的系统可以引用以下两个已有服务。先核对本机的账户和多因素策略，不要覆盖其他服务。

```text
@include common-auth
@include common-account
```

在当前 Wayland 会话中运行 `ses-lock`。开始打字就能输入密码，首字符会保留。Tab 或单击可先显示输入框。方向键、Home、End、Backspace 和 Delete 可编辑，Enter 提交，Esc 清空并取消。密码不支持复制、粘贴、拖放或外部输入法。Caps Lock 开启时有提示。多台显示器上只在当前屏幕显示输入反馈，单击另一块屏幕可移动输入框。

在 niri 的现有 `binds` 中加入这一条。确认新快捷键可用后再移除旧的 hyprlock 绑定。

```kdl
Mod+L { spawn "ses-lock"; }
```

## 空闲与休眠

NixOS 用户单元需要图形会话已向用户 systemd 导入 `WAYLAND_DISPLAY`。先运行 `systemctl --user start ses-lock.service` 验证。将以下事件合并到现有的 swayidle 配置，避免启动第二个空闲管理器。第三行响应 logind 的锁屏请求。

```sh
swayidle -w timeout 300 'systemctl --user start ses-lock.service' \
  before-sleep 'systemctl --user start ses-lock.service' \
  lock 'systemctl --user start ses-lock.service'
```

`Type=notify` 单元会等待合成器确认。其他启动器可以读 `ses-lock --ready` 的标准输出，收到单独一行 `locked` 才能认为锁定成功。进程会留在前台直到解锁。休眠延迟锁有系统时限，使用前请实际验证唤醒后的画面。顶栏的锁定请求经 logind 转发，需要有响应程序。客户端不会主动设置 logind 的 `LockedHint`，顶栏可能提示未确认。

## 调整外观

将需要的字段合并到现有 `~/.config/ses/config.toml`，也可以运行 `ses-lock --config PATH`。下次打开锁屏时生效。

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

用 Home Manager 时，导入 `inputs.ses.homeManagerModules.default`，再合并下面的字段。系统模块已经安装锁屏时，不必再用 Home Manager 安装。只用 Home Manager 安装时参考[完整示例](../../examples/nix/authentication/home.nix)，PAM 仍由系统管理员负责。

```nix
programs.ses.settings = {
  version = 2;
  theme.preset = "tokyo-night";
  authentication.input.timeout = 30;
  authentication.wallpaper = { blur = 32; dim = 0.35; };
};
```

`alwaysVisible = true` 让输入框常显。`timeout` 按秒清空输入并取消尚未提交给系统启动的认证。`blur = 0` 关闭模糊，`dim = 0` 保留亮度。所有[内置配色](palettes.zh-CN.md)都能用。锁屏沿用[桌面壁纸](../modules/display.zh-CN.md)的文件选择顺序，包括 `ses wallpaper set` 保存的全局和分屏图片。运行时副本留在用户数据目录，重建不会删除。锁屏统一裁切铺满，读取失败时用主题底色。详见[全部字段](../configuration/fields.zh-CN.md)。

## 安装登录页

先确认能从 TTY 登录和回退。NixOS 使用同一个系统模块，无需安装锁屏或顶栏。在已有配置中停用原显示管理器，并移除旧 greetd 前端的 `default_session` 声明。只想体验界面时可先运行仓库内的虚拟机测试。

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

[双会话示例](../../examples/nix/authentication/greeter.nix)同时提供 niri 和 Sway。启用后 greetd 用独立的 greeter 账户启动 Cage。登录成功后 Cage 退出，由 greetd 启动用户桌面。Cage 管理输出，SES 只创建一个全屏登录窗口，显示器可能镜像。

普通 Linux 需要 greetd、Cage 和目标桌面。用 `cargo build --release --locked -p ses-greeter` 构建，安装到 `/usr/local/bin/ses-greeter`。让管理员创建 `/etc/ses/greeter.toml`。下面的路径按实际安装位置调整，保留真实存在的会话。

```text
defaultSession = "niri"
rememberUser = true
rememberSession = false
discover = false

[sessions]
niri = ["/usr/bin/niri-session"]
sway = ["/usr/bin/sway"]
```

确认 `ses-greeter --config /etc/ses/greeter.toml --check` 成功。配置和会话程序应归 root 所有，所在目录不可由普通用户改写。用 `install -d -m 0700 -o greeter -g greeter /var/lib/ses-greeter` 创建偏好目录。发行版账户名不同时同步替换。备份 `/etc/greetd/config.toml`，保留现有终端设置和 PAM 服务，只调整默认前端。

```text
[default_session]
command = "/usr/bin/cage -- /usr/local/bin/ses-greeter"
user = "greeter"
```

首次登录直接输入用户名，按 Enter 后根据提示操作。以后可直接输入上次账户的密码，按 Esc 可返回用户名。F2 打开会话选择，方向键切换，Enter 确认。会话名来自管理员的 `sessions`。普通 Linux 省略 `discover` 时还会查找系统 Wayland 会话，NixOS 模块默认关闭发现。用户名只支持字母、数字、点、下划线、连字符和 @，不能以点或连字符开头。

`rememberUser = false` 关闭账户记忆。`rememberSession = true` 记住会话。只有 greetd 接受启动请求后，才把所选偏好写入 `/var/lib/ses-greeter/last`。此时还不能保证目标桌面已完成启动。要清掉旧记录，停用登录页后删除这个文件。

登录前不会读取个人桌面配置或同步私人壁纸。NixOS 可用 `services.ses.greeter.wallpaper = "/etc/ses/login.png";` 指定系统图片。普通 Linux 可在策略文件的 `[sessions]` 之前设置 `wallpaper = "/etc/ses/login.png"` 和 `appearance = "/etc/ses/appearance.toml"`。外观文件采用上面的 v2 写法。图片应归 root 所有，允许 greeter 读取。Nix 路径会复制进通常可公开读取的 store，私人照片请勿用作登录背景。

## 遇到问题与回退

- **锁屏没有响应**。查看 `journalctl --user -u ses-lock`，检查键盘布局和 Caps Lock。查看系统日志中的 `ses-lock` PAM 记录，核对服务名、账户有效期和发行版的 PAM 辅助程序。指纹、U2F 和硬件密钥依赖系统 PAM 栈，尚未实机验证。
- **登录后又回到登录页**。从 TTY 查看 `journalctl -b -u greetd`，检查 Cage 是否能取得显示设备、默认会话的路径和目标桌面的启动日志。直接从日常终端运行登录程序会缺少 greetd 的套接字。
- **锁屏进程意外退出**。已确认的锁可能继续遮挡所有屏幕。不要靠杀进程解锁。切换到可用 TTY，登录后用 `loginctl list-sessions` 确认图形会话。合成器不能重新接管锁时，最后手段是 `loginctl terminate-session ID`，这会丢失该会话未保存的工作。
- **恢复旧配置**。先恢复 hyprlock 的快捷键和空闲命令，再移除锁屏模块。登录页故障时从 TTY 恢复备份的 greetd 配置，或在 NixOS 启动菜单选上一代系统，撤销登录模块并恢复原显示管理器。不要在有未保存工作的图形会话中重启显示管理器。
