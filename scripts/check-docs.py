"""Check relative links, images, local anchors and paired manual examples."""
from pathlib import Path
import re
import subprocess
from urllib.parse import unquote

root = Path(__file__).resolve().parents[1]
files = subprocess.check_output(["git", "ls-files", "-z", "*.md"], cwd=root).decode().split("\0")
pages = {root / name: (root / name).read_text() for name in files if name}
links = pairs = 0
errors = []


def anchors(page):
    for title in re.findall(r"^#+ (.+)$", page, re.M):
        yield re.sub(r"[^\w -]", "", title.lower()).replace(" ", "-")
    yield from re.findall(r'<a (?:id|name)="([^"]+)"', page)


def blocks(page):
    return re.findall(r"^```\w*\n(.*?)^```", page, re.M | re.S)


for path, page in pages.items():
    name = path.relative_to(root)
    for url in re.findall(r"\]\(([^)\n]+)\)", re.sub(r"^```.*?^```", "", page, flags=re.M | re.S)):
        if url.startswith(("https://", "http://", "mailto:")):
            continue
        ref, _, fragment = unquote(url).partition("#")
        target = (path.parent / ref).resolve() if ref else path
        if not target.is_relative_to(root) or not target.exists():
            errors.append(f"{name} missing {url}")
        elif fragment and target in pages and fragment not in anchors(pages[target]):
            errors.append(f"{name} missing anchor {url}")
        links += 1
    if path.name.endswith(".zh-CN.md"):
        english = path.with_name(path.name.removesuffix(".zh-CN.md") + ".md")
        if english not in pages or blocks(pages[english]) != blocks(page):
            errors.append(f"{name} examples differ between languages")
        pairs += 1
if errors:
    raise SystemExit("\n".join(errors))
print(f"{len(pages)} Markdown files, {links} local links and {pairs} bilingual pairs checked")
