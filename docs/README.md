# SES 文档入口

| 读者 | 入口 |
| --- | --- |
| 使用者 | [使用和命令](USAGE.md) · [合成器选项](next/COMPOSITOR.md) · [剪贴板策略](phase3/CLIPBOARD.md) · [Nix](phase3/NIX.md) |
| 日用与配色 | [功能对照与迁移](next/DAILY.md) · [预设与导出](next/THEMES.md) · [实际渲染图](next/GALLERY.md) · [上游调研](next/DMS-THEMES.md) |
| 开发者 | [当前架构与模块流程](next/MODULES.md) · [服务生命周期](next/SERVICES.md) · [设计契约](../DESIGN.md) · [依赖](DEPENDENCIES.md) |
| 验证与交接 | [本轮交付报告](next/DELIVERY.md) · [复验方法](next/PROGRESS.md#复验本版) · [本版待复核问题](next/REVIEW.md#本版待复核问题) · [上轮 17 项评审](next/REVIEW.md#上轮评审的逐项核对) · [协议快照](protocols.json) · [像素基线](screenshots/) |

配置从 [examples](../examples/) 选择一份。根目录 [example.toml](../example.toml) 是兼容性样例，保留原版 Symbols Nerd Font。新配置选 [compact.toml](../examples/compact.toml)，声明 CJK 和当前图标字体。两者原本就有不同的字体语义，运行时不合并两份文件。

历史目录保留原阶段的证据和当时的限制。[工程基线](ENGINEERING.md)、[M1 验收](VALIDATION.md)、[M2 交接](phase2/PROGRESS.md)、[M3 文档](phase3/) 和 [X280 记录](phase2/X280.md) 可用于追溯。[旧性能数据](performance/) 不代表新版本。实际检查以当次提交的测试和日志为准。构建目录 target、临时截图和交接文件 renders、Nix 结果链接不提交。新的测试截图先输出到独立目录，通过逐像素比较后再决定是否需要调整基线。
