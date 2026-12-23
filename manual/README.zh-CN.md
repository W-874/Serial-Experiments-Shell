# Serial Experiments Shell

[English](README.md) · [项目源码](../README.zh-CN.md) · [v0.1.0](../CHANGELOG.zh-CN.md) · [截图](gallery.zh-CN.md)

SES 是 Linux 上的模块化 Wayland 顶栏和桌面 Shell。你可以自行选择要运行的面板和服务。窗口管理、显示器布局和快捷键由合成器负责。

**第一次使用？** 先[确认桌面环境](overview.zh-CN.md)，再[安装 SES](getting-started/README.zh-CN.md)，跟着[双终端教程](getting-started/tutorial.zh-CN.md)试用。启动前可以先离线渲染一张预览图。

## 选择用法

| 我想做什么 | 从这里开始 |
|---|---|
| 保留现有桌面，只调用一个面板 | [只读试用](getting-started/tutorial.zh-CN.md) · [快捷键](integration/compositors.zh-CN.md) |
| 替换 Waybar 或从 DMS 迁移 | [迁移与恢复](getting-started/migration.zh-CN.md) · [配置食谱](configuration/cookbook.zh-CN.md) |
| 搭建日用桌面 | [模块索引](modules/README.zh-CN.md) · [隐私与服务归属](security.zh-CN.md) · [外观](integration/themes.zh-CN.md) |
| 用 Nix 管理一台或多台电脑 | [NixOS 与 Home Manager](integration/nix.zh-CN.md) |
| 排查控件缺失或重载失败 | [故障排查](getting-started/troubleshooting.zh-CN.md) · [命令与 IPC](integration/cli.zh-CN.md) |

## 查阅手册

- [TOML 配置](configuration/README.zh-CN.md) · [全部 108 个字段](configuration/fields.zh-CN.md) · [十套调色板](integration/palettes.zh-CN.md)
- [性能与测量](performance/README.zh-CN.md) · [架构](development/architecture.zh-CN.md) · [构建与测试](development/README.zh-CN.md)
- [参与贡献](../CONTRIBUTING.zh-CN.md) · [维护 Wiki](wiki.zh-CN.md) · [发布与升级](release.zh-CN.md) · [许可与署名](development/provenance.zh-CN.md)

线上手册跟随 `main`。要查阅与可执行文件完全对应的版本，请打开同一份源码中的 `manual/README.zh-CN.md`。
