"""Regenerate paired examples and verify SES exports against the native presets."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = ROOT / "examples/declarative"
FILENAMES = {"multiMonitor": "multi-monitor", "lowMemory": "low-memory"}


def config(*args):
    return subprocess.check_output([options.binary, "config", *args], text=True, env=offline)


def evaluate(expression):
    return json.loads(subprocess.check_output(
        ["nix-instantiate", "--eval", "--strict", "--json", "--expr", expression], cwd=ROOT
    ))


def expect(path, content):
    if options.write:
        path.write_text(content)
    elif path.read_text() != content:
        raise SystemExit(f"{path} differs. Regenerate with --write.")


def check_presets():
    presets = evaluate("import ./nix/presets.nix")
    names = config("presets").splitlines()
    if sorted(names) != sorted(presets):
        raise SystemExit("SES and the flake list different presets")
    if config("defaults") != config("defaults", "--preset", "default", "--format", "toml"):
        raise SystemExit("The implicit and named default presets differ")
    for name, settings in presets.items():
        base = EXAMPLES / FILENAMES.get(name, name)
        flags = ["defaults", "--preset", name, "--format"]
        text = config(*flags, "toml")
        module = config(*flags, "nix")
        plain = config(*flags, "nix", "--settings-only")
        for fmt, actual in [
            ("TOML", tomllib.loads(text)),
            ("JSON", json.loads(config(*flags, "json"))),
            ("Nix settings", evaluate(plain)),
        ]:
            if actual != settings:
                raise SystemExit(f"{name} {fmt} differs from the flake")
        if evaluate(f"({module}) {{}}")["programs"]["ses"] != {"enable": True, "settings": settings}:
            raise SystemExit(f"{name} Home Manager module differs from the flake")
        expect(base.with_suffix(".toml"), text)
        expect(base.with_suffix(".nix"), module)


def check_examples():
    for path in [ROOT / "example.toml", *sorted((ROOT / "examples").rglob("*.toml"))]:
        doc = tomllib.loads(path.read_text())
        if doc.get("version") != 2 or "radius" in doc.get("theme", {}):
            raise SystemExit(f"{path} must use version 2 without the obsolete radius field")
        subprocess.run([options.binary, "check-config", "--schema-only", "--config", path], check=True)


def check_defaults(folder):
    before = tomllib.loads(config("show"))
    config("init")
    created = folder / "ses/config.toml"
    if created.read_text() != config("defaults") or tomllib.loads(config("show")) != before:
        raise SystemExit("No file, config defaults and config init must agree")
    created.write_text("")
    empty = tomllib.loads(config("show"))
    if empty["layout"]["enable"] or any(m["enable"] for m in empty["modules"].values()):
        raise SystemExit("An explicit empty file must not inherit desktop modules")


def check_migration(folder):
    # v0.1.0 standalone.toml, plus a user who opted in to private, paused history.
    standalone = "[bar]\nenable = false\n[modules]\nnotifications = false\nlauncher = false\n"
    paused = standalone + "clipboard = true\n[clipboard]\nprivacy = true\nhistoryLimit = 17\n"
    fixtures = [ROOT / "tests/fixtures/defaults-v1.toml", *sorted((ROOT / "fixtures/legacy").glob("*.toml"))]
    for source in [standalone, paused, *(path.read_text() for path in fixtures)]:
        legacy = tomllib.loads(source)
        old, new = folder / "old.toml", folder / "new.toml"
        old.write_text(source)
        migrated = config("migrate", "--config", old)
        if old.read_text() != source:
            raise SystemExit("Migration changed the original file")
        old.write_text("version = 1\n" + source)
        if tomllib.loads(migrated) != tomllib.loads(config("migrate", "--config", old)):
            raise SystemExit("Auto-detected and explicit version 1 migrations differ")
        new.write_text(migrated)
        before, after = [tomllib.loads(config("show", "--config", path)) for path in (old, new)]
        if tomllib.loads(migrated).get("version") != 2 or config("migrate", "--config", new) != migrated:
            raise SystemExit("Migration must produce stable version 2 output")
        if after["layout"]["enable"] != before["layout"]["enable"]:
            raise SystemExit("Migration changed bar visibility")
        for name in ("launcher", "clipboard", "notifications", "tray", "network", "bluetooth"):
            if before["modules"][name] != after["modules"][name]:
                raise SystemExit(f"Migration changed modules.{name}")
        modules = after["modules"]
        for name in ("tray", "notifications", "clipboard"):
            if modules[name]["enable"] != legacy.get("modules", {}).get(name, False):
                raise SystemExit(f"Migration changed {name} ownership or collection")
        clipboard = modules["clipboard"]
        if source == paused and (not clipboard["privacy"] or clipboard["historyLimit"] != 17):
            raise SystemExit("Migration changed clipboard privacy or capacity")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="target/debug/ses")
    parser.add_argument("--write", action="store_true")
    options = parser.parse_args()
    options.binary = shutil.which(options.binary) or options.binary
    with tempfile.TemporaryDirectory() as directory:
        # No Nix executable, compositor, daemon or personal settings during CLI export.
        folder = Path(directory).resolve()
        offline = {"HOME": folder, "XDG_CONFIG_HOME": folder, "XDG_CONFIG_DIRS": folder / "etc",
                   "PATH": folder / "empty"}
        check_presets()
        check_examples()
        check_defaults(folder)
        check_migration(folder)
