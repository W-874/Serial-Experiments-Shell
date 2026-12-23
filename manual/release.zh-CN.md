# 版本发布与升级

[English](release.md) · [手册首页](README.zh-CN.md) · [更新日志](../CHANGELOG.zh-CN.md) · [安装](getting-started/README.zh-CN.md) · [来源与授权](development/provenance.zh-CN.md)

SES 以源码归档和 Nix flake 的形式发布。首个正式版本是 `v0.1.0`，不附预编译程序、依赖包源码、系统库、字体或图标主题。[Cargo 工作区](../Cargo.toml)里的两个包都设置了 `publish = false`。

## 升级源码安装

保留旧的程序、启动命令、TOML 和本地图片。用 `command -v ses` 查看路径，阅读[更新日志](../CHANGELOG.zh-CN.md)。在新检出的目录或解压后的源码目录构建。本页命令适用于 sh、Bash、zsh 和 fish。

```sh
cargo build --release --locked
./target/release/ses --version
./target/release/ses check-config --config examples/standalone.toml
```

更换启动命令前，用新程序检查自己的配置。如果文件在其他位置，换成实际路径。

```sh
./target/release/ses --version
./target/release/ses check-config --config ~/.config/ses/config.toml
```

用 `ses quit` 或用户服务停止旧实例，再启动新版。回滚时停止新进程，同时恢复旧程序和旧配置。

## 升级 flake

单独构建固定版本时，在没有同名 `result` 的目录中运行下面的命令。

```sh
nix build github:W-874/Serial-Experiments-Shell/v0.1.0
./result/bin/ses --version
```

在系统或个人 flake 中修改标签，运行 `nix flake update ses`。先用 `nixos-rebuild build` 或 `home-manager build` 构建，再切换。本机构建会调用 `ses check-config`。回滚时选择上一代，或同时恢复配置和锁文件后重新构建。详见 [Nix 更新](integration/nix.zh-CN.md)。

## 0.x 期间的兼容性

标签格式为 `v主版本.次版本.补丁版本`。`0.1.x` 的补丁版本包括问题修复、文档和兼容的依赖更新。次版本可能增加功能或调整默认值。破坏兼容性的改动会在更新日志里给出迁移方法。

| 接口 | `0.1.x` 阶段约定 | 弃用方式 |
|---|---|---|
| TOML 配置 | 有效配置持续可用。未知键名会被严格拒绝。 | 已弃用键（例如被 `[theme.palette]` 替代的扁平 `[theme]` 颜色键）在移除前至少保留一个次版本周期并在文档注明。 |
| NixOS 与 Home Manager 模块 | `programs.ses` 选项和生成的 TOML 在 `0.1.x` 内保持兼容。 | 选项改名或移除会在更新日志给出前后对照示例。 |
| CLI 与本地 IPC（`v1`） | 已文档化的子命令、参数和 JSON v1 字段保持向后兼容，可能新增可选字段。 | 破坏性协议调整会升级版本化套接字或协议版本，而非静默破坏客户端。 |
| 主题导出（`v1`） | JSON `v: 1` 颜色角色名与模板变量在 `0.1.x` 内保持稳定。 | 新增角色或格式保持向后兼容。破坏性变更会升级导出格式版本。 |

v0.1.0 的界面文字主要是简体中文，暂不支持外接显示器的 DDC/CI 调节。保留可信的锁屏程序和授权代理。x86-64 上的无头 Sway 和嵌套 niri 测试无法覆盖 Hyprland、River、AArch64 实机、实体设备睡眠唤醒以及各类无线设备。1.0 之前还需要在多台机器上长期使用，验证配置、命令、IPC 和服务行为的稳定性。协议兼容、本地化和根据实测改善性能也是后续方向。

## 发布维护

同步更新 `Cargo.toml`、`Cargo.lock`、[示例 flake](../examples/nix/)、命令行版本和双语更新日志。在干净的检出目录运行[构建和打包检查](development/README.zh-CN.md)，包括 Rust、文档、Wiki、配色、主题应用、隔离桌面和视觉测试。用普通合并提交合入 `main`，查看该分支的 Actions 结果。

同步 [Wiki](wiki.zh-CN.md)，在验证过的提交上创建附注标签并发布双语版本说明。在干净目录重新构建发布的归档，核对版本和配置检查，用 `--published` 验证引用发布版的示例。保留 [GPL-3.0-or-later 许可证](../LICENSE)、[第三方声明](../THIRD_PARTY_NOTICES.md)和可通过 `ses theme licenses` 查看的一组配色授权。
