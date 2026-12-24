# NixOS 和 Home Manager

[English](nix.md) · [手册首页](../README.zh-CN.md) · [安装](../getting-started/README.zh-CN.md) · [配置字段](../configuration/fields.zh-CN.md) · [自动启动](../getting-started/autostart.zh-CN.md)

[单独安装锁屏或登录界面](authentication.zh-CN.md)

以下是开发分支的配置。仍在使用稳定版 0.1.0 时，请继续按对应版本的说明操作。

在 niri、Sway 等支持 layer-shell 的 Wayland 会话中直接运行下面的命令，就能试用 SES。点击时钟打开日历。想退出时，在另一个终端运行 `nix run github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability -- quit`。

```sh
nix run github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability -- daemon
```

需要启用 `nix-command` 和 `flakes`。本地没有缓存时，Nix 会联网下载。软件包支持 `x86_64-linux` 和 `aarch64-linux`。本页命令适用于 sh、Bash、zsh 和 fish。

## 加入现有 flake

在 `flake.nix` 中添加 `inputs.ses.url = "github:W-874/Serial-Experiments-Shell/feat/m6-3-desktop-usability";`，并在 `outputs` 的参数列表里加上 `ses`。保留原来的主机、硬件、用户和状态版本设置。

接下来按平时修改桌面的习惯选一种方式。

