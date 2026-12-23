# 用 Nix 安装和配置 SES

[English](nix.md) · [配置字段](../configuration/README.zh-CN.md) · [合成器](compositors.zh-CN.md)

试用时可以直接运行软件包。管理单个账号可选 Home Manager，提供系统默认配置可选 NixOS。SES 提供 `x86_64-linux` 和 `aarch64-linux` 两个平台的软件包。下文使用已开启 `nix-command` 和 `flakes` 的 Nix，命令不会激活系统或用户配置。

## 从检出目录试用

在 SES 仓库根目录执行。前两条命令无需图形会话。第三条命令在当前 Wayland 显示上前台运行 SES。独立面板示例不会增加顶栏或接管通知与托盘。先确认该显示上尚未运行其他 SES 实例。

```sh
nix run . -- check-config --config examples/standalone.toml
pkg=$(nix build .#default --no-link --print-out-paths)
"$pkg/bin/ses" daemon --read-only --config examples/standalone.toml
```

在同一仓库的另一个终端运行 `nix run . -- open audio`，按 Esc 返回终端，然后运行 `nix run . -- quit`。使用用户服务时通过 `systemctl --user stop ses.service` 停止服务。

## 选择模块

在**使用 SES 的配置仓库**中添加指向 Git 检出目录的 flake 输入。替换示例路径，使用已提交的版本，以便在另一台机器上复现源码。共享配置时改用团队可访问的 Git 地址。`follows` 使 SES 复用外部配置的 nixpkgs。希望沿用 SES 测试过的版本时，尤其是系统使用较旧分支时，省略这一行。 在远端 Git URL 后追加 `?ref=BRANCH`，用本文所在的分支名替换 `BRANCH`。

```nix
inputs.ses.url = "git+file:///src/Serial-Experiments-Shell";
inputs.ses.inputs.nixpkgs.follows = "nixpkgs";
```

在原有 `outputs = { self, nixpkgs, ses, ... }:` 参数中接收 `ses`。只需要软件包时，在可访问这两个变量的地方把 `ses.packages.${system}.default` 加入 `home.packages` 或 `environment.systemPackages`。需要管理配置时，选择下面**一种**方式补充现有模块列表。两个模块入口都可以用 `.ses` 别名。

**Home Manager** 在 `home-manager.lib.homeManagerConfiguration` 中保留原来的 `pkgs` 和账号信息。下例导入纯时钟配置，写入用户文件，默认手动启动。

```nix
modules = [
  ./home.nix
  ses.homeManagerModules.default
  ({ pkgs, ... }: {
    programs.ses = import "${ses}/examples/nix/minimal.nix" { inherit pkgs; };
  })
];
```

如果 Home Manager 作为 NixOS 模块使用，改用 `home-manager.users.dev.imports = [ ses.homeManagerModules.default ];` 并设置 `home-manager.users.dev.programs.ses`。把 `dev` 换成账号名称。无需再导入 SES 系统模块。

**NixOS** 在 `nixpkgs.lib.nixosSystem` 中保留原有机器配置。下例通过显式启用的用户服务提供只读面板。如只想安装软件包，保留 `programs.ses.enable = true;` 即可。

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

启用后 Home Manager 始终管理 `$XDG_CONFIG_HOME/ses/config.toml`（通常是 `~/.config/ses/config.toml`）。先备份手写文件，同一路径只选一个管理方。NixOS 仅在 `settings` 非空或启用服务时写入 `/etc/xdg/ses/config.toml`。不传 `--config` 时，SES 依次检查用户、系统 XDG 路径，只读找到的第一份文件，不合并。用户配置存在时，NixOS 提供的服务会跳过启动。Home Manager 同名服务优先。

## 选用现成配置

[examples/nix](../../examples/nix/) 下每个文件都返回 `programs.ses` 的值。替换上面导入的文件名即可。

| 文件 | 启动行为 |
| --- | --- |
| [minimal.nix](../../examples/nix/minimal.nix) | 仅时钟，手动启动 |
| [bar.nix](../../examples/nix/bar.nix) | 工作区、时钟、音量及电池只读顶栏，DP-1 单独覆盖，手动启动 |
| [panels.nix](../../examples/nix/panels.nix) | 独立面板，手动启动。试用可加只读模式 |
| [daily.nix](../../examples/nix/daily.nix) | 用户服务、Mocha 配色、终端、字体、托盘、通知、剪贴板历史、壁纸、OSD 和设备控制 |

使用完整配置前先阅读 [daily.toml](../../examples/daily.toml)。在独立会话试用后，按需停用重复的顶栏、通知服务、托盘监听、剪贴板管理器和壁纸服务。保留合成器、锁屏程序、音频服务及系统认证代理。留好可供[回退](../getting-started/migration.zh-CN.md)的旧配置代。若想先手动试用完整配置，用下例替换上述匿名模块。

```nix
({ pkgs, ... }: {
  programs.ses = (import "${ses}/examples/nix/daily.nix" { inherit pkgs; }) // {
    systemd.enable = false;
  };
})
```

