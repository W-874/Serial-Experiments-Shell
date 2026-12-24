"""Build, validate and safely sync the SES GitHub Wiki using Python 3.11+."""

import argparse
from dataclasses import dataclass
import hashlib
import os
from pathlib import Path
import re
import subprocess
import tempfile
import unicodedata
from urllib.parse import quote, unquote


ROOT = Path(__file__).resolve().parents[1]
REPO = "W-874/Serial-Experiments-Shell"
BASE = f"https://github.com/{REPO}"
WIKI = f"{BASE}/wiki/"
RAW = f"https://raw.githubusercontent.com/{REPO}/main/"
LANGS = ("", ".zh-CN")
# Paths are relative to manual/ unless prefixed by ../. Keep slugs stable
# across translations and source moves. The same list drives the sidebar.
SECTIONS = {
    "Start · 入门": [
        ("README", "Home", "Home", "首页"),
        ("overview", "Overview", "Overview & FAQ", "概览与常见问题"),
        ("gallery", "Gallery", "Gallery", "截图"),
        ("getting-started/README", "Installation", "Installation", "安装"),
        ("getting-started/tutorial", "First-session", "Quick start", "快速开始"),
        ("getting-started/autostart", "Autostart", "Autostart", "随桌面启动"),
        ("getting-started/migration", "Migration", "Migration", "共用与迁移"),
        ("getting-started/troubleshooting", "Troubleshooting", "Troubleshooting", "故障排查"),
    ],
    "Configuration · 配置": [
        ("configuration/README", "Configuration", "Configuration", "配置手册"),
        ("configuration/fields", "Fields", "All fields", "全部字段"),
        ("configuration/cookbook", "Cookbook", "Configuration examples", "配置示例"),
        ("integration/themes", "Themes", "Appearance & export", "外观与导出"),
        ("integration/palettes", "Palettes", "Palettes", "调色板"),
    ],
    "Features · 功能": [
        ("modules/README", "Modules", "Module index", "模块索引"),
        ("modules/bar", "Bar", "Bar & clock", "顶栏与时钟"),
        ("modules/panels", "Panels", "Hub & controls", "信息与控制中心"),
        ("modules/launcher", "Launcher", "Launcher", "应用启动器"),
        ("modules/audio", "Audio", "Audio & mic", "音频与麦克风"),
        ("modules/media", "Media", "Media", "媒体"),
        ("modules/power", "Power", "Power & brightness", "电源与亮度"),
        ("modules/radios", "Radios", "Network & Bluetooth", "网络与蓝牙"),
        ("modules/notifications", "Notifications", "Notifications", "通知"),
        ("modules/tray", "Tray", "System tray", "系统托盘"),
        ("modules/clipboard", "Clipboard", "Clipboard", "剪贴板"),
        ("modules/display", "Displays", "Displays & OSD", "显示器与屏幕提示"),
        ("modules/session", "Session", "Session & lock", "会话与锁屏"),
    ],
    "Integration · 集成": [
        ("integration/compositors", "Compositors", "Compositors & shortcuts", "合成器与快捷键"),
        ("integration/authentication", "Lock-and-login", "Lock and login", "锁屏与登录"),
        ("integration/nix", "Nix", "NixOS & Home Manager", "Nix 配置"),
        ("integration/cli", "CLI-and-IPC", "Command line", "命令行"),
        ("integration/ipc", "IPC", "IPC & scripts", "IPC 与脚本"),
        ("integration/environment", "Environment", "Environment", "环境变量"),
    ],
    "Reference · 参考": [
        ("security", "Security", "Security & privacy", "安全与隐私"),
        ("glossary", "Glossary", "Glossary", "中英文术语表"),
        ("../CHANGELOG", "Changelog", "Changelog", "更新日志"),
        ("development/provenance", "Provenance", "Credits & licenses", "来源与授权"),
    ],
    "Development · 开发": [
        ("development/README", "Development", "Build from source", "开发环境与构建"),
        ("development/authentication", "Authentication-security", "Authentication security", "认证安全"),
        ("development/architecture", "Architecture", "Architecture", "架构"),
        ("development/testing", "Testing", "Testing", "测试与视觉回归"),
        ("performance/README", "Performance", "Performance", "性能"),
        ("../CONTRIBUTING", "Contributing", "Contributing", "参与贡献"),
        ("wiki", "Wiki-maintenance", "Wiki maintenance", "文档维护"),
        ("release", "Releases", "Release policy", "版本与发布"),
    ],
}
# The dependency inventory is one generated bilingual table.
SHARED = {"manual/development/dependencies.md": "Dependencies"}
MARK = "<!-- SES Wiki | scripts/wiki.py | sha256="
FENCE = re.compile(r"^ {0,3}(`{3,}|~{3,})")
LINK = re.compile(r"(?P<label>!?\[[^\]\n]*\]\()(?P<url>[^()\s]+(?:\([^()\n]*\)[^()\s]*)*)\)")
EXTERNAL = ("https://", "http://", "mailto:")


