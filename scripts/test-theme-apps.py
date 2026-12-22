"""Check repository color fragments with six real parsers in a temporary HOME.

Run via nix develop .#theme-test. No compositor, user configuration or daemon
is needed. Only trusted repository fixtures are accepted as templates.
"""
import argparse
from contextlib import chdir
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import tomllib


TEMPLATES = Path(__file__).resolve().parents[1] / "examples/themes"
# Fixed parser program. Template data is read from the file, never interpolated
# into code. Kitty runs its own bundled Python, independent of the system one.
KITTY = """
from kitty.config import parse_config
import json
errors = []
with open('kitty.conf', encoding='utf-8') as f:
    options = parse_config(f, accumulate_bad_lines=errors, allow_geninclude=False)
assert not errors, errors
keys = ('background', 'foreground', 'cursor', 'cursor_text_color',
        'selection_background', 'selection_foreground')
print(json.dumps({key: f'#{int(options[key]):06x}' for key in keys}))
"""


def run(*args):
    return subprocess.run(args, check=True, timeout=10, text=True,
                          stdin=subprocess.DEVNULL, stdout=subprocess.PIPE).stdout


def check(binary, preset, gtk):
    args = (binary, "theme", "export", "--preset", preset)
    colors = json.loads(run(*args))["colors"]
    for path in sorted(TEMPLATES.glob("*.tmpl")):
        text = run(*args, "--template", path)
        assert "{{" not in text, (path, preset)
        Path(path.stem).write_text(text, encoding="utf-8")
    run("foot", "--check-config", "--config=foot.ini")
    run("fuzzel", "--check-config", "--config=fuzzel.ini")
    run("niri", "validate", "-c", "niri.kdl")
    result = run("alacritty", "migrate", "--dry-run", "--skip-imports",
                 "--config-file", "alacritty.toml")
    # Alacritty 0.17 delimits the converted document in dry-run output.
    converted = result.split("-----v", 1)[1].split("^-----", 1)[0]
    assert tomllib.loads(converted) == tomllib.loads(Path("alacritty.toml").read_text())
    parsed = json.loads(run("kitty", "+runpy", KITTY))
    assert parsed == {
        "background": colors["background"], "foreground": colors["foreground"],
        "cursor": colors["accent"], "cursor_text_color": colors["onAccent"],
        "selection_background": colors["accent"], "selection_foreground": colors["onAccent"],
    }
    errors = []
    css = gtk.CssProvider()
    css.connect("parsing-error", lambda provider, section, error: errors.append(str(error)))
    css.load_from_string(Path("gtk.css").read_text(encoding="utf-8"))
    assert not errors, (preset, errors)
    print(f"{preset} passed all six application parsers")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/debug/ses"))
    binary = parser.parse_args().binary.resolve(strict=True)
    with TemporaryDirectory(prefix="ses-app-themes-") as tmp:
        for name in list(os.environ):
            if name not in {"PATH", "GI_TYPELIB_PATH", "LANG", "PYTHONPATH"}:
                del os.environ[name]
        os.environ.update(HOME=tmp, XDG_RUNTIME_DIR=tmp, XDG_CONFIG_HOME=tmp)
        import gi
        gi.require_version("Gtk", "4.0")
        from gi.repository import Gtk
        presets = run(binary, "theme", "list").splitlines()
        assert "ses" in presets and len(presets) == len(set(presets)) >= 10
        for preset in presets:
            with TemporaryDirectory(dir=tmp) as work, chdir(work):
                check(binary, preset, Gtk)


if __name__ == "__main__":
    main()
