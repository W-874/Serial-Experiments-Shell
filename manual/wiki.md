# Publishing the Wiki

[简体中文](wiki.zh-CN.md) · [Manual](README.md)

Edit the Markdown in [the manual](README.md), [changelog](../CHANGELOG.md) or [contribution guide](../CONTRIBUTING.md). The [Wiki generator](../scripts/wiki.py) copies these sources to a separate Git repository. An edit made only through the Wiki web interface can block the next sync.

## Add or move a page

Create both `foo.md` and `foo.zh-CN.md` and link them to each other. Write the prose for each audience and keep fenced examples identical. Register the pair in `SECTIONS`. Its order controls the sidebar. Keep the old Wiki slug when moving a source and update incoming links in both READMEs and the manual. The generated bilingual [dependency table](development/dependencies.md) is shared.

Write relative links as you would elsewhere in the repository. The generator converts links outside fenced examples.

| Source target | GitHub Wiki output | Local preview (`--local`) |
|---|---|---|
| Another page mapped in `scripts/wiki.py` | `https://github.com/W-874/Serial-Experiments-Shell/wiki/<Slug>` | `<Slug>.md` |
| Repository image links | `https://raw.githubusercontent.com/W-874/Serial-Experiments-Shell/main/<path>` | Relative path to the local asset |
| Non-Wiki source file or directory | `https://github.com/W-874/Serial-Experiments-Shell/blob/main/<path>` (or `tree/main/...`) | Relative path to the local file/directory |
| External `https://`, `http://`, `mailto:` or `#anchor` | Preserved verbatim | Preserved verbatim |

## Preview a change

From the repository root, run these commands in sh, Bash, zsh or fish with Python 3.11 or newer. Give each build a new output directory outside the repository.

```sh
python3 scripts/check-docs.py
python3 scripts/wiki.py check
python3 scripts/test-wiki.py
python3 scripts/wiki.py build --local --out ../ses-wiki-preview
python3 scripts/wiki.py build --out ../ses-wiki-github
```

Open `../ses-wiki-preview/Home.md` in a Markdown viewer to follow local links. The second build uses GitHub destinations. The checks cover reproducibility, source coverage, sidebar navigation, language links and images. [Sync tests](../scripts/test-wiki.py) exercise edit protection and filename collisions.

## Publish from main

After merging the sources to `main` and checking the workflow, use that revision for publication. Images and code links point to `main`. Clone the Wiki once as a sibling of the project.

```sh
git clone https://github.com/W-874/Serial-Experiments-Shell.wiki.git ../ses-wiki
```

Before each update, fetch other contributors’ changes. Start with a clean checkout. The sync command without `--apply` only prints a plan.

```sh
git -C ../ses-wiki pull --ff-only
git -C ../ses-wiki status
```

```sh
python3 scripts/wiki.py sync --wiki ../ses-wiki
```

Review proposed additions, updates and removals. Apply the plan, inspect the diff and push a normal commit. If the remote moved meanwhile, reconcile it and inspect the plan again.

```sh
python3 scripts/wiki.py sync --wiki ../ses-wiki --apply
git -C ../ses-wiki status
git -C ../ses-wiki diff --stat
git -C ../ses-wiki add -A
git -C ../ses-wiki commit -m "docs(wiki): sync manual from main"
git -C ../ses-wiki push origin master
```

Run the dry run again. Expect `Dry run 0 changes`. Open both home pages on GitHub and follow a sidebar link, language switch and image.

## When a sync stops

Each managed file starts with a filename and content hash.

```html
<!-- SES Wiki | scripts/wiki.py | sha256=<digest> | <Page>.md -->
```

The sync checks all files before writing. It rejects a target inside the source tree, an unsuitable or dirty Git checkout, symlinks, edited managed files and collisions with unmanaged names, including aliases differing only by case or extension. Retiring a page from `SECTIONS` only removes an unchanged generated copy. Unrelated pages stay in place.

Compare a manual edit with the source, carry the desired text into the manual, then resolve the Wiki copy deliberately before retrying. `--adopt-home` applies only to the original one-line `Home.md` containing `Serial Experiments Shell`.
