# Phase 2 交接

开发分支 `feat/phase2-system-integration`，起点 `f44dc07`（origin/main）。只在本地提交。先看[环境](X280.md)和 [DESIGN.md §02–10](../../DESIGN.md)。

## 起点

- 接手时工作区干净。已阅读 README、设计与工程文档、脚本、示例、组件、运行时代码、测试、性能记录，逐页核对 SES-04 和渲染结果。
- 第一阶段只完成一轮，原测量版本 `9828d57`。用 `git diff --stat 9828d57..f44dc07` 核对，差异仅有报告、文档、打包和原生验证脚本、字体测试诊断。src、crates、Cargo 和 flake 输入均相同。
- 第一阶段的 `--mock` 只控制合成器适配器。设备服务始终注入 Mock。真实模式必须从空状态启动。测试中原本不带 `--mock` 的音量和亮度点击需要隔离，不能指向登录会话。
- 原版脚本要求单线程且没有子进程。多线程后需汇总 CPU、计数器与线程寿命，不能直接沿用主线程数值。

## 当前进展

已完成环境审计、基线交接和分支创建。原版复验与测量进行中。未验收 M2 功能。开发顺序为只读、媒体、音量与亮度、网络与蓝牙。禁止在正式采样期间编译。

原版可在独立工作树复现。已存在相应目录时直接进入，不重复创建。采样输出留在忽略目录，校验后只提交脱敏数据。

```sh
git worktree add --detach "$PWD/renders/phase1/source" f44dc07
cd renders/phase1/source
nix develop .#test
cargo build --locked --example test-seat
bash scripts/with-test-fonts.sh cargo test --workspace --locked
cargo build --locked --release
bash scripts/with-test-fonts.sh bash scripts/screenshots.sh target/release/ses ../check
bash scripts/with-test-fonts.sh python3 scripts/test-wayland.py --binary target/release/ses --shots ../wayland
python3 scripts/review.py --rendered ../check/review --panels ../check/panels --native ../wayland
```
