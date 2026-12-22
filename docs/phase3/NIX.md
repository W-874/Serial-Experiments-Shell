# 用 Nix 配置 SES

个人桌面建议用 Home Manager 管理配置。只需安装命令行程序或希望给整台机器提供一份默认配置时，可以单独使用 NixOS 模块。两边都用 `programs.ses.settings` 生成 TOML，未填写的字段由运行时补齐。配置、字体与外部程序都可以在 Nix 里声明，无需图形设置程序。

## 导入模块

把 SES 作为现有 flake 的输入。以下示例指向本机 Git 仓库，路径要换成自己的检出位置。

```nix
inputs.ses.url = "git+file:///src/Serial-Experiments-Shell";
```

在 `outputs` 参数中接收 `ses`，把所需模块加入原有的 `modules` 列表。两个出口都可用 `.ses` 代替 `.default`。使用 Home Manager 时，在 `home-manager.lib.homeManagerConfiguration` 的参数中加入用户模块。

```nix
modules = [ ./home.nix ses.homeManagerModules.default ];
```

独立使用 NixOS 时，在 `nixpkgs.lib.nixosSystem` 的参数中加入系统模块。

```nix
modules = [ ./configuration.nix ses.nixosModules.default ];
```

如果 Home Manager 已作为 NixOS 模块使用，可在能访问 `ses` 的位置写
`home-manager.users.dev.imports = [ ses.homeManagerModules.default ];`，把 `dev` 换成目标用户名。此方式无需额外导入 SES 的 NixOS 模块。

## Home Manager

下面是一份 `home.nix` 片段。它按输出调整高度和入口，在 HDMI-A-1 上隐藏顶栏，同时保留独立面板。

```nix
{ pkgs, lib, ... }:
{
  programs.ses = {
    enable = true;
    systemd.enable = true;
    fontPackages = with pkgs; [
      jetbrains-mono
      noto-fonts-cjk-sans
      nerd-fonts.jetbrains-mono
    ];
    extraPackages = [ pkgs.foot ];
    settings = {
      theme = {
        font = "JetBrains Mono";
        cjkFont = "Noto Sans CJK SC";
        iconFont = "JetBrainsMono Nerd Font";
        accent = "#7dcfff";
      };
      bar = {
        height = 26;
        left = [ "launcher" "workspaces" "window-title" ];
        center = [ "clock" ];
        right = [ "network" "audio" "battery" "control-center" "power" ];
        iconOnly = [ "network" "audio" ];
      };
      modules = { bluetooth = false; notifications = false; };
      outputs."DP-1" = {
        height = 30;
        right = [ "audio" "control-center" "power" ];
        iconOnly = [ ];
      };
      outputs."HDMI-A-1".enable = false;
      launcher.terminal = [ (lib.getExe pkgs.foot) "--" ];
    };
  };
}
```

这里的 `bar.iconOnly` 让网络和音量只显示图标。DP-1 用空列表覆盖全局值，有音量读数时显示百分比。列表也支持 `brightness` 和 `battery`。

Home Manager 只管理一份 `xdg.configFile."ses/config.toml"`。即使 `settings = { };` 也会创建该文件，以便使用程序内置默认值。如果手写文件已存在，先把需要的内容移入声明式配置，避免同一路径有多个来源。也可直接用 `settings = builtins.fromTOML (builtins.readFile ./ses.toml);` 复用已有 TOML。

要从[独立会话示例](../../examples/daily.toml)起步，在能访问 flake 输入 `ses` 的模块里，把上述 `settings` 整段换成以下一行。启用前先查看其中的剪贴板监听、托盘、壁纸和通知开关。它会把整份示例转成 Nix 值，Home Manager 仍只生成一份运行时配置。

```nix
settings = builtins.fromTOML (builtins.readFile "${ses}/examples/daily.toml");
```

| 选项 | 默认值与用途 |
| --- | --- |
| `programs.ses.enable` | 默认关闭。启用后安装 SES |
| `package` | 当前平台的 `ses.packages.${system}.default`，也可选择自己的兼容构建 |
| `settings` | 默认 `{}`。支持 [TOML 样例](../../examples/) 的字段及嵌套结构 |
| `extraPackages` | 默认 `[]`。把额外程序安装到对应的用户或系统环境 |
| `fontPackages` | 默认 `[]`。非空时安装 Fontconfig 工具，Home Manager 同时默认启用用户字体发现，NixOS 使用 `fonts.packages` |
| `systemd.enable` | 默认关闭。启用后生成用户单元 `ses.service` |
| `systemd.target` | 默认 `graphical-session.target`，可替换成合成器实际使用的用户会话目标 |

