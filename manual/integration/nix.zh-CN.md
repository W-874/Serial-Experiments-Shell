# NixOS 与 Home Manager

[English](nix.md) · [安装](../getting-started/README.zh-CN.md) · [配置](../configuration/README.zh-CN.md) · [合成器](compositors.zh-CN.md)

初次试用可以直接运行软件包。管理单个账号可选 Home Manager，提供系统默认值可选 NixOS。项目 flake 为 `x86_64-linux` 和 `aarch64-linux` 提供 `packages.${system}.default`。以下示例要求 Nix 已启用 `nix-command` 和 `flakes`。如果本地还没有缓存源码和依赖，首次运行需要联网。

## 先试用软件包

在 `v0.1.0` 的 [SES 源码目录](../getting-started/README.zh-CN.md)中运行以下命令。它们会构建软件包并验证示例配置，不会启动桌面服务。成功时应看到 `OK` 和配置路径。

```sh
pkg=$(nix build .#default --no-link --print-out-paths)
"$pkg/bin/ses" check-config --config examples/standalone.toml
```

在没有其他 SES 实例的 Wayland 显示上，运行 `"$pkg/bin/ses" daemon --read-only --config examples/standalone.toml`。此时没有顶栏。在同一显示上的另一个终端进入源码目录，运行 `nix run . -- open audio`。按 Esc 返回终端，然后运行 `nix run . -- quit` 退出试用实例。此示例保留原来的顶栏、通知服务和托盘。

## 选择完整的 flake 示例

下表每个目录都可以独立使用。复制时请保留整个目录，包括其中的 `home.nix`（若有）。[examples/nix](../../examples/nix/) 直接放置的四个文件则是可复用的 `programs.ses` 配置值。

| 目标 | 示例 | 声明的内容 |
| --- | --- | --- |
| 最小 flake | [minimal-flake](../../examples/nix/minimal-flake/flake.nix) | 导出两个架构的默认包，进入该目录后运行 `nix build .#default` |
| 仅安装 | [install-only](../../examples/nix/install-only/flake.nix) | NixOS 安装 `ses`，不添加 XDG 配置或服务单元 |
| 管理顶栏 | [home-bar](../../examples/nix/home-bar/flake.nix) 与 [home.nix](../../examples/nix/home-bar/home.nix) | 独立 Home Manager 安装字体并配置只读顶栏，手动启动 |
| 日用 Shell | [daily-shell](../../examples/nix/daily-shell/flake.nix) | 在 NixOS 内嵌 Home Manager，管理完整配置及用户服务 |
| 多主机共用配置 | [multi-host](../../examples/nix/multi-host/flake.nix) | 两个 Home Manager 输出共用时钟配置，按主机调整布局 |
| 切换 Shell | [switch-shell](../../examples/nix/switch-shell/flake.nix) | 为同一用户提供两个备选配置代，每个只声明一个 Shell 的自启动服务 |

**先求值，再部署。** 示例账号 `demo`、其主目录和两套 QEMU 虚拟机配置便于脱离真实主机进行完整求值。不要把实际机器切换到示例虚拟机配置。接入 SES 时，保留自己的硬件、引导、账号和 `stateVersion` 声明。示例为新配置使用 `26.11`。更新软件包时无需跟着改动状态版本。

## 从独立 Home Manager 开始

在 SES 根目录执行以下命令，将示例复制到配置仓库以外的临时目录。这些步骤只写入临时目录和 Nix 自己的存储空间。后文各示例的相对路径均以 `home-bar` 为起点。

```sh
trial=$(mktemp -d)
cp -R examples/nix "$trial/"
cd "$trial/nix/home-bar"
nix flake lock
nix eval .#homeConfigurations.demo.activationPackage.drvPath
nix eval --json .#homeConfigurations.demo.config.programs.ses.settings
nix build --no-link .#homeConfigurations.demo.activationPackage
```

第一次求值输出以 `.drv` 结尾的派生路径。第二次显示合并后的设置，其中应有 `services.readOnly = true`。本机构建配置代时还会验证 TOML，当前账号的配置保持不变。