- **直接编辑 TOML**。在能访问 `ses` 和 `system` 的地方，将 `ses.packages.${system}.default` 加到 `home.packages` 或 `environment.systemPackages`。也可以在 `nixosSystem` 的 `modules` 中导入 `ses.nixosModules.default`，只设置 `programs.ses.enable = true;`。安装后运行 `ses daemon`，随时都可以编辑 [config.toml](../configuration/README.zh-CN.md)。经常换壁纸或调颜色，用这种方式比较方便。
- **用 Home Manager 管理一个用户**。[独立使用 Home Manager](https://nix-community.github.io/home-manager/nix-flakes/standalone.html) 时，将 `ses.homeManagerModules.default` 加入 `home-manager.lib.homeManagerConfiguration` 的 `modules` 列表。[随 NixOS 一起管理](https://nix-community.github.io/home-manager/nix-flakes/nixos.html) 时，系统里导入一次 `home-manager.nixosModules.home-manager`，在 `home-manager.users.<用户名>.imports` 下导入 SES 的 Home Manager 模块。如需使用预设，请按[日用桌面](#日用桌面)的方式传入 `inputs`。
- **给所有用户提供默认配置**。将 `ses.nixosModules.default` 加入 `nixpkgs.lib.nixosSystem` 的模块列表，在系统模块里配置 `programs.ses`。每个用户仍然可以单独配置。

只写 `programs.ses.enable = true;` 会安装 SES，已有配置保持原样。想用用户服务自动启动，再在 `programs.ses` 下写 `systemd.enable = true;`。用 Nix 管理就写 `settings`，已有整份 TOML 可以用 `configFile = ./config.toml;`，两项同时指定会报错。显式写 `settings = {};` 会创建空配置，顶栏也会关闭。

### 只显示时间和音量

导入上面任一 SES 模块后，可以这样写。如果已有外层花括号，只复制 `programs.ses` 这一项。把 `DP-1` 换成 `ses stats` 列出的显示器名称，也可以删掉这一行。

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

Nix 会合并设置，生成一份 TOML。SES 读取它的方式和读取手写配置一样。用 Nix 可以让多台电脑共用配置、同时安装字体，也能一起回滚。平时只需要维护 Nix 文件。下面是对应的 TOML，方便对照。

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

## 选择预设

预设是普通的 Nix 属性集，已经包含 `version = 2;`。选一份赋给 `programs.ses.settings` 即可。

| 预设 | 内容 |
| --- | --- |
| [`default`](../../examples/nix/default.nix) | 与找不到配置文件时的内置设置一致 |
| `minimal` | 工作区、时钟、音量和电量 |
| [`clock`](../../examples/nix/clock.nix) | 仅显示时钟，点击可看本地日历，不订阅设备状态 |
| [`standalone`](../../examples/nix/panels.nix) | 保留原有顶栏，按需打开面板，例如 `ses toggle audio` |
| [`daily`](../../examples/nix/daily-shell/ses.nix) | 日用顶栏、通知、托盘、启动器、媒体控制、屏幕提示和壁纸 |
| [`lowMemory`](../../examples/nix/low-memory.nix) | 仅保留工作区、时钟和电量，无封面和剪贴板历史 |
| [`multiMonitor`](../../examples/configs/displays.toml) | 按显示器设置布局和壁纸。把 `DP-1`、`HDMI-A-1` 和 `DP-2` 换成 `ses stats` 中的名称，或参考[双屏模块](../../examples/nix/outputs.nix) |

### 日用桌面

`daily` 会接管通知和托盘，请先退出其他提供这些功能的程序。SES 会在内存中保留剪贴板历史，记录应用启动历史，并在配对时处理蓝牙确认请求。不想记录剪贴板时，在下面的[覆盖示例](../../examples/nix/override.nix)里加上 `modules.clipboard.enable = false;`。

给 flake 的 `outputs` 参数加上 `inputs@`，例如 `outputs = inputs@{ nixpkgs, home-manager, ses, ... }: ...`。[独立使用 Home Manager](../../examples/nix/home-bar/flake.nix) 时，给 `homeManagerConfiguration` 传入 `extraSpecialArgs = { inherit inputs; };`。[在 NixOS 中使用 Home Manager](../../examples/nix/daily-shell/flake.nix) 时，设置 `home-manager.extraSpecialArgs = { inherit inputs; };`。在用户模块的 `imports` 中加入 `inputs.ses.homeManagerModules.default` 和 `./ses.nix`。将以下内容保存成 `ses.nix`，记得把新文件加入 Git。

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

只想改几个选项时，把 `ses.nix` 的内容换成下面这份。用 `lib.recursiveUpdate` 会保留其他设置，包括壁纸的回退颜色。列表会整份替换，写 `layout.right = [ ];` 就能清空右侧。即使继承的列表里有蓝牙，显式关闭后也不会启用。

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

想直接修改整份配置时，可以用第一条命令导出独立模块，或用第二条只导出设置。请选用还不存在的文件名。导出的模块需要事先导入 SES 的 Home Manager 模块，默认不开自动启动。第二种写法配合 `programs.ses.settings = import ./ses-settings.nix;` 使用。

```sh
ses config defaults --preset daily --format nix > ses.nix
ses config defaults --preset daily --format nix --settings-only > ses-settings.nix
```

## 让配置生效

只有显式提供了 `settings` 或 `configFile`，Home Manager 才会管理 `~/.config/ses/config.toml`。已有手写文件时，请先将它移到其他位置备份再切换，或只安装 SES 并继续使用原文件。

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

用 `daily` 时可以直接运行 `ses wallpaper set ~/Pictures/lake.jpg`。[自己配置壁纸](../../examples/nix/wallpaper.nix)时只需在 Nix 里开启一次 `programs.ses.settings.modules.wallpaper.enable = true;`，以后执行 `ses wallpaper set ~/Pictures/lake.jpg`。想用 Nix 固定图片时才需要指定文件。

```nix
programs.ses.settings = {
  version = 2;
  modules.wallpaper.image = ./wallpaper.png;
};
```

Nix 路径 `./wallpaper.png` 和插值 `"${./wallpaper.png}"` 都会建立 Store 依赖。Git flake 需要把图片加入版本控制。写 `image = "/mnt/pictures/lake.jpg";` 则保留普通路径字符串，构建沙箱看不到文件也能构建，登录后由 SES 读取。普通相对字符串从安装后的配置链接所在目录算起，例如 `~/.config/ses/`，无法推断原始 Nix 文件的位置。构建只执行 `ses check-config --schema-only`，登录后执行 `ses check-config` 可查看资源警告。

## 显示系统托盘

把 `tray` 放进 `layout.right` 即可。需要时 SES 会申请托盘注册服务名。没有程序注册图标时托盘不占空间。请退出只读模式再使用托盘。

```nix
programs.ses.settings = {
  version = 2;
  layout.right = [ "tray" "audio" ];
};
```

## 自动启动

让[合成器启动](compositors.zh-CN.md)时，保持 `systemd.enable` 关闭。例如在 niri 中加入 `spawn-at-startup "ses" "daemon"`。同一用户有多个图形会话时，用这种方式比较方便。

如果桌面登录时会启动相应的 systemd 用户目标，退出时又会停止它，可以设置 `programs.ses.systemd.enable = true;`。这时保留快捷键，去掉合成器里的启动命令。`ses.service` 在 `graphical-session-pre.target` 之后随指定目标启动，目标停止时也一起停止。用户服务管理器在启动它之前需要拿到 `WAYLAND_DISPLAY`。自定义 niri 会话如果没有传入这些变量，可以在该会话里运行下面的命令，略去没有设置的变量。

```sh
dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_CURRENT_DESKTOP PATH NIRI_SOCKET
systemctl --user start ses.service
```

### 实际读取的是哪个文件

Home Manager 把托管文件放在 `$XDG_CONFIG_HOME/ses/config.toml`，NixOS 则放在 `/etc/xdg/ses/config.toml`。只开自动启动不会生成配置。

启用托管配置后，服务会显式指定已安装的文件。没有托管配置时使用[常规查找顺序](../configuration/README.zh-CN.md#配置文件位置)。只有 NixOS 托管了系统配置时，系统级用户服务才会跳过已有个人配置的用户。用 `systemctl --user cat ses.service` 查看启动参数。

## 模块选项

下表的选项都写在 `programs.ses` 下。完整定义见[共用选项](../../nix/common.nix)、[Home Manager 模块](../../nix/home-manager.nix)和 [NixOS 模块](../../nix/nixos.nix)。两个模块都可以用 `.ses` 别名导入。

| 选项 | 默认值 | 用途 |
| --- | --- | --- |
| `enable` | `false` | 安装 SES 并启用模块 |
| `settings` | `null` | 原生 Nix 属性集 |
| `configFile` | `null` | 导入一份 TOML 文件 |
| `package` | flake 中对应 `pkgs.stdenv.hostPlatform.system` 的软件包 | 提供登录后运行和构建时检查用的 `bin/ses` |
| `extraPackages` | `[ ]` | 一并安装 `pkgs.foot` 等程序 |
| `fontPackages` | `[ ]` | 安装字体和 Fontconfig 工具。Home Manager 默认也会启用字体发现。在 `settings.theme` 中指定字体族 |
| `systemd.enable` | `false` | 安装用户服务 |
| `systemd.target` | `"graphical-session.target"` | 选择控制服务启停的用户目标 |
| `integrations.networkManager.enable` | `false` | 仅 NixOS。将 `networking.networkmanager.enable` 的默认值设为真 |
| `integrations.bluetooth.enable` | `false` | 仅 NixOS。将 `hardware.bluetooth.enable` 的默认值设为真 |
| `integrations.upower.enable` | `false` | 仅 NixOS。将 `services.upower.enable` 的默认值设为真 |

明确写出的 NixOS 设置优先。往顶栏加按钮不会改动系统服务。音频、Wi-Fi 认证、D-Bus 和锁屏程序的要求见[运行依赖](../getting-started/README.zh-CN.md)。

构建机能运行目标程序时，模块会用 `ses check-config --schema-only` 检查生成的文件。否则需要在目标机器上运行这条命令。字段拼错会导致构建失败，运行时图片暂时不可读则不会。可以用 `nix log` 查看失败的构建，找不到模块或输入时给 `nix eval` 加上 `--show-trace`。

## 完整 flake 示例

下列每个目录都能单独使用。两个 NixOS 示例是虚拟机配置，实际安装时只取需要的部分。`demo` 账号和示例里的 `stateVersion` 只用于新配置。

- [最小 flake](../../examples/nix/minimal-flake/flake.nix) 提供两种架构的软件包。在这个目录运行 `nix build .#default` 即可构建。
- [仅安装](../../examples/nix/install-only/flake.nix)把 SES 加入 NixOS，保留原有的用户和系统配置目录。
- [Home Manager 顶栏](../../examples/nix/home-bar/flake.nix)和 [home.nix](../../examples/nix/home-bar/home.nix) 安装只读顶栏和字体。可以将 [bar.nix](../../examples/nix/bar.nix) 换成只显示时钟的 [minimal.nix](../../examples/nix/minimal.nix)，或换成只用面板、允许操作设备的 [panels.nix](../../examples/nix/panels.nix)。
- [日用桌面](../../examples/nix/daily-shell/flake.nix)使用嵌入 NixOS 的 Home Manager。示例导入 [ses.nix](../../examples/nix/daily-shell/ses.nix)。需要 Mocha 配色、字体和 foot 时可参考[自定义配置](../../examples/nix/daily.nix)。
- [多台主机](../../examples/nix/multi-host/flake.nix)共用一份时钟配置。笔记本加上电量，内屏顶栏更高。台式机隐藏 HDMI 屏幕上的顶栏。`lib.recursiveUpdate` 保留同一节中的其他字段，列表则整体替换。普通的 `//` 会替换整个顶层表。
- [切换桌面 Shell](../../examples/nix/switch-shell/flake.nix) 通过 `choose true` 选 SES，`choose false` 选 [Dux Shell](https://github.com/NixOS/nixpkgs/blob/278fc0985ac9e8660f513971a9192699f0b63dd1/pkgs/by-name/du/dux-shell/package.nix)，后者会链接软件包里的 [dms.service](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/assets/systemd/dms.service)。这个版本的 [`pkgs.dms`](https://github.com/NixOS/nixpkgs/blob/278fc0985ac9e8660f513971a9192699f0b63dd1/pkgs/by-name/dm/dms/package.nix) 是媒体服务器。建议保留原有的 DMS 配置，切换前看看[其他自动启动项](../getting-started/migration.zh-CN.md)。

在 `switch-shell` 目录里运行 `nix build --no-link .#homeConfigurations.ses.activationPackage` 可以构建 SES 配置，把 `ses` 换成 `dms` 就能构建另一份。要用 `home-manager switch --flake '.#ses'` 切换前，先把示例用户名、主目录和状态版本改成自己的。

在 `home-bar` 目录中保留两个文件，运行下面的命令即可查看设置并构建，当前登录的桌面不受影响。

```sh
nix eval --json .#homeConfigurations.demo.config.programs.ses.settings
nix build --no-link .#homeConfigurations.demo.activationPackage
```

### 导入 TOML 和定制构建

以下两个例子和 [home-bar](../../examples/nix/home-bar/flake.nix) 一样，用 `extraSpecialArgs = { inherit inputs ses; };` 传入两个参数。

这份 `home.nix` 直接读取[只读配置](../../examples/read-only.toml)。要换成自己的文件，用 `configFile = ./ses.toml;`。示例中覆盖 `package` 的部分用于保留一些[调试信息](https://doc.rust-lang.org/cargo/reference/profiles.html)，可以省略。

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

### 导出配色给其他应用

下面的例子沿用日用桌面的设置，改为手动启动，并生成 `ses/palette.css`。省略 `format` 会生成 JSON。其他应用可以使用[自定义模板](themes.zh-CN.md)。构建机需要能运行 SES。改完配色后重新构建，再让使用这些颜色的程序重载。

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

### 从用户服务启动应用

服务将 `SES_SYSTEMD_RUN` 设为绝对路径，使用 `KillMode=control-group` 管理辅助进程。直接启动的应用和终端条目在 `app.slice` 下各有一个临时服务，使用 `ExitType=cgroup`。它们会继承部分桌面环境和语言设置，重启 SES 时仍能运行。[systemd-run 254 及以上版本](https://www.freedesktop.org/software/systemd/man/latest/systemd-run.html)支持 `--expand-environment=no`。D-Bus 激活交给会话总线。脱离服务运行时，SES 可以为应用创建独立进程组。退出登录仍可能结束这些程序。

## 更新和回滚

[Flake 输入](https://nix.dev/manual/nix/stable/command-ref/new-cli/nix3-flake.html)可以指定标签或完整 Git 提交号。建议把 `flake.lock` 纳入版本管理。示例跟随 `ses/nixpkgs`。如果想共用主机自己的软件包集合，就改用 `inputs.ses.inputs.nixpkgs.follows = "nixpkgs";`，只保留一个方向的引用。

从固定标签升级时，先修改输入，再运行 [`nix flake update ses`](https://nix.dev/manual/nix/stable/command-ref/new-cli/nix3-flake-update.html)。查看 `git diff -- flake.nix flake.lock`，尤其留意共用同一输入的其他软件包。先构建，再切换。

想回到旧版本时，一起恢复配置源码和锁文件。独立使用 [Home Manager](https://nix-community.github.io/home-manager/usage/rollbacks.html) 时，运行 `home-manager generations` 找到上一代，再运行该目录里的 `activate` 脚本。通过 NixOS 管理的 Home Manager 会随系统一起回滚。[NixOS](https://nixos.org/manual/nixos/stable/) 可以从引导菜单选择上一代，也可以运行 `sudo nixos-rebuild switch --rollback` 回滚整个系统。新会话能正常使用后再清理旧版本。
