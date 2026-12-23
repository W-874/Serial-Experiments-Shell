# 版本、兼容性与升级指南

[English](release.md) · [手册首页](README.zh-CN.md) · [更新日志](../CHANGELOG.zh-CN.md) · [来源与授权](development/provenance.zh-CN.md)

本页说明 SES 的版本号约定、`0.x` 阶段的兼容性边界、升级与回退流程以及发布归档包含的内容。

## 版本策略

SES 采用语义化版本号（`MAJOR.MINOR.PATCH`），Git 标签写作 `vMAJOR.MINOR.PATCH`（例如 `v0.1.0`）。

- **修订版本（`0.1.x`）**：用于缺陷修复、可靠性改进、文档修正和安全的依赖更新。现有的有效 TOML 配置、Nix 模块选项、CLI 子命令与 IPC v1 消息保持兼容。
- **次版本（`0.x.0`）**：用于新增模块、合成器协议支持、主题预设或配置项。在主版本号为 `0` 期间，次版本仍可能调整默认值或移除此前已弃用的字段；所有破坏性变更都会在[更新日志](../CHANGELOG.zh-CN.md)中明确说明并给出迁移方法。
- **主版本（`1.0.0`）**：仅在经过充分的实机日用验证、配置结构与 CLI/IPC 接口趋于稳定后规划。

## 发布形态与产物

正式版本发布**源码归档**（Git 标签与 GitHub Release 源码包）及 **Nix flake 标签引用**（`github:W-874/Serial-Experiments-Shell/v0.1.0`）。

- 工作区 crate 在 [Cargo.toml](../Cargo.toml) 中保持 `publish = false`，不发布到 crates.io。
- `v0.1.0` 不附带预编译本机二进制、外部 crate 源码包、系统运行库、字体或图标主题。
- 部署下载的源码归档前，可在本地重新构建并核验：

```sh
cargo build --release --locked
./target/release/ses --version
./target/release/ses check-config --config examples/standalone.toml
```

使用 Nix 时，可直接构建指定版本标签：

```sh
nix build github:W-874/Serial-Experiments-Shell/v0.1.0
./result/bin/ses --version
```

## 兼容性与弃用策略

| 接口 | `0.1.x` 阶段约定 | 弃用方式 |
|---|---|---|
| TOML 配置 | 有效配置持续可用；未知键名会被严格拒绝。 | 已弃用键（例如被 `[theme.palette]` 替代的扁平 `[theme]` 颜色键）在移除前至少保留一个次版本周期并在文档注明。 |
| NixOS 与 Home Manager 模块 | `programs.ses` 选项和生成的 TOML 在 `0.1.x` 内保持兼容。 | 选项改名或移除会在更新日志给出前后对照示例。 |
| CLI 与本地 IPC（`v1`） | 已文档化的子命令、参数和 JSON v1 字段保持向后兼容，可能新增可选字段。 | 破坏性协议调整会升级版本化套接字或协议版本，而非静默破坏客户端。 |
| 主题导出（`v1`） | JSON `v: 1` 颜色角色名与模板变量在 `0.1.x` 内保持稳定。 | 新增角色或格式保持向后兼容；破坏性变更会升级导出格式版本。 |

## 升级与回退

### 源码构建用户

1. 记录当前版本（`ses --version`）、可执行文件路径（`command -v ses`）、启动命令和配置文件路径。
2. 在源码目录外备份当前的 TOML 配置及引用的壁纸或封面文件。
3. 阅读目标版本的[更新日志](../CHANGELOG.zh-CN.md)。
4. 拉取并检出目标标签（或保留旧版本的构建目录），运行 `cargo build --release --locked`，重启前先校验现有配置：

```sh
./target/release/ses --version
./target/release/ses check-config --config ~/.config/ses/config.toml
```

5. 用 `ses quit` 结束旧进程，再按原启动方式启动新版本。
6. **回退**：执行 `ses quit` 停止新进程，切回旧版二进制或旧标签构建产物，如修改过配置则恢复备份的 TOML，然后重新启动。

### NixOS 与 Home Manager 用户

1. 更新 flake 输入中的 `ses` 标签（例如 `github:W-874/Serial-Experiments-Shell/v0.1.0`），并执行 `nix flake update ses`。
2. 切换前先运行构建检查（`nixos-rebuild build` 或 `home-manager build`）。当构建机可执行目标二进制时，模块会自动对生成的 TOML 运行 `ses check-config`。
3. **回退**：切回上一个 NixOS 或 Home Manager 代际，或还原 `flake.nix` 与 `flake.lock` 后重新构建。

## v0.1.0 已知问题

- **界面语言**：面板和状态指示文字目前以简体中文为主。
- **尚未覆盖的实机与合成器**：自动化测试覆盖 x86-64 Linux 上的无头 Sway、嵌套 niri 与模拟服务。真实物理休眠恢复、多种蓝牙和 Wi-Fi 网卡、AArch64 实机、Hyprland、River 以及长时间完整替换现有桌面 Shell 仍需实机验证。
- **外接显示器**：未实现基于 DDC/CI 的外接显示器亮度调节。
- **会话安全组件**：SES 不内置锁屏器或 polkit/凭据认证代理，请继续保留现有的可信外部工具。

## 后续方向

以下仅代表当前关注的方向，不构成排期承诺或发布日期：

- 在多台台式机与笔记本上开展物理休眠恢复和长时间日用实测。
- 随着各合成器的 Wayland 工作区和窗口协议演进，扩展合成器兼容性验证。
- 基于实测结果继续完善文档、界面语言选项以及可靠性与效率细节。

## 许可证与第三方声明

SES 自有源码与文档按 [GPL-3.0-or-later](../LICENSE) 分发。第三方调色板数据、图标字形、测试字体与设计参考保留各自许可证及署名，详见 [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) 和[源码、素材与第三方授权](development/provenance.zh-CN.md)。运行 `ses theme licenses` 可查看二进制内置的调色板声明。

## 发布流程摘要

维护者在干净检出目录中按以下顺序发布版本：

1. 对齐 `Cargo.toml`、`Cargo.lock`、`examples/nix/` 中的版本标签以及中英文更新日志。
2. 从干净克隆完整运行 Rust、文档、调色板、Wiki、隔离 Sway/niri 视觉测试、外部主题应用解析与 Nix 验证。
3. 通过正常合并提交将发布分支合入 `main`，并确认 `main` 的 GitHub Actions 全部通过。
4. 从已验证的 `main` 同步 [GitHub Wiki](wiki.zh-CN.md)，在已验证的 `main` 提交上创建附注标签 `vX.Y.Z`，并发布双语 GitHub Release。
5. 将已发布的源码压缩包下载到干净目录从零重建，验证 `ses --version`、`ses check-config` 以及公开 Nix 使用示例。