1. 打开 `flake.nix`。其中的 [flake 输入](https://nix.dev/manual/nix/stable/command-ref/new-cli/nix3-flake.html) `ses.url` 指向 `github:W-874/Serial-Experiments-Shell/v0.1.0`。要固定到某次提交，将 `v0.1.0` 替换为完整的 40 位 Git 提交哈希。在已有该标签的克隆目录中，`git rev-parse 'v0.1.0^{commit}'` 可以解析对应提交，也适用于附注标签。将 `flake.lock` 纳入版本控制。
2. 示例跟随 `ses/nixpkgs`，并将 Home Manager 固定在匹配的提交上。把 SES 接入已有 flake 时，保留主机原来的 `nixpkgs` 输入，将 `ses` 加入 `outputs` 参数。默认情况下 SES 使用自身锁定的版本构建。若希望共用主机的软件包集，可将 `inputs.ses.inputs.nixpkgs.follows` 设为 `"nixpkgs"`，同时去掉反向跟随 `ses/nixpkgs` 的设置。
3. 只需软件包时，在能访问 `ses` 和 `system` 的位置将 `ses.packages.${system}.default` 加入 `home.packages` 或 `environment.systemPackages`。要声明配置，将 `ses.homeManagerModules.default` 加入 `home-manager.lib.homeManagerConfiguration` 的 `modules` 列表。示例中的[独立 Home Manager](https://nix-community.github.io/home-manager/nix-flakes/standalone.html) 通过 `extraSpecialArgs` 把 `ses` 传给单独的 `home.nix`。
4. 首次配置可把 `home-bar` 复制到固定位置，按实际情况修改架构、配置输出名、`home.username` 和 `home.homeDirectory`，再构建重命名后的输出。先备份已有的 `ses/config.toml`，同一路径只选一个管理方。使用 Git 管理 flake 时，导入的文件也要纳入版本控制。如果已经有个人配置，请将 SES 声明合入其中，保留其他程序。

确认并应用自己的配置后，在 Wayland 会话中运行 `ses check-config` 和 `ses daemon`。[bar.nix](../../examples/nix/bar.nix) 显示工作区、时钟、音量和电池，另为 `DP-1` 指定布局。若希望进一步精简，可将 `home.nix` 中导入的文件名改成 [minimal.nix](../../examples/nix/minimal.nix)，只显示时钟，或改成 [panels.nix](../../examples/nix/panels.nix)，按需打开独立面板。后者允许控制设备，试用时可加 `--read-only`。

## NixOS 与内嵌 Home Manager

以下命令可检查两套 NixOS 输出，不会激活配置。

```sh
nix eval ../install-only#nixosConfigurations.demo.config.system.build.toplevel.drvPath
nix eval ../daily-shell#nixosConfigurations.demo.config.system.build.toplevel.drvPath
nix eval --json ../daily-shell#nixosConfigurations.demo.config.home-manager.users.demo.programs.ses.settings
```

- **NixOS**。将 `ses.nixosModules.default` 加入 `nixpkgs.lib.nixosSystem` 的模块列表，并将 `programs.ses.enable` 设为 `true`。仅在 `settings` 非空或启用服务时才创建 `/etc/xdg/ses/config.toml`。可选的服务是供全系统使用的**用户单元**。
- **[内嵌 Home Manager](https://nix-community.github.io/home-manager/nix-flakes/nixos.html)**。引入一次 `home-manager.nixosModules.home-manager`，在目标用户的模块中导入 `ses.homeManagerModules.default`，并为该用户设置 `programs.ses`。示例从外层 flake 函数取得 `ses`。若拆分模块文件，可通过 `home-manager.extraSpecialArgs` 传入。无需另行导入 SES 系统模块。
- **文件优先级**。只要启用 SES，Home Manager 就会管理 `$XDG_CONFIG_HOME/ses/config.toml`（通常是 `~/.config/ses/config.toml`）。手动启动时，显式传入的 `--config` 路径优先。未指定路径则先找用户 XDG 配置，再找系统 XDG 配置，仅读取找到的第一份，不合并。NixOS 单元显式使用系统配置，若用户配置目录已有 `%E/ses/config.toml` 则跳过启动。Home Manager 提供的同名单元优先。避免同时启用两条启动路径。

## TOML 与模块选项的对应关系

两个模块入口都提供 `.ses` 别名。下表的选项均位于 `programs.ses` 下。可直接查阅[共用定义](../../nix/common.nix)、[NixOS 模块](../../nix/nixos.nix)和 [Home Manager 模块](../../nix/home-manager.nix)。

| 选项 | 默认值 | 启用或设置后的效果 |
| --- | --- | --- |
| `enable` | `false` | 安装软件包并应用模块配置 |
| `package` | `pkgs.stdenv.hostPlatform.system` 对应的 SES 默认包 | 选择安装、服务和本机验证使用的包，须提供 `bin/ses` |
| `settings` | `{}` | 与 TOML 兼容的属性集，省略字段使用 SES 默认值 |
| `extraPackages` | `[]` | 安装附加工具，例如为终端应用安装 `pkgs.foot` |
| `fontPackages` | `[]` | 安装字体和 Fontconfig 工具，此时 Home Manager 默认开启字体发现。字体族在 `settings.theme` 中选择 |
| `systemd.enable` | `false` | 在用户管理器中声明 `ses.service` |
| `systemd.target` | `"graphical-session.target"` | 负责启停服务的用户会话目标 |
| `integrations.networkManager.enable` | `false` | 仅 NixOS，将 `networking.networkmanager.enable` 的默认值设为真 |
| `integrations.bluetooth.enable` | `false` | 仅 NixOS，将 `hardware.bluetooth.enable` 的默认值设为真 |
| `integrations.upower.enable` | `false` | 仅 NixOS，将 `services.upower.enable` 的默认值设为真 |

显式系统策略优先于上述集成默认值。变更网络管理服务前，先检查主机原有配置。在 SES 中显示模块不会连带选择系统服务。音频需要 PulseAudio 或兼容的 PipeWire 服务。日用配置还依赖会话与系统 D-Bus、外部 Wi-Fi 代理以及可用的外部锁屏器。参见[运行时依赖](../getting-started/README.zh-CN.md)。

下面的 TOML 示例配置只读顶栏，显示时钟和音量，并在一个输出上增加顶栏高度。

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

这份完整的 `home.nix` 可生成等价设置。列表元素用空格分隔，字段名保留大小写，输出名加引号。请按 `ses stats` 报告的名称替换输出名。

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

Nix 负责检查值的结构。本机构建时通过 `ses check-config` 验证[字段名、取值范围和素材](../configuration/README.zh-CN.md)。交叉构建时若构建机无法运行目标程序，模块只生成 TOML。请在目标机运行 `ses check-config --config /etc/xdg/ses/config.toml`，或改成用户配置路径。构建沙箱中需要的公开素材可以使用 Nix 路径。路径、文件内容和设置都可能进入 Nix store，切勿放入凭据和私密图片。

## 复用 TOML 或自定义构建

这份替代的 `home.nix` 直接读取[只读配置](../../examples/read-only.toml)。如需读取自己的文件，可把 `builtins.readFile` 的参数换成 `./ses.toml`，将文件放在 `home.nix` 旁边。可选的包覆盖让 [Cargo](https://doc.rust-lang.org/cargo/reference/profiles.html) 保留部分调试信息，并关闭本次构建中的符号剥离。省略 `package` 即可沿用发布版默认值。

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

## 准备日用 Shell 并导出配色

启用前请先阅读 [daily.nix](../../examples/nix/daily.nix) 和 [daily.toml](../../examples/daily.toml)。它们启用完整顶栏、应用启动器、壁纸、OSD、托盘、通知、**内存剪贴板历史**和设备控制。Nix 配置还会安装字体和 foot，选择 Mocha 配色并开启自启动。若想先构建**手动启动**的日用配置，可使用下面的 `home.nix`。启动后仍可能接管桌面服务，请使用独立测试账号。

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

CSS 由同一份已验证的配置生成。省略 `format` 可导出 JSON，或使用[其他应用的模板](themes.zh-CN.md)。导出要求构建机能运行 SES，不会触发应用重载。改动调色板后请通过 Nix 重新生成。

## 多主机共用配置

```sh
nix eval --json ../multi-host#homeConfigurations.laptop.config.programs.ses.settings
nix eval --json ../multi-host#homeConfigurations.workstation.config.programs.ses.settings
```

两个输出都继承只读时钟配置。笔记本增加电池，并将 `eDP-1` 上的顶栏高度设为 30。工作站省去电池，在 `HDMI-A-1` 上隐藏顶栏。示例使用 `lib.recursiveUpdate`，只替换各主机明确指定的嵌套字段。`bar.right` 这样的列表会整体替换。普通的 `//` 会替换整个顶层表，可能丢掉同表的其他设置。

## 选择一种自启动方式

- **合成器**。保持 `systemd.enable` 为假。使用 niri 时，可将 [niri.kdl](../../examples/compositors/niri.kdl) 中的启动行和选定的快捷键合入现有配置，先处理按键冲突。确认合成器的 PATH 中能找到 `ses`。同一账号并行运行多个显示会话，或会话没有 systemd 用户目标时，优先选择这种方式。
- **用户服务**。保留快捷键，省去 `spawn-at-startup "ses" "daemon"`。通过 `WantedBy` 让会话目标拉起 `ses.service`。`PartOf` 使服务跟随目标停止或重启，启动顺序位于 `graphical-session-pre.target` 之后。将 `systemd.target` 设为实际由会话启停的用户目标。模块本身不会创建合成器会话。

用户管理器必须在目标启动前获得 `WAYLAND_DISPLAY`。先检查目标会话中的显示名称和 `XDG_RUNTIME_DIR`。自定义 niri 会话尚未导入环境时，可在该登录会话内使用以下命令。只传递该会话已设置的变量。不要从嵌套显示或临时总线修改共享用户管理器的环境。

```sh
dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_CURRENT_DESKTOP PATH NIRI_SOCKET
systemctl --user start ses.service
systemctl --user status ses.service
ses stats
```

单元将 `SES_SYSTEMD_RUN` 设为绝对路径，通过 `KillMode=control-group` 管理辅助进程。直接启动的应用及终端程序使用 `app.slice` 内独立的临时服务，设置 `ExitType=cgroup`。这些服务会接收选定的会话、显示、输入法和区域变量，在 SES 重启后继续运行，退出后自动回收。`--expand-environment=no` 要求 [systemd-run 254 或更高版本](https://www.freedesktop.org/software/systemd/man/latest/systemd-run.html)。D-Bus 激活仍交给总线处理。在服务外运行时，SES 可以直接在单独的进程组中启动应用。注销时，会话管理程序仍可能结束应用。

## 在 SES 与 DMS 之间切换

[切换示例](../../examples/nix/switch-shell/flake.nix)用 `choose true` 导入 SES 日用配置。`choose false` 选择[锁定版 nixpkgs 中的 Dux Shell](https://github.com/NixOS/nixpkgs/blob/278fc0985ac9e8660f513971a9192699f0b63dd1/pkgs/by-name/du/dux-shell/package.nix)，将包内的 [dms.service](https://github.com/duxlabs-dev/dux-shell/blob/v2.1.2/assets/systemd/dms.service) 链接到用户配置及 `graphical-session.target.wants`。该版本的 [`pkgs.dms` 是媒体服务器](https://github.com/NixOS/nixpkgs/blob/278fc0985ac9e8660f513971a9192699f0b63dd1/pkgs/by-name/dm/dms/package.nix)。如果原有 DMS 模块或版本不同，请在回退分支沿用自己的配置。选择逻辑完全由用户侧 flake 管理。

```sh
nix eval ../switch-shell#homeConfigurations.ses.activationPackage.drvPath
nix eval ../switch-shell#homeConfigurations.dms.activationPackage.drvPath
```

1. 保留原有配置代、合成器快捷键和自启动项。确认独立的终端快捷键、可信锁屏器、空闲管理和认证代理均可用。请用独立账号测试。同一账号的第二个显示可能共用会话总线和用户管理器。
2. 试用只读面板时可保留 DMS。完整切换前逐项检查系统级服务、合成器启动命令、通知激活方式、托盘宿主、壁纸、剪贴板采集和重复的 OSD。选择配置代不会关闭其他位置的自启动项。
3. 在测试配置中为同一账号选择 `ses` 或 `dms` 一个输出。用该配置代进入新的测试会话，检查对应的用户单元并测试快捷键。使用 SES 时，可查看 `ses stats`、`ses get notifications` 和 `ses get tray`。保留原登录入口。
4. 回退时，通过 `systemctl --user stop ses.service` 停止测试单元，或以 `ses quit` 结束前台试用。恢复之前的配置代和按键绑定。检查通知、托盘、锁屏器和代理。退出 SES 会丢弃其剪贴板及通知历史。参见[迁移清单](../getting-started/migration.zh-CN.md)。

## 应用、更新与恢复

- **应用**。在自己已核对的 flake 中，先构建选定的激活包或 NixOS 的 `config.system.build.toplevel`。独立配置以账号命名时，可用 `home-manager switch --flake .` 激活。如果实际 NixOS 配置以主机命名，`sudo nixos-rebuild switch --flake .` 会应用整个系统，包括内嵌的 Home Manager。这些命令会修改当前环境，请勿在示例目录运行。
- **重新生成**。编辑 Nix 源文件或导入的 TOML，重新构建并应用。不要直接编辑指向不可变文件的链接。SES 会监视链接替换，两种模块也都声明了重载触发条件。通过 `ses reload` 或 `systemctl --user reload ses.service` 检查重载结果，再看 `ses stats`。无效配置被拒绝后，旧配置继续生效。替换程序、环境或配置路径后需重启。
- **更新**。要从固定版本升级，先把输入改为审核过的新标签或提交。在自己的 flake 中运行 [`nix flake update ses`](https://nix.dev/manual/nix/stable/command-ref/new-cli/nix3-flake-update.html)，用 `git diff -- flake.nix flake.lock` 检查变更。跟随 `ses/nixpkgs` 时可能连带更新其他包。先构建再部署。
- **恢复**。同时恢复之前的配置源码和锁文件。[独立 Home Manager](https://nix-community.github.io/home-manager/usage/rollbacks.html) 可通过 `home-manager generations` 查看各代，示例版本支持 `home-manager switch --rollback` 回退到上一代。[NixOS](https://nixos.org/manual/nixos/stable/) 可在引导菜单选择旧配置代，或在确实要回退整个系统时执行 `sudo nixos-rebuild switch --rollback`。确认回退可用后再进行垃圾回收。

## 验证示例与排查故障

在 SES 的 Git 检出目录中，第一条命令使用本地源码和真实 Home Manager，对全部六个 flake 的临时副本及手册中的 Nix 示例求值，不会激活配置代。添加 `--published` 可改用发布标签，已缓存所有输入时可加 `--offline`，若希望用现有的二进制文件验证求值所得设置，可加 `--binary result/bin/ses`。

```sh
python3 scripts/check-nix-examples.py
nix flake check --no-write-lock-file
```

第二条命令还会**构建**当前系统的检查项目。[模块检查](../../nix/check.nix)使用 NixOS 和精简的带类型 Home Manager 接口，验证四份可复用配置、生成的 TOML、服务设置与主题导出。仅求值无法验证登录、真实硬件或应用启动。

| 症状 | 检查与恢复 |
| --- | --- |
| 未知选项或缺少属性 | 对失败的输出运行 `nix eval --show-trace`，核对模块作用域、架构、固定版本和 Git 跟踪的文件 |
| 构建失败 | 用 `nix log` 查看失败派生的日志。检查报错字段，确认构建机能访问所需的公开素材 |
| 单元跳过启动或反复退出 | 查看 `systemctl --user cat ses.service` 和 `journalctl --user -u ses.service -b -n 50`。检查会话目标、显示环境、用户配置和冲突实例。分享前移除个人信息 |
| 配置已改，界面未变 | 运行 `ses check-config`，对比它给出的路径和 `ExecStart`，确认当前激活的配置代。参见[故障排查](../getting-started/troubleshooting.zh-CN.md) |