def transform(text, apply):
    """Apply to ordinary Markdown lines only. Keep literal examples verbatim."""
    result = []
    fence = None
    for line in text.splitlines(keepends=True):
        if fence:
            if re.fullmatch(rf" {{0,3}}{fence[0]}{{{len(fence)},}}\s*", line):
                fence = None
        elif opening := FENCE.match(line):
            fence = opening[1]
        else:
            line = apply(line)
        result.append(line)
    if fence:
        raise ValueError("unclosed fenced code block")
    return "".join(result)


def local_target(source, url):
    ref, _, anchor = url.partition("#")
    path = (source.parent / unquote(ref)).resolve() if ref else source
    if not path.is_relative_to(ROOT) or not path.exists():
        raise ValueError(f"{source.relative_to(ROOT)}: missing or unsafe target {url}")
    return path, anchor


def index():
    pages = {ROOT / path: slug for path, slug in SHARED.items()}
    for entries in SECTIONS.values():
        for path, slug, _, _ in entries:
            for lang in LANGS:
                src = (ROOT / "manual" / (path + lang + ".md")).resolve()
                dest = slug + ("-zh-CN" if lang else "")
                if src in pages or dest.lower() in {s.lower() for s in pages.values()}:
                    raise ValueError(f"duplicate source or page {dest}")
                pages[src] = dest
    extra = sorted(path.relative_to(ROOT) for path in (ROOT / "manual").rglob("*.md")
                   if path not in pages)
    missing = sorted(path.relative_to(ROOT) for path in pages if not path.is_file())
    if extra or missing:
        raise ValueError(f"unlisted pages {extra}, missing pages {missing}")
    return pages


def managed(name, body):
    data = body if isinstance(body, bytes) else body.encode()
    return f"{MARK}{hashlib.sha256(data).hexdigest()} | {name} -->\n".encode() + data


def generate(preview=None):
    """Return the exact bytes to publish, or a locally navigable preview."""
    pages = index()
    result = {}

    def page_url(slug):
        return slug + ".md" if preview else WIKI + slug

    def link(match):
        url = match["url"]
        if url.startswith(EXTERNAL) or url.startswith("#"):
            return match[0]
        target, fragment = local_target(source, url)
        rel = quote(target.relative_to(ROOT).as_posix())
        if target in pages:
            dest = page_url(pages[target])
        elif preview:
            dest = quote(os.path.relpath(target, preview))
        elif match["label"].startswith("!"):
            dest = RAW + rel
        else:
            kind = "tree" if target.is_dir() else "blob"
            dest = f"{BASE}/{kind}/main/{rel}"
        return match["label"] + dest + ("#" + fragment if fragment else "") + ")"

    for source, slug in pages.items():
        body = transform(source.read_text(), lambda line: LINK.sub(link, line))
        result[slug + ".md"] = managed(slug + ".md", body)

    nav = []
    for heading, entries in SECTIONS.items():
        nav.extend([f"**{heading}**", ""])
        for _, slug, en, zh in entries:
            nav.append(f"- [{en}]({page_url(slug)}) · [{zh}]({page_url(slug + '-zh-CN')})")
        nav.append("")
    nav.append(f"- [Dependencies · 依赖清单]({page_url('Dependencies')})")
    result["_Sidebar.md"] = managed("_Sidebar.md", "\n".join(nav) + "\n")
    footer = (f"[SES]({BASE}) · [Home]({page_url('Home')}) · [中文首页]({page_url('Home-zh-CN')})"
              f" · [Edit the manual]({page_url('Wiki-maintenance')})"
              f" · [维护手册]({page_url('Wiki-maintenance-zh-CN')})"
              f" · [GPL-3.0-or-later]({BASE}/blob/main/LICENSE)"
              f" · [Credits · 署名]({BASE}/blob/main/THIRD_PARTY_NOTICES.md)\n")
    result["_Footer.md"] = managed("_Footer.md", footer)
    return result


def check(files):
    pages = {name.removesuffix(".md") for name in files}
    for name, data in files.items():
        links = []

        def collect(line):
            links.extend(m["url"].partition("#")[0] for m in LINK.finditer(line))
            return line

        transform(data.decode(), collect)
        for url in links:
            if url.startswith(WIKI) and url[len(WIKI):] not in pages:
                raise ValueError(f"{name}: unknown Wiki page {url}")
            if url and not url.startswith(EXTERNAL):
                raise ValueError(f"{name}: unconverted link {url}")
        if name == "_Sidebar.md":
            unreachable = {s for s in pages if not s.startswith("_") and WIKI + s not in links}
            if unreachable:
                raise ValueError(f"unreachable pages: {sorted(unreachable)}")
        elif name not in ("_Footer.md", "Dependencies.md"):
            slug = name.removesuffix(".md")
            peer = slug.removesuffix("-zh-CN") if slug.endswith("-zh-CN") else slug + "-zh-CN"
            if WIKI + peer not in links:
                raise ValueError(f"{name}: missing language switch to {peer}")


