# NixOS 和 Home Manager

[English](nix.md) · [手册首页](../README.zh-CN.md) · [安装](../getting-started/README.zh-CN.md) · [配置字段](../configuration/fields.zh-CN.md) · [自动启动](../getting-started/autostart.zh-CN.md)

在 niri、Sway 等支持 layer-shell 的 Wayland 会话中直接运行下面的命令，就能试用 SES。点击时钟打开日历。想退出时，在另一个终端运行 `nix run github:W-874/Serial-Experiments-Shell/v0.1.0 -- quit`。

```sh
nix run github:W-874/Serial-Experiments-Shell/v0.1.0 -- daemon
```

需要启用 `nix-command` 和 `flakes`。本地没有缓存时，Nix 会联网下载。软件包支持 `x86_64-linux` 和 `aarch64-linux`。本页命令适用于 sh、Bash、zsh 和 fish。

## 加入现有 flake

在 `flake.nix` 中添加 `inputs.ses.url = "github:W-874/Serial-Experiments-Shell/v0.1.0";`，并在 `outputs` 的参数列表里加上 `ses`。保留原来的主机、硬件、用户和状态版本设置。

接下来按平时修改桌面的习惯选一种方式。

- **直接编辑 TOML**。在能访问 `ses` 和 `system` 的地方，将 `ses.packages.${system}.default` 加到 `home.packages` 或 `environment.systemPackages`。也可以在 `nixosSystem` 的 `modules` 中导入 `ses.nixosModules.default`，只设置 `programs.ses.enable = true;`。安装后运行 `ses daemon`，随时都可以编辑 [config.toml](../configuration/README.zh-CN.md)。经常换壁纸或调颜色，用这种方式比较方便。
- **用 Home Manager 管理一个用户**。[独立使用 Home Manager](https://nix-community.github.io/home-manager/nix-flakes/standalone.html) 时，将 `ses.homeManagerModules.default` 加入 `home-manager.lib.homeManagerConfiguration` 的 `modules` 列表。[随 NixOS 一起管理](https://nix-community.github.io/home-manager/nix-flakes/nixos.html) 时，系统里导入一次 `home-manager.nixosModules.home-manager`，在 `home-manager.users.<用户名>.imports` 下导入 SES 的 Home Manager 模块。如果单独的 `home.nix` 需要用到 `ses`，可以通过 `extraSpecialArgs = { inherit ses; };` 传入，嵌入 NixOS 时这个选项写在 `home-manager` 下。
- **给所有用户提供默认配置**。将 `ses.nixosModules.default` 加入 `nixpkgs.lib.nixosSystem` 的模块列表，在系统模块里配置 `programs.ses`。每个用户仍然可以单独配置。

### 只显示时间和音量

导入上面任一 SES 模块后，可以这样写。如果已有外层花括号，只复制 `programs.ses` 这一项。把 `DP-1` 换成 `ses stats` 列出的显示器名称，也可以删掉这一行。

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

Nix 会合并设置，生成一份 TOML。SES 读取它的方式和读取手写配置一样。用 Nix 可以让多台电脑共用配置、同时安装字体，也能一起回滚。平时只需要维护 Nix 文件。下面是对应的 TOML，方便对照。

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

### 让配置生效

即使 `settings` 为空，启用 SES 的 Home Manager 模块也会接管 `~/.config/ses/config.toml`。如果已有手写配置，切换前先备份，再移走原文件。设置了 `XDG_CONFIG_HOME` 时，以该目录为准。

在自己的 flake 目录里运行与安装方式对应的一组命令。把 `alice` 或 `laptop` 换成自己的配置名称。独立使用 Home Manager 时运行这组命令。

```sh
home-manager build --flake '.#alice'
home-manager switch --flake '.#alice'
```

NixOS 用户用下面这组，包括通过 NixOS 管理 Home Manager 的情况。切换时会应用整个系统的更改。

```sh
nixos-rebuild build --flake '.#laptop'
sudo nixos-rebuild switch --flake '.#laptop'
```

如果没有设置[自动启动](#自动启动)，在桌面中运行 `ses daemon`。修改 Nix 后需要重新应用配置。`ses reload` 只能重读已经安装的文件，重载失败时保留上一次可用的设置。更换程序版本、环境变量或配置路径后需要重启 SES。

## 图片文件

如果想让一张公开图片随系统一起部署，可以把 `wallpaper.png` 放在下面这段 Nix 代码所在的文件旁，也可以改成 flake 内其他位置的路径。用 Git 管理 flake 时，记得把图片加入 Git 索引。这样引用的图片会复制到 Nix store，其他本机用户也可能读到。

```nix
programs.ses.settings = {
  modules.wallpaper = true;
  wallpaper = {
    mode = "fill";
    image = "${./wallpaper.png}";
  };
};
```

`"${./wallpaper.png}"` 会让 Nix 把图片一起带过去。写成 `"wallpaper.png"` 只会得到原样的字符串。SES 会从生成的 TOML 所在目录查找图片，构建时这个目录在 Nix store 里。这就是为什么图片明明在 `home.nix` 旁边，仍然可能报找不到文件。构建沙箱通常也读不到主目录里的绝对路径。

私人图片或经常更换的壁纸，适合用上面的“直接编辑 TOML”方式安装。在[自己的 TOML](../modules/display.zh-CN.md#壁纸) 中写入图片路径，以后替换同一位置的图片，运行 `ses reload` 即可。无论使用哪种方式，`modules.wallpaper` 负责开启壁纸功能。各屏幕继承的 `wallpaper.enable` 默认已经是 `true`。`mode` 默认是 `"solid"`，会忽略图片。

## 显示系统托盘

如果沿用了前面的时钟和音量示例，先去掉 `services.readOnly = true;`。启动时加过 `--read-only` 的话，去掉这个参数再重启 SES。已有 `modules.tray = false;` 时，直接把它改为 `true`。

在现有设置里加入 `modules.tray = true;`，再把 `"tray"` 放进顶栏的某个区域。前者启动托盘服务，后者决定位置。想保留其他按钮，就把 `"tray"` 加进原来的列表。

```nix
programs.ses.settings = {
  modules.tray = true;
  bar.right = [ "tray" "network" "audio" "control-center" ];
};
```

如果某块屏幕在 `outputs` 中单独设置了右侧列表，也要把 `"tray"` 加到那份列表里。如果还没有应用注册图标，[托盘](../modules/tray.zh-CN.md)也可能是空的。

## 自动启动

让[合成器启动](compositors.zh-CN.md)时，保持 `systemd.enable` 关闭。例如在 niri 中加入 `spawn-at-startup "ses" "daemon"`。同一用户有多个图形会话时，用这种方式比较方便。

如果桌面登录时会启动相应的 systemd 用户目标，退出时又会停止它，可以设置 `programs.ses.systemd.enable = true;`。这时保留快捷键，去掉合成器里的启动命令。`ses.service` 在 `graphical-session-pre.target` 之后随指定目标启动，目标停止时也一起停止。用户服务管理器在启动它之前需要拿到 `WAYLAND_DISPLAY`。自定义 niri 会话如果没有传入这些变量，可以在该会话里运行下面的命令，略去没有设置的变量。

```sh
dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_CURRENT_DESKTOP PATH NIRI_SOCKET
systemctl --user start ses.service
```

### 实际读取的是哪个文件

启用 Home Manager 模块后，它会管理 `$XDG_CONFIG_HOME/ses/config.toml`，通常是 `~/.config/ses/config.toml`。NixOS 模块只有在 `settings` 非空或启用用户服务时才生成 `/etc/xdg/ses/config.toml`。

手动启动时按[配置文件查找顺序](../configuration/README.zh-CN.md#配置文件位置)选择。NixOS 用户服务指定系统配置文件，发现用户已有 `%E/ses/config.toml` 就会跳过启动。Home Manager 的同名用户服务优先。SES 一次只读一个文件。修改没生效时，可以对照 `ses check-config` 打印的路径和 `systemctl --user cat ses.service` 中的 `ExecStart`。启动错误可以用 `journalctl --user -u ses.service -b -n 50` 查看。

## 模块选项

下表的选项都写在 `programs.ses` 下。完整定义见[共用选项](../../nix/common.nix)、[Home Manager 模块](../../nix/home-manager.nix)和 [NixOS 模块](../../nix/nixos.nix)。两个模块都可以用 `.ses` 别名导入。

| 选项 | 默认值 | 用途 |
| --- | --- | --- |
| `enable` | `false` | 安装 SES 并启用模块 |
| `settings` | `{ }` | 填写[配置字段](../configuration/fields.zh-CN.md)，省略的字段使用 SES 默认值 |
| `package` | flake 中对应 `pkgs.stdenv.hostPlatform.system` 的软件包 | 提供登录后运行和构建时检查用的 `bin/ses` |
| `extraPackages` | `[ ]` | 一并安装 `pkgs.foot` 等程序 |
| `fontPackages` | `[ ]` | 安装字体和 Fontconfig 工具。Home Manager 默认也会启用字体发现。在 `settings.theme` 中指定字体族 |
| `systemd.enable` | `false` | 安装用户服务 |
| `systemd.target` | `"graphical-session.target"` | 选择控制服务启停的用户目标 |
| `integrations.networkManager.enable` | `false` | 仅 NixOS。将 `networking.networkmanager.enable` 的默认值设为真 |
| `integrations.bluetooth.enable` | `false` | 仅 NixOS。将 `hardware.bluetooth.enable` 的默认值设为真 |
| `integrations.upower.enable` | `false` | 仅 NixOS。将 `services.upower.enable` 的默认值设为真 |

明确写出的 NixOS 设置优先。往顶栏加按钮不会改动系统服务。音频、Wi-Fi 认证、D-Bus 和锁屏程序的要求见[运行依赖](../getting-started/README.zh-CN.md)。

构建机能运行目标程序时，模块会用 `ses check-config` 检查生成的文件。否则需要在目标机器上运行这条命令。构建失败常见于字段拼错或图片不可读。可以用 `nix log` 查看失败的构建，找不到模块或输入时给 `nix eval` 加上 `--show-trace`。

## 完整 flake 示例

下列每个目录都能单独使用。两个 NixOS 示例是虚拟机配置，实际安装时只取需要的部分。`demo` 账号和示例里的 `stateVersion` 只用于新配置。

- [最小 flake](../../examples/nix/minimal-flake/flake.nix) 提供两种架构的软件包。在这个目录运行 `nix build .#default` 即可构建。
- [仅安装](../../examples/nix/install-only/flake.nix)把 SES 加入 NixOS，保留原有的用户和系统配置目录。
- [Home Manager 顶栏](../../examples/nix/home-bar/flake.nix)和 [home.nix](../../examples/nix/home-bar/home.nix) 安装只读顶栏和字体。可以将 [bar.nix](../../examples/nix/bar.nix) 换成只显示时钟的 [minimal.nix](../../examples/nix/minimal.nix)，或换成只用面板、允许操作设备的 [panels.nix](../../examples/nix/panels.nix)。
- [日用桌面](../../examples/nix/daily-shell/flake.nix)使用嵌入 NixOS 的 Home Manager。[这份配置](../../examples/nix/daily.nix)在 [daily.toml](../../examples/daily.toml) 的基础上加了用户服务、Mocha 配色、字体和 foot。它接管通知、托盘、壁纸和屏幕提示，还会在内存中记录剪贴板历史。
- [多台主机](../../examples/nix/multi-host/flake.nix)共用一份时钟配置。笔记本加上电量，内屏顶栏更高。台式机隐藏 HDMI 屏幕上的顶栏。`lib.recursiveUpdate` 保留同一节中的其他字段，列表则整体替换。普通的 `//` 会替换整个顶层表。
- [切换桌面 Shell](../../examples/nix/switch-shell/flake.nix) 通过 `choose true` 选 SES，`choose false` 选 [Dux Shell](https://github.com/NixOS/nixpkgs/blob/278fc0985ac9e8660f513971a9192699f0b63dd1/pkgs/by-name/du/dux-shell/package.nix)，后者会链接软件包里的 [dms.service](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/assets/systemd/dms.service)。这个版本的 [`pkgs.dms`](https://github.com/NixOS/nixpkgs/blob/278fc0985ac9e8660f513971a9192699f0b63dd1/pkgs/by-name/dm/dms/package.nix) 是媒体服务器。建议保留原有的 DMS 配置，切换前看看[其他自动启动项](../getting-started/migration.zh-CN.md)。

在 `switch-shell` 目录里运行 `nix build --no-link .#homeConfigurations.ses.activationPackage` 可以构建 SES 配置，把 `ses` 换成 `dms` 就能构建另一份。要用 `home-manager switch --flake '.#ses'` 切换前，先把示例用户名、主目录和状态版本改成自己的。

在 `home-bar` 目录中保留两个文件，运行下面的命令即可查看设置并构建，当前登录的桌面不受影响。

```sh
nix eval --json .#homeConfigurations.demo.config.programs.ses.settings
nix build --no-link .#homeConfigurations.demo.activationPackage
```

### 导入 TOML 和定制构建

这份 `home.nix` 直接读取[只读配置](../../examples/read-only.toml)。要换成自己的文件，给 `builtins.readFile` 传入 `./ses.toml`。示例中覆盖 `package` 的部分用于保留一些[调试信息](https://doc.rust-lang.org/cargo/reference/profiles.html)，可以省略。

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

### 导出配色给其他应用

下面的例子沿用日用桌面的设置，改为手动启动，并生成 `ses/palette.css`。省略 `format` 会生成 JSON。其他应用可以使用[自定义模板](themes.zh-CN.md)。构建机需要能运行 SES。改完配色后重新构建，再让使用这些颜色的程序重载。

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

### 从用户服务启动应用

服务将 `SES_SYSTEMD_RUN` 设为绝对路径，使用 `KillMode=control-group` 管理辅助进程。直接启动的应用和终端条目在 `app.slice` 下各有一个临时服务，使用 `ExitType=cgroup`。它们会继承部分桌面环境和语言设置，重启 SES 时仍能运行。[systemd-run 254 及以上版本](https://www.freedesktop.org/software/systemd/man/latest/systemd-run.html)支持 `--expand-environment=no`。D-Bus 激活交给会话总线。脱离服务运行时，SES 可以为应用创建独立进程组。退出登录仍可能结束这些程序。

## 更新和回滚

[Flake 输入](https://nix.dev/manual/nix/stable/command-ref/new-cli/nix3-flake.html)可以指定标签或完整 Git 提交号。建议把 `flake.lock` 纳入版本管理。示例跟随 `ses/nixpkgs`。如果想共用主机自己的软件包集合，就改用 `inputs.ses.inputs.nixpkgs.follows = "nixpkgs";`，只保留一个方向的引用。

从固定标签升级时，先修改输入，再运行 [`nix flake update ses`](https://nix.dev/manual/nix/stable/command-ref/new-cli/nix3-flake-update.html)。查看 `git diff -- flake.nix flake.lock`，尤其留意共用同一输入的其他软件包。先构建，再切换。

想回到旧版本时，一起恢复配置源码和锁文件。独立使用 [Home Manager](https://nix-community.github.io/home-manager/usage/rollbacks.html) 时，运行 `home-manager generations` 找到上一代，再运行该目录里的 `activate` 脚本。通过 NixOS 管理的 Home Manager 会随系统一起回滚。[NixOS](https://nixos.org/manual/nixos/stable/) 可以从引导菜单选择上一代，也可以运行 `sudo nixos-rebuild switch --rollback` 回滚整个系统。新会话能正常使用后再清理旧版本。
