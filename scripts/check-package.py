"""Exercise the installed Nix binary in an empty directory without font lookup.

The user's files are supplied by path. Never modify Fontconfig or the desktop.
"""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile


def check(package):
    program = package / "bin/ses"
    installed = [p for p in package.rglob("*") if p.is_file() or p.is_symlink()]
    if installed != [program] or program.is_symlink():
        raise RuntimeError(f"expected a single installed executable, found {installed}")
    closure = subprocess.check_output(
        ["nix", "path-info", "--offline", "--recursive", package], text=True,
    ).splitlines()
    media = {".woff", ".woff2", ".ttf", ".ttc", ".otf", ".otc",
             ".png", ".webp", ".jpeg", ".jpg", ".svg"}
    unexpected = [p for root in closure for p in Path(root).rglob("*")
                  if p.suffix.lower() in media and p.is_file()]
    if unexpected:
        raise RuntimeError(f"runtime closure contains fonts or media: {unexpected}")
    print(f"bin/ses: {program.stat().st_size} bytes. {len(closure)} paths, no font/image files.")

    with tempfile.TemporaryDirectory(prefix="ses-package-") as folder:
        work = Path(folder)

        def run(*args, error=None):
            result = subprocess.run([program, *args], cwd=work, capture_output=True,
                                    env={"PATH": str(work), "HOME": str(work)}, timeout=10)
            if error:
                if result.returncode != 1 or error not in result.stderr:
                    raise RuntimeError(f"{args}: expected {error!r}, got {result!r}")
            elif result.returncode:
                raise RuntimeError(f"{args}: {result.stderr!r}")

        run("render", "hub", error=b"missing text font")
        config = work / "ses.toml"
        theme = "[theme]\n"
        for field, family in (("font", "JetBrains Mono"), ("cjkFont", "Noto Sans CJK SC"),
                              ("iconFont", "JetBrainsMono Nerd Font")):
            file = subprocess.check_output(
                ["fc-match", "--format=%{file}", "--", family], text=True,
            )
            if not Path(file).is_absolute() or not Path(file).is_file():
                raise RuntimeError(f"system font unavailable for {family}")
            theme += f"{field} = {json.dumps(file, ensure_ascii=False)}\n"
        config.write_text(theme)
        run("render", "hub", "--config", config)
        run("render", "nearby", "--config", config, error=b"fixtures/nearby.json")
        snapshot = Path("fixtures/nearby.json").resolve(strict=True)
        config.write_text(theme + "[extensions.nearby]\nenable=true\nsnapshot="
                          + json.dumps(str(snapshot), ensure_ascii=False))
        run("render", "nearby", "--config", config)
        for file in ("hub.png", "nearby.png"):
            if not (work / file).read_bytes().startswith(b"\x89PNG\r\n\x1a\n"):
                raise RuntimeError(f"missing or invalid output: {file}")
    print("No font or snapshot fallback in the package. Explicit local files work without PATH.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("package", type=Path, nargs="?", default=Path("result"))
    check(parser.parse_args().package.resolve(strict=True))
