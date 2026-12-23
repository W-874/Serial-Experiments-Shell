# GitHub Wiki 维护指南

[English](wiki.md) · [手册首页](README.zh-CN.md) · [开发指南](development/README.zh-CN.md) · [参与贡献](../CONTRIBUTING.zh-CN.md)

SES 的 GitHub Wiki 由本仓库中维护的 Markdown 文档统一生成。请勿在 GitHub Wiki 网页编辑器中直接修改已生成的页面；后续同步会自动拒绝覆盖未经记录的手工修改，防止内容静默丢失。

## 单一数据源架构

- **唯一权威源**：`manual/` 下的全部手册章节，以及仓库根目录的 [CHANGELOG.md](../CHANGELOG.md)、[CHANGELOG.zh-CN.md](../CHANGELOG.zh-CN.md)、[CONTRIBUTING.md](../CONTRIBUTING.md) 和 [CONTRIBUTING.zh-CN.md](../CONTRIBUTING.zh-CN.md)。
- **生成与同步工具**：[scripts/wiki.py](../scripts/wiki.py) 通过 `SECTIONS` 与 `SHARED` 将每份源文档映射到稳定的 Wiki 页面名（英文 `<Slug>`、简体中文 `<Slug>-zh-CN`），并自动生成 `_Sidebar.md` 和 `_Footer.md`。
- **一致性约束**：
  - `manual/` 下的每个 `.md` 文件都必须在 `scripts/wiki.py` 中登记（不允许存在未登记页面或缺失源文件）。
  - 每组中英文页面必须保持围栏代码块完全一致（由 [scripts/check-docs.py](../scripts/check-docs.py) 校验），并互相链接对方语言页面（由 `scripts/wiki.py check` 校验）。
  - `_Sidebar.md` 必须能到达每一个已发布正文页面。

## 链接与图片转换规则

在围栏代码块之外，`scripts/wiki.py` 会自动转换相对 Markdown 链接，同时保持代码块内的示例原样不变：

| 源链接目标 | GitHub Wiki 输出 | 本地预览（`--local`） |
|---|---|---|
| 已在 `scripts/wiki.py` 映射的另一文档 | `https://github.com/W-874/Serial-Experiments-Shell/wiki/<Slug>` | `<Slug>.md` |
| 仓库内的 Markdown 图片链接 | `https://raw.githubusercontent.com/W-874/Serial-Experiments-Shell/main/<path>` | 指向本地资源文件的相对路径 |
| 非 Wiki 映射的源码文件或目录 | `https://github.com/W-874/Serial-Experiments-Shell/blob/main/<path>`（或 `tree/main/...`） | 指向本地文件或目录的相对路径 |
| 外部 `https://`、`http://`、`mailto:` 或 `#anchor` | 原样保留 | 原样保留 |

## 本地校验与预览

在仓库根目录使用 Python 3.11 或更高版本运行以下命令。输出目录必须位于源码仓库**之外**且尚未存在：

```sh
python3 scripts/check-docs.py
python3 scripts/wiki.py check
python3 scripts/test-wiki.py
python3 scripts/wiki.py build --local --out ../ses-wiki-preview
python3 scripts/wiki.py build --out ../ses-wiki-github
```

- `scripts/wiki.py check` 校验生成结果的可复现性、页面完整覆盖、侧边栏可达性、未转换相对链接以及中英文切换链接。
- `scripts/test-wiki.py` 运行单元测试，覆盖手工修改保护、大小写/别名/子目录冲突、符号链接拒绝、本地预览可达性和代码块保护。
- 同步前可在本地 Markdown 阅读器中打开 `../ses-wiki-preview/Home.md`，检查页面跳转与图片显示。

## 安全同步流程

仅在文档改动已合入 `main` 且 `main` 的 CI 通过**之后**再同步 Wiki，因为生成结果中的图片和源码链接指向 `main`。

1. 在源码目录之外维护一份独立的 Wiki 仓库克隆：

```sh
git clone https://github.com/W-874/Serial-Experiments-Shell.wiki.git ../ses-wiki
```

2. 先拉取远端最新记录，确认本地 Wiki 克隆干净：

```sh
git -C ../ses-wiki pull --ff-only
git -C ../ses-wiki status
```

3. 先执行干跑同步（dry-run），逐条核对计划中的 `add`、`update` 与 `remove`：

```sh
python3 scripts/wiki.py sync --wiki ../ses-wiki
```

4. 确认无误后应用写入、检查差异并正常提交推送（禁止对 Wiki 强推）：

```sh
python3 scripts/wiki.py sync --wiki ../ses-wiki --apply
git -C ../ses-wiki status
git -C ../ses-wiki diff --stat
git -C ../ses-wiki add -A
git -C ../ses-wiki commit -m "docs(wiki): sync manual from main"
git -C ../ses-wiki push origin master
```

5. 推送完成后，再次运行 `python3 scripts/wiki.py sync --wiki ../ses-wiki`（或在新克隆上检查），确认输出 `Dry run 0 changes`，随后在线抽查 `Home`、`Home-zh-CN`、`_Sidebar` 与图片加载。

## 手工修改保护机制

每个由工具生成的页面首行都带有包含 SHA-256 摘要和文件名的 HTML 注释标记：

```html
<!-- SES Wiki | scripts/wiki.py | sha256=<digest> | <Page>.md -->
```

在写入任何文件前，只要检测到以下任一情况，`scripts/wiki.py sync` 就会直接中止：

- 目标目录位于源码仓库内部、不是干净的 Git 克隆根目录，或 `origin` 不是 SES Wiki 仓库。
- 任何先前生成的页面（包括即将移除的退役页面）在生成后被手工修改，导致正文与首行 SHA-256 不一致。
- 未托管页面与托管页面名发生冲突，包括大小写、扩展名或子目录别名冲突（例如 `home.md`、`HOME.markdown` 或 `folder/Home.md`）。
- Wiki 克隆中存在符号链接。

名称不冲突的手工页面会被原样保留。只有内容仅为单行 `Serial Experiments Shell` 的初始占位 `Home.md`，才允许在显式传入 `--adopt-home` 时被接管。如果有人在 GitHub 上直接修改了已生成页面，请先将所需改动合回 `manual/`，再在 Wiki 克隆中明确处理冲突后执行正常同步。

## 新增、移动或下线页面

1. 在 `manual/` 下同时新增或移动英文（`foo.md`）与简体中文（`foo.zh-CN.md`）页面，保持围栏代码块一致并互相链接对方语言。
2. 更新 [scripts/wiki.py](../scripts/wiki.py) 中的 `SECTIONS`；移动源文件时尽量保持原有 Wiki 页面名不变，以免破坏外部链接。
3. 更新 `README.md`、`README.zh-CN.md` 和 `manual/` 中的相关入口链接。
4. 重新运行 `python3 scripts/check-docs.py`、`python3 scripts/wiki.py check` 和 `python3 scripts/test-wiki.py`。
5. 从 `SECTIONS` 移除某页面后，只有当该旧页面的 SHA-256 仍与托管标记一致时，`scripts/wiki.py sync` 才会自动删除它。