| `programs.ses` 下的字段 | 默认值与作用 |
| --- | --- |
| `enable` | `false`。安装程序并启用模块配置 |
| `package` | 目标平台对应的包。自定义版本须提供 `bin/ses` |
| `settings` | `{}`。与 TOML 兼容的属性集。未设置的字段由程序补齐 |
| `extraPackages` | `[]`。额外的工具，如 `pkgs.foot` |
| `fontPackages` | `[]`。非空时安装字体和 Fontconfig 工具。此时 Home Manager 默认开启字体发现 |
| `systemd.enable` | `false`。安装用户服务 |
| `systemd.target` | `"graphical-session.target"`。设为实际会话使用的用户目标 |
| `integrations.{networkManager,bluetooth,upower}.enable` | 仅 NixOS，均为 `false`。开启后将对应服务默认值设为真，显式系统策略优先 |

用 `settings = builtins.fromTOML (builtins.readFile ./ses.toml);` 可以复用 TOML。模块可见性与系统服务相互独立。移除顶栏入口只改变布局。设置 `settings.modules.bluetooth = false;` 可关闭 SES 蓝牙功能。`settings.wallpaper.image = ./public.png;` 等素材路径会进入 Nix store。仅使用公开素材。不要在构建输入中包含凭据、私密图片或个人数据。

## 会话与应用生命周期

合成器自启动和用户服务二选一。使用 niri 时，可将 [niri.kdl](../../examples/compositors/niri.kdl) 的快捷键合入已有配置。使用 systemd 时省去启动 daemon 的命令。SES 模块不会改动合成器配置。一个账号同时使用多个独立显示会话时，建议由各合成器单独启动前台进程，避免共享服务。

用户管理器需在所选会话目标启动前获得 `WAYLAND_DISPLAY`。手动管理会话且尚未导入这些变量时，可在对应显示会话里运行下列命令。仅传入所需变量，切勿导入临时测试总线。

```sh
dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_CURRENT_DESKTOP PATH NIRI_SOCKET
systemctl --user start ses.service
```

模块为 SES 辅助进程保留 `KillMode=control-group`。服务通过 `SES_SYSTEMD_RUN` 绝对路径直接启动应用。`--expand-environment=no` 需要 systemd 254 或更高版本。桌面动作、终端等均使用 `app.slice` 中独立的临时服务，设置 `ExitType=cgroup`。应用继承用户管理器环境，以及选定的显示、语言、输入法和会话变量。SES 重启后应用继续运行，进程全部结束后回收对应单元。启动结果不确定时报告失败，避免重复启动。D-Bus 激活仍由总线处理。脱离用户服务时，SES 可以直接用独立进程组启动应用并回收子进程。注销时外层会话管理器仍可能停止整组进程。

按原部署方式应用变更后，用 `ses reload` 或 `systemctl --user reload ses.service` 重新加载。SES 监听选定配置文件及其链接替换。加载失败时继续使用上一份有效配置。更换可执行文件、环境或配置路径后应重启。

## 离线导出配色

在能访问 `ses` 的 Home Manager 模块中复用已安装配置的来源。下例生成一段 CSS。如果目标程序接受该语法，可在其配置中引用。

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

省略 `format` 导出 JSON，也可以将 `format` 一行换成 `template = "${ses}/examples/themes/foot.ini.tmpl";`。参见[格式和模板](themes.zh-CN.md)。辅助函数仅返回 store 文件，不执行重载钩子。

Nix 检查 TOML 可表示的数据结构。原生构建通过 CLI 使用的同一个 `ses check-config` 解析器核对字段、取值和素材，避免维护第二套选项定义。如果构建机不能执行目标程序，模块只生成 TOML。请在目标机运行 `ses check-config --config /etc/xdg/ses/config.toml` 或替换为用户路径。导出配色必须执行 SES，无法执行时该交叉构建会在求值阶段被拒绝。请用原生 `pkgs` 和对应版本的原生 SES 生成片段。

## 锁定、检查与回退

在使用 SES 的配置仓库中，一并提交输入声明和 `flake.lock`。要固定 Git 版本，可在 Git URL 末尾加上 `?rev=<full-commit>`。跟进新版本时去掉固定版本，运行 `nix flake update ses`，审阅 `git diff -- flake.lock`，先测试再部署。回退时一起恢复旧输入和锁文件再构建，或用平时的部署工具选回旧配置代。替换 `dev` 和 `host` 后，按需运行对应命令。

```sh
nix build --no-link --show-trace .#homeConfigurations.dev.activationPackage
nix build --no-link --show-trace .#nixosConfigurations.host.config.system.build.toplevel
```

在 **SES** 仓库中可以检查两种模块接口、生成的配置、服务选项以及 JSON、CSS 和模板导出。按本机架构设置 `system`。默认检查使用真实 NixOS 和精简的带类型 Home Manager 接口。要使用真实 Home Manager，在能访问对应输入的外部 flake 输出中添加第二段声明。两项检查均不会激活配置。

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

- **求值失败**。运行 `nix flake show --show-trace`，核对模块位置、输入版本、平台架构以及是否有文件未纳入 Git。
- **构建失败**。用 `nix log` 查看失败的派生，按[字段手册](../configuration/README.zh-CN.md)核对报错字段。检查素材路径和沙箱访问。
- **服务未启动或退出**。依次查看 `systemctl --user status ses.service`、`systemctl --user cat ses.service` 和 `journalctl --user -u ses.service -b -n 50`。核对目标、显示环境和是否已有用户配置。分享诊断信息前删除隐私内容。
