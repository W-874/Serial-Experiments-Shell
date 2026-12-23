# Maintaining the GitHub Wiki

[简体中文](wiki.zh-CN.md) · [Manual](README.md) · [Development](development/README.md) · [Contributing](../CONTRIBUTING.md)

The SES GitHub Wiki is generated from the maintained Markdown files in this repository. Do not edit generated pages directly in the GitHub Wiki web editor; future syncs will reject unrecorded edits so manual changes are never silently overwritten.

## Single-source architecture

- **Source of truth**: All handbook chapters under `manual/` plus the root [CHANGELOG.md](../CHANGELOG.md), [CHANGELOG.zh-CN.md](../CHANGELOG.zh-CN.md), [CONTRIBUTING.md](../CONTRIBUTING.md) and [CONTRIBUTING.zh-CN.md](../CONTRIBUTING.zh-CN.md).
- **Generator and sync tool**: [scripts/wiki.py](../scripts/wiki.py) maps every source file in `SECTIONS` and `SHARED` to a stable Wiki slug (`<Slug>` in English and `<Slug>-zh-CN` in Simplified Chinese) and generates `_Sidebar.md` and `_Footer.md`.
- **Parity requirements**:
  - Every `manual/**/*.md` file must be registered in `scripts/wiki.py` (no orphaned pages, no missing sources).
  - Every bilingual pair must keep identical fenced code blocks (checked by [scripts/check-docs.py](../scripts/check-docs.py)) and link to its peer language page (checked by `scripts/wiki.py check`).
  - `_Sidebar.md` must reach every published content page.

## Link and image conversion rules

Outside fenced code blocks, `scripts/wiki.py` rewrites relative Markdown links automatically while leaving literal examples inside code fences untouched:

| Source target | GitHub Wiki output | Local preview (`--local`) |
|---|---|---|
| Another page mapped in `scripts/wiki.py` | `https://github.com/W-874/Serial-Experiments-Shell/wiki/<Slug>` | `<Slug>.md` |
| Repository image links | `https://raw.githubusercontent.com/W-874/Serial-Experiments-Shell/main/<path>` | Relative path to the local asset |
| Non-Wiki source file or directory | `https://github.com/W-874/Serial-Experiments-Shell/blob/main/<path>` (or `tree/main/...`) | Relative path to the local file/directory |
| External `https://`, `http://`, `mailto:` or `#anchor` | Preserved verbatim | Preserved verbatim |

## Validate and preview locally

Run these commands from the repository root using Python 3.11 or newer. Choose fresh output directories **outside** the repository tree:

```sh
python3 scripts/check-docs.py
python3 scripts/wiki.py check
python3 scripts/test-wiki.py
python3 scripts/wiki.py build --local --out ../ses-wiki-preview
python3 scripts/wiki.py build --out ../ses-wiki-github
```

- `scripts/wiki.py check` verifies reproducibility, page coverage, sidebar reachability, unconverted relative links and bilingual switches.
- `scripts/test-wiki.py` runs unit tests covering manual-edit protection, alias/path collisions, symlink refusal, local preview resolution and fenced code preservation.
- Open `../ses-wiki-preview/Home.md` in a local Markdown viewer to verify navigation and local images before syncing.

## Safe synchronization workflow

Sync the Wiki **only after** documentation changes are merged into `main` and CI is green on `main`, because generated image and source-file links point to `main`.

1. Maintain a separate clone of the Wiki repository outside the source checkout:

```sh
git clone https://github.com/W-874/Serial-Experiments-Shell.wiki.git ../ses-wiki
```

2. Pull the latest remote Wiki history and verify the clone is clean:

```sh
git -C ../ses-wiki pull --ff-only
git -C ../ses-wiki status
```

3. Run a dry-run sync first and inspect every planned `add`, `update` or `remove`:

```sh
python3 scripts/wiki.py sync --wiki ../ses-wiki
```

4. Apply the plan, inspect the diff, commit and push normally (never force-push the Wiki):

```sh
python3 scripts/wiki.py sync --wiki ../ses-wiki --apply
git -C ../ses-wiki status
git -C ../ses-wiki diff --stat
git -C ../ses-wiki add -A
git -C ../ses-wiki commit -m "docs(wiki): sync manual from main"
git -C ../ses-wiki push origin master
```

5. After pushing, re-run `python3 scripts/wiki.py sync --wiki ../ses-wiki` (or against a fresh clone) and confirm it reports `Dry run 0 changes`, then spot-check `Home`, `Home-zh-CN`, `_Sidebar` and rendered images on GitHub.

## Manual-edit protection

Every generated file begins with an HTML comment containing its SHA-256 hash and filename:

```html
<!-- SES Wiki | scripts/wiki.py | sha256=<digest> | <Page>.md -->
```

Before writing a single file, `scripts/wiki.py sync` refuses to proceed if any of the following is true:

- The target path is inside the source repository, is not a clean Git checkout root, or its `origin` does not match the SES Wiki repository.
- Any previously generated page (including a retired page about to be removed) was edited after generation so its SHA-256 no longer matches the header.
- An unmanaged page collides with a managed slug, including case, extension or subdirectory aliases (for example `home.md`, `HOME.markdown` or `folder/Home.md`).
- Any symlink exists in the Wiki checkout.

Unmanaged pages whose names do not collide with any managed slug are preserved untouched. Only the initial single-line placeholder `Home.md` containing `Serial Experiments Shell` can be replaced explicitly via `--adopt-home`. If a manual edit was made to a generated page on GitHub, port the desired change into `manual/` first, update or revert the Wiki file intentionally, and then sync normally.

## Adding, moving or retiring a page

1. Create or move both the English (`foo.md`) and Simplified Chinese (`foo.zh-CN.md`) files under `manual/`, keeping fenced code blocks identical and linking the two languages to each other.
2. Update `SECTIONS` in [scripts/wiki.py](../scripts/wiki.py) while keeping existing Wiki slugs stable whenever a source file moves.
3. Update inbound links across `README.md`, `README.zh-CN.md` and `manual/`.
4. Re-run `python3 scripts/check-docs.py`, `python3 scripts/wiki.py check` and `python3 scripts/test-wiki.py`.
5. When a page is intentionally retired from `SECTIONS`, `scripts/wiki.py sync` removes the old generated file automatically only if its hash still matches its managed header.