def outside(path):
    path = path.resolve()
    if path.is_relative_to(ROOT) or ROOT.is_relative_to(path):
        raise ValueError("choose a separate directory outside the source repository")
    return path


def git(folder, *args):
    return subprocess.check_output(["git", "-C", folder, *args], text=True).strip()


def verify_clone(folder):
    outside(folder)
    if not folder.is_dir() or Path(git(folder, "rev-parse", "--show-toplevel")) != folder:
        raise ValueError("expected a separate Wiki checkout root")
    if not re.fullmatch(rf"(?:https://github\.com/|git@github\.com:){re.escape(REPO)}\.wiki(?:\.git)?",
                        git(folder, "remote", "get-url", "origin"), re.I):
        raise ValueError("origin must point to the SES Wiki repository")
    if git(folder, "status", "--porcelain", "--untracked-files=all"):
        raise ValueError("Wiki checkout has local changes; review and commit them first")


def alias(name):
    # A different Gollum format or spelling may still claim the same route.
    return unicodedata.normalize("NFC", Path(name).stem).casefold().replace(" ", "-")


@dataclass(frozen=True)
class Change:
    path: Path
    before: bytes | None
    after: bytes | None

    def operation(self):
        return "add" if self.before is None else "remove" if self.after is None else "update"


def plan(folder, files, adopt_home=False):
    """Refuse an unsafe plan before touching any page, including stale pages."""
    wanted = {alias(name): name for name in files}
    changes = []
    for path in sorted(folder.rglob("*")):
        if ".git" in path.relative_to(folder).parts:
            continue
        if path.is_symlink():
            raise ValueError(f"refusing Wiki symlink {path.name}")
        name = wanted.get(alias(path.name))
        if name and (name != path.name or path.parent != folder or not path.is_file()):
            raise ValueError(f"{path.name} collides with {name}")
        if path.parent != folder or not path.is_file() or (not name and path.suffix != ".md"):
            continue
        data = path.read_bytes()
        if data.startswith(MARK.encode()):
            if data != managed(path.name, data.partition(b"\n")[2]):
                raise ValueError(f"{path.name} was manually edited")
        elif not name:
            continue
        elif not (adopt_home and name == "Home.md" and data.strip() == b"Serial Experiments Shell"):
            raise ValueError(f"unmanaged page {path.name} would be overwritten")
        if files.get(path.name) != data:
            changes.append(Change(path, data, files.get(path.name)))
    for name, data in sorted(files.items()):
        path = folder / name
        if not path.exists():
            changes.append(Change(path, None, data))
    return changes


def apply_plan(changes):
    for item in changes:
        path = item.path
        if path.is_symlink() or (path.read_bytes() if path.exists() else None) != item.before:
            raise ValueError(f"{path.name} changed during sync")
    for item in changes:
        if item.after is None:
            item.path.unlink()
        elif item.before is None:
            with item.path.open("xb") as target:
                target.write(item.after)
        else:
            with tempfile.NamedTemporaryFile(dir=item.path.parent, delete=False) as tmp:
                tmp.write(item.after)
            os.replace(tmp.name, item.path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_subparsers(dest="command", required=True)
    modes.add_parser("check")
    build = modes.add_parser("build")
    build.add_argument("--out", type=Path, required=True, help="new directory outside the source tree")
    build.add_argument("--local", action="store_true", help="link to local Markdown and assets")
    sync = modes.add_parser("sync")
    sync.add_argument("--wiki", type=Path, required=True, help="clean SES Wiki clone")
    sync.add_argument("--apply", action="store_true", help="write files without committing or pushing")
    sync.add_argument("--adopt-home", action="store_true",
                      help="replace only the initial one-line 'Serial Experiments Shell' stub")
    args = parser.parse_args()
    files = generate()
    check(files)
    if args.command == "check":
        if files != generate():
            raise ValueError("Wiki build is not reproducible")
        print(f"{len(files) - 2} Wiki pages, sidebar, footer and language switches verified")
    elif args.command == "build":
        folder = outside(args.out)
        folder.mkdir(parents=True, exist_ok=False)
        for name, content in (generate(folder) if args.local else files).items():
            (folder / name).write_bytes(content)
        print(folder / "Home.md")
    else:
        folder = outside(args.wiki)
        verify_clone(folder)
        changes = plan(folder, files, args.adopt_home)
        for change in changes:
            print(change.operation(), change.path.name)
        if args.apply:
            apply_plan(changes)
        print("Applied" if args.apply else "Dry run", len(changes), "changes")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        raise SystemExit(str(error)) from error