除第一行外，表中选项均相对于 `programs.ses`。用 `settings.bar.enable = false;` 可只运行独立面板。把入口移出某个输出的列表只改变布局，关闭整个模块用 `settings.modules.<模块名> = false;`。

## 模块与素材

下面的片段可按需合入 `programs.ses.settings`。壁纸、OSD、托盘、剪贴板历史与通知服务均需主动启用。已有对应桌面组件时只开启想交给 SES 的功能。

```nix
{
  modules = { wallpaper = true; osd = true; };
  wallpaper = { mode = "solid"; color = "#000000"; };
  outputs."DP-1".wallpaper = {
    enable = true;
    mode = "fill";
    image = ./background.png;
  };
  osd = { output = "active"; position = "bottom"; timeoutMs = 1500; };
  outputs."DP-1".osd = { enable = true; position = "top-right"; margin = 48; };
}
```

换成自己的公开素材文件。还可用 `theme.mediaCover = ./cover.png;` 指定封面，或用 `theme.font = ./regular.ttf;` 指定字体文件。Nix 路径会随配置进入 store，构建沙箱无法访问仅存在于用户目录的资源。不要把密码、PIN、令牌、个人剪贴板或私密图片写入 `settings` 或用作素材。

单独使用[托盘](TRAY.md)时，设置 `modules.tray = true;`，再把 `"tray"` 放入所需输出的 `right` 列表。保留现有通知程序时保持 `modules.notifications = false;`。只想查看设备状态时可以设置 `services.readOnly = true;`。

## 可选的 niri 样式

如果原有 niri 配置也由 Home Manager 管理，可以把以下两项放在用户模块中，与 `programs.ses` 同级。这里的 `ses` 是上面的 flake 输入。只有这两份 KDL 文本会写入生成的配置，图像路径仍由 `programs.ses.settings.wallpaper` 提供。

```nix
xdg.configFile."niri/ses/niri.kdl".text =
  builtins.readFile "${ses}/docs/phase3/niri.kdl";
xdg.configFile."niri/ses/wallpaper.kdl".text =
  builtins.readFile "${ses}/docs/phase3/wallpaper.kdl";
```

