# 维护和发布 Wiki

[English](wiki.md) · [手册首页](README.zh-CN.md)

在[手册](README.zh-CN.md)、[更新日志](../CHANGELOG.zh-CN.md)或[贡献指南](../CONTRIBUTING.zh-CN.md)中修改 Markdown。[生成脚本](../scripts/wiki.py)把这些内容发布到单独的 Git 仓库。只在 Wiki 网页上修改生成的页面，可能导致下次同步中止。

## 添加或移动页面

同时创建 `foo.md` 和 `foo.zh-CN.md`，在两页之间互相链接。正文按各自语言习惯写，代码块保持一致。把这对页面加入 `SECTIONS`。这里的顺序决定侧边栏的排列。移动源文件时保留原有 Wiki 页面名，更新两份 README 和手册中的相关链接。自动生成的双语[依赖表](development/dependencies.md)由两种语言共用。

使用仓库内的相对链接。生成脚本只转换代码块以外的链接。

| 源链接目标 | GitHub Wiki 输出 | 本地预览（`--local`） |
|---|---|---|
| 已在 `scripts/wiki.py` 映射的另一文档 | `https://github.com/W-874/Serial-Experiments-Shell/wiki/<Slug>` | `<Slug>.md` |
| 仓库内的 Markdown 图片链接 | `https://raw.githubusercontent.com/W-874/Serial-Experiments-Shell/main/<path>` | 指向本地资源文件的相对路径 |
| 非 Wiki 映射的源码文件或目录 | `https://github.com/W-874/Serial-Experiments-Shell/blob/main/<path>`（或 `tree/main/...`） | 指向本地文件或目录的相对路径 |
| 外部 `https://`、`http://`、`mailto:` 或 `#anchor` | 原样保留 | 原样保留 |

## 预览修改

在仓库根目录运行下面的命令，需要 Python 3.11 或更高版本，适用于 sh、Bash、zsh 和 fish。每次构建使用仓库外的新目录。

```sh
python3 scripts/check-docs.py
python3 scripts/wiki.py check
python3 scripts/test-wiki.py
python3 scripts/wiki.py build --local --out ../ses-wiki-preview
python3 scripts/wiki.py build --out ../ses-wiki-github
```

用 Markdown 阅读器打开 `../ses-wiki-preview/Home.md` 浏览本地链接。第二份构建使用 GitHub 地址。检查范围包括生成结果是否稳定、源文件覆盖、侧边栏、语言切换和图片。[同步测试](../scripts/test-wiki.py)还覆盖手工修改保护和文件名冲突。

## 从 main 发布

源文件合入 `main` 并通过检查后，从该版本发布。图片和源码链接指向 `main`。第一次使用时把 Wiki 克隆到项目旁边。

```sh
git clone https://github.com/W-874/Serial-Experiments-Shell.wiki.git ../ses-wiki
```

每次发布前拉取其他人的修改，从干净的工作区开始。不带 `--apply` 的同步命令只列出变更计划。

```sh
git -C ../ses-wiki pull --ff-only
git -C ../ses-wiki status
```

```sh
python3 scripts/wiki.py sync --wiki ../ses-wiki
```

核对新增、修改和移除的页面。应用后查看差异，正常提交并推送。如果远端同时有了更新，合并他人的改动后重新查看计划。

```sh
python3 scripts/wiki.py sync --wiki ../ses-wiki --apply
git -C ../ses-wiki status
git -C ../ses-wiki diff --stat
git -C ../ses-wiki add -A
git -C ../ses-wiki commit -m "docs(wiki): sync manual from main"
git -C ../ses-wiki push origin master
```

再做一次预演，结果应为 `Dry run 0 changes`。在 GitHub 打开中英文首页，实际点开侧边栏、语言切换和图片。

## 同步中止时

每个受管理文件的开头都记录了文件名和内容哈希。

```html
<!-- SES Wiki | scripts/wiki.py | sha256=<digest> | <Page>.md -->
```

写入前会检查全部文件。目标在源码目录内、Git 工作区状态不合要求、存在符号链接、受管理文件被改过或与其他页面重名时都会中止。仅大小写或扩展名不同也可能冲突。从 `SECTIONS` 移除页面后，只会删除内容未变的生成副本，其他无关页面保留。

先对照源文件和手工修改，把需要的内容补回手册，再明确处理 Wiki 里的冲突，随后重试。`--adopt-home` 仅用于初始的单行 `Home.md`，内容必须是 `Serial Experiments Shell`。
