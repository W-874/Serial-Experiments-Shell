"""Check relative links, images, local anchors, bilingual parity, CLI commands and release consistency."""
import argparse
from pathlib import Path
import re
import subprocess
import tomllib
from urllib.parse import unquote

ROOT = Path(__file__).resolve().parents[1]
VALID_SUBCOMMANDS = {
    "daemon", "open", "toggle", "close", "reload", "stats", "quit",
    "get", "subscribe", "key", "render", "check-config", "theme",
    "config", "wallpaper", "launcher", "help", "-h", "--help", "-V", "--version",
}
VALID_ACTIONS = {
    "config": {"init", "defaults", "presets", "show", "migrate", "help", "-h", "--help"},
    "launcher": {"clear-history", "-h", "--help"},
    "theme": {"list", "licenses", "show", "check", "export", "-h", "--help"},
    "wallpaper": {"set", "get", "reset", "reload", "help", "-h", "--help"},
}
SHARED_ONLY = {"manual/development/dependencies.md"}
BILINGUAL_ROOT = {"README.md", "CHANGELOG.md", "CONTRIBUTING.md"}
FORBIDDEN = [
    ("stale license disclaimer", re.compile(
        r"not selected a project license|Do not assume permission to redistribute SES|尚未选定许可证",
        re.I,
    )),
    ("personal path or private handoff reference", re.compile(
        r"/(?:home|Users)/[a-zA-Z0-9_.-]+|SES-M9-private|SES-private-prep|交接包|交接\.md|\bwalker874\b",
    )),
    ("unresolved placeholder", re.compile(r"\b(?:TODO|TBD|FIXME)\b")),
]
FENCE_RE = re.compile(r"^ {0,3}(`{3,}|~{3,})[ \t]*([\w+-]*)[ \t]*$")
CLI_LINE_RE = re.compile(
    r"^\s*(?:(?:[A-Z_][A-Z0-9_]*=\S+\s+|bash\s+scripts/with-test-fonts\.sh\s+)*)"
    r"(?:\./target/\S+/ses|target/\S+/ses|\./result/bin/ses|ses)\s+([^\s;|&<>#]+)(?:\s+([^\s;|&<>#]+))?"
)


def anchors(page):
    for title in re.findall(r"^#+ (.+)$", page, re.M):
        yield re.sub(r"[^\w -]", "", title.lower()).replace(" ", "-")
    yield from re.findall(r'<a (?:id|name)="([^"]+)"', page)


def split_fences(page):
    """Return (prose_without_fences, list_of_(lang, body))."""
    prose = []
    fenced = []
    fence = None
    lang = ""
    buf = []
    for line in page.splitlines(keepends=True):
        if fence:
            if re.fullmatch(rf" {{0,3}}{fence[0]}{{{len(fence)},}}\s*", line):
                fenced.append((lang, "".join(buf)))
                fence = None
                lang = ""
                buf = []
            else:
                buf.append(line)
        elif m := FENCE_RE.match(line):
            fence = m[1]
            lang = m[2].lower()
        else:
            prose.append(line)
    if fence:
        raise ValueError("unclosed fenced code block")
    return "".join(prose), fenced


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, help="verify CLI --version against Cargo.toml")
    args = parser.parse_args()

    meta = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]
    version = meta["version"]
    license_id = meta["license"]

    files = subprocess.check_output(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "*.md"],
        cwd=ROOT,
    ).decode().split("\0")
    pages = {ROOT / name: (ROOT / name).read_text() for name in files if name and (ROOT / name).is_file()}

    links = pairs = cli_checks = 0
    errors = []
    parsed = {}

    for path, page in sorted(pages.items()):
        name = path.relative_to(ROOT).as_posix()
        try:
            prose, fenced = split_fences(page)
        except ValueError as err:
            errors.append(f"{name}: {err}")
            continue
        parsed[path] = (prose, fenced)

        for label, pattern in FORBIDDEN:
            if m := pattern.search(page):
                line = page.count("\n", 0, m.start()) + 1
                errors.append(f"{name}:{line}: forbidden {label}: {m.group(0)!r}")

        for url in re.findall(r"\]\(([^)\n]+)\)", prose):
            if url.startswith(("https://", "http://", "mailto:")):
                continue
            ref, _, fragment = unquote(url).partition("#")
            target = (path.parent / ref).resolve() if ref else path
            if not target.is_relative_to(ROOT) or not target.exists():
                errors.append(f"{name} missing {url}")
            elif fragment and target in pages and fragment not in anchors(pages[target]):
                errors.append(f"{name} missing anchor {url}")
            links += 1

        for lang, body in fenced:
            if lang not in ("sh", "bash", "shell"):
                continue
            for raw_line in body.splitlines():
                m = CLI_LINE_RE.match(raw_line)
                if not m:
                    continue
                subcmd, second = m.group(1), m.group(2)
                if subcmd not in VALID_SUBCOMMANDS:
                    errors.append(f"{name}: unknown ses subcommand {subcmd!r} in {raw_line.strip()!r}")
                elif subcmd in VALID_ACTIONS and second not in VALID_ACTIONS[subcmd]:
                    errors.append(f"{name}: unknown ses {subcmd} subcommand {second!r} in {raw_line.strip()!r}")
                cli_checks += 1

    for path in sorted(pages):
        name = path.relative_to(ROOT).as_posix()
        if path.name.endswith(".zh-CN.md"):
            english = path.with_name(path.name.removesuffix(".zh-CN.md") + ".md")
            if english not in parsed:
                errors.append(f"{name} missing English counterpart {english.name}")
            else:
                en_blocks = [body for _, body in parsed[english][1]]
                zh_blocks = [body for _, body in parsed[path][1]]
                if en_blocks != zh_blocks:
                    errors.append(f"{name} examples differ between languages")
            pairs += 1
        elif (name.startswith("manual/") and name not in SHARED_ONLY) or name in BILINGUAL_ROOT:
            zh = path.with_name(path.name.removesuffix(".md") + ".zh-CN.md")
            if zh not in pages:
                errors.append(f"{name} missing Simplified Chinese counterpart {zh.name}")

    for changelog in ("CHANGELOG.md", "CHANGELOG.zh-CN.md"):
        text = pages.get(ROOT / changelog, "")
        if f"## [{version}]" not in text:
            errors.append(f"{changelog} missing heading for version {version}")

    for readme in ("README.md", "README.zh-CN.md"):
        text = pages.get(ROOT / readme, "")
        if f"v{version}" not in text:
            errors.append(f"{readme} missing version v{version}")
        if license_id not in text:
            errors.append(f"{readme} missing license {license_id}")

    if args.binary:
        binary = args.binary.resolve(strict=True)
        out = subprocess.check_output([binary, "--version"], text=True, timeout=10).strip()
        expected = f"ses {version}"
        if out != expected:
            errors.append(f"{binary} --version returned {out!r}, expected {expected!r}")

    if errors:
        raise SystemExit("\n".join(errors))
    print(
        f"{len(pages)} Markdown files, {links} local links, {pairs} bilingual pairs "
        f"and {cli_checks} CLI invocations checked"
    )


if __name__ == "__main__":
    main()