在现有 niri 入口配置的布局规则之后加一行 `include "ses/niri.kdl"`。[独立样式](DISPLAY.md#ses-独立窗口样式)会一起加载壁纸规则。只需要固定壁纸时可单独引用 `include "ses/wallpaper.kdl"`。不需要重复包含这两个文件。SES 的 Home Manager 模块不会主动写入 niri 配置。

## NixOS

只安装程序可使用 `programs.ses.enable = true;`。默认不会创建系统配置、安装自启单元或改变桌面服务。以下是独立运行、仅使用面板的配置。

```nix
{
  programs.ses = {
    enable = true;
    systemd.enable = true;
    settings = { bar.enable = false; services.readOnly = true; };
  };
}
```

只要 `settings` 非空或启用用户服务，NixOS 就生成 `/etc/xdg/ses/config.toml`。命令行默认先找 `$XDG_CONFIG_HOME/ses/config.toml`，一般是 `~/.config/ses/config.toml`，再依次查找 `$XDG_CONFIG_DIRS`，默认 `/etc/xdg`。只读第一份找到的文件。指定 `--config` 时只用该路径。

NixOS 的独立用户服务显式读取系统文件。检测到用户的 XDG 配置时，该服务跳过启动。Home Manager 在用户目录管理同名的 `ses.service`，使用 [`%E` 解析用户配置目录](https://www.freedesktop.org/software/systemd/man/latest/systemd.unit.html#Specifiers)。建议只在一个模块中开启服务。

NixOS 还提供三个独立的开关，均在 `programs.ses.integrations` 下，默认关闭。`networkManager.enable`、`bluetooth.enable` 与 `upower.enable` 分别为对应系统服务设置 `mkDefault true`。已有显式系统设置优先。顶栏模块开关不会主动安装这些服务。SES 不配置音频服务器、Polkit、登录管理器或锁屏程序。

## 会话启动和热重载

在 systemd 用户服务和合成器自启命令中选择一处启动 SES。使用服务时无需另加 `ses daemon` 或 XDG Autostart 条目。服务随[图形会话目标](https://www.freedesktop.org/software/systemd/man/latest/systemd.special.html#graphical-session.target)启动及停止，缺少 `WAYLAND_DISPLAY` 时跳过启动。多个输出共享一个实例。若同一用户同时登录多个独立的 Wayland 会话，建议关闭这个共享用户服务，改为由每个合成器分别启动一个实例。

会话管理器通常会准备 Wayland 和 D-Bus 环境。如果自行管理会话，在合成器创建套接字后、启动会话目标前，按需向当前会话的 [D-Bus 和 systemd 用户管理器](https://dbus.freedesktop.org/doc/dbus-update-activation-environment.1.html)传入变量。只传所需变量，避免导入完整环境。

```sh
dbus-update-activation-environment --systemd \
  WAYLAND_DISPLAY XDG_CURRENT_DESKTOP XDG_CONFIG_HOME XDG_CONFIG_DIRS \
  XDG_DATA_HOME XDG_DATA_DIRS PATH NIRI_SOCKET
```

图形会话已有用户总线时，沿用其地址，避免为 SES 单独启动另一条总线。如果当前会话使用自定义总线，且用户管理器尚未获得该地址，可以在上面的变量列表中加入 `DBUS_SESSION_BUS_ADDRESS`。不要将临时测试总线地址导入日常桌面。若服务因为环境尚未就绪而跳过，环境就绪后可运行 `systemctl --user start ses.service`。

修改声明后按原有流程应用 Nix 配置。服务读取安装后的链接，配置更新可用 `ses reload` 或 `systemctl --user reload ses.service` 重新载入。[Home Manager 单元](https://github.com/nix-community/home-manager/blob/master/modules/systemd.nix)也声明了配置重载触发器。SES 监听启动时选定的配置路径。原子替换、移除后重建的链接和普通文件写完都会触发读取。断链、管道或内容无效时，运行中的 SES 保留上一份可用配置。首次启动遇到损坏链接会报错。若要改用另一个配置路径，重新启动实例。切换可执行文件或会话环境后需要重新启动服务。

## 离线检查

仓库的模块检查在使用真实 NixOS 模块系统的同时，为 Home Manager 提供一个带类型的最小接口，避免给 flake 增加必选输入。它检查启用和禁用、安装包、配置路径、服务命令与目标，合并完整版及多屏 TOML 样例，再用 `ses check-config` 和 Python `tomllib` 验证生成结果。检查不执行 Home Manager 激活，不运行用户服务。

```sh
# 依赖已缓存时，在仓库根目录运行。按架构替换 x86_64-linux。
out=$(nix build --offline --no-write-lock-file --no-link --print-out-paths .#checks.x86_64-linux.modules)
nix run --offline --no-write-lock-file . -- check-config --config "$out/config.toml"
nix run --offline --no-write-lock-file . -- check-config --config "$out/daily.toml"
```

构建结果中的 `profiles/` 还包含[三个 Nix 示例](../../examples/nix/)各自生成的 TOML。用[隔离测试](../../scripts/phase3/test_nix_profiles.py)检查时钟、独立面板、XDG 链接原子替换与设备释放，再在私有双屏 Sway 和嵌套 niri 运行带有 Mocha 配色的日用配置。这里复用上一步的 `out`，不修改原桌面。

```sh
package=$(nix build --offline --no-write-lock-file --no-link --print-out-paths .#default)
nix develop --offline .#test -c cargo build --locked --examples
nix develop --offline .#test -c bash scripts/with-test-fonts.sh python3 scripts/phase3/test_nix_profiles.py \
  --binary "$package/bin/ses" --profiles "$out/profiles" --shots renders/nix-profiles
```

另用 [Home Manager 26.11 发行分支的 9119e111](https://github.com/nix-community/home-manager/tree/9119e111003c5f7bacaf5c51e554f93d8c32f1f1) 和仓库锁定的 nixpkgs 对合成账号做了隔离求值。禁用、手动启动和用户服务三种配置均通过检查。本文的 Home Manager 样例也通过了 TOML 往返及 CLI 校验。模块生成的 `daily.toml` 与示例按 TOML 值一一核对，再在隔离的双屏 Sway 与嵌套 niri 上执行[日用组合测试](../../scripts/phase3/test_daily.py)。已有 `home-manager` 输入的 flake 可复用同一检查。

```nix
checks.${system}.ses-home-manager = import "${ses}/nix/check.nix" {
  inherit system;
  self = ses;
  nixpkgs = ses.inputs.nixpkgs;
  homeManager = home-manager;
};
```

传入真实 Home Manager 后，检查输出还会包含两份用于静态校验的 `ses.service`。它们使用合成的会话目标，不应安装。采用上面的 `checks` 声明后，可对同一份检查输出执行以下命令。示例使用 x86_64-linux。

```sh
out=$(nix build --no-link --print-out-paths .#checks.x86_64-linux.ses-home-manager)
systemd-analyze --user --man=no --generators=no verify "$out/home/ses.service"
systemd-analyze --user --man=no --generators=no verify "$out/nixos/ses.service"
```

模块在构建平台可以执行目标程序时，还会自动校验用户自己的生成文件。无法执行目标二进制的交叉构建只生成 TOML，可在目标机器上用 `ses check-config` 补做校验。
