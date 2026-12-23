"""Evaluate the published consumer examples without building or activating them."""
import argparse
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import tomllib


ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = ROOT / "examples/nix"
FLAKES = {"minimal-flake", "install-only", "home-bar", "daily-shell", "multi-host", "switch-shell"}

# Force the actual generation, not just lazy module option names. Use this for
# both standalone Home Manager and home-manager.users.demo inside NixOS.
HOME = """
h: {
  drv = h.home.activationPackage.drvPath;
  inherit (h.programs.ses) enable settings;
  imported = h.programs.ses.configFile != null;
  installed = builtins.elem h.programs.ses.package h.home.packages;
  files = builtins.attrNames h.xdg.configFile;
}
"""


def check(condition, message):
    if not condition:
        raise SystemExit(message)


def snippets():
    """Exercise identical translated examples once, including other chapters."""
    blocks = {}
    for path in sorted([*ROOT.glob("*.md"), *(ROOT / "manual").rglob("*.md")]):
        page = path.read_text()
        for match in re.finditer(r"^```nix[ \t]*\n(.*?)^```[ \t]*$", page, re.M | re.S):
            line = page.count("\n", 0, match.start()) + 1
            loc = f"{path.relative_to(ROOT)}:{line}"
            blocks.setdefault(match[1].strip(), loc)
    return blocks


def check_mappings(evaluated):
    # These chapters show the same settings twice. Compare their first TOML
    # and first Nix blocks after evaluating the real module.
    for chapter in ("configuration/README.md", "configuration/fields.md", "integration/nix.md"):
        page = (ROOT / "manual" / chapter).read_text()
        pair = [re.search(rf"^```{lang}\n(.*?)^```", page, re.M | re.S) for lang in ("toml", "nix")]
        check(all(pair), f"{chapter} needs a matching TOML and Nix example")
        source, module = pair
        check(tomllib.loads(source[1]) == evaluated[module[1].strip()],
              f"{chapter} Nix settings differ from the TOML example")


def toml(settings, prefix=""):
    # SES examples use tables, scalars and flat lists. Quote each dotted key
    # independently so an output name containing punctuation survives.
    for key, value in settings.items():
        path = prefix + json.dumps(key, ensure_ascii=False)
        if isinstance(value, dict) and value:
            yield from toml(value, path + ".")
        else:
            yield f"{path} = {json.dumps(value, ensure_ascii=False)}\n"


def run(work, args):
    version = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    expected = f"github:W-874/Serial-Experiments-Shell/v{version}"
    nix = ["nix", "eval", "--option", "allow-import-from-derivation", "false", "--json"]
    if args.offline:
        nix.append("--offline")
    flags = ["--no-write-lock-file"]
    if not args.published:
        flags.extend(["--override-input", "ses", "git+" + ROOT.as_uri()])

    def evaluate(name, attr, expression):
        print(f"Evaluating {name}#{attr}", flush=True)
        result = subprocess.run(
            [*nix, *flags, f"path:{work / name}#{attr}", "--apply", expression],
            cwd=work, capture_output=True, text=True,
        )
        check(result.returncode == 0, result.stderr)
        # --no-write-lock-file lists each unlocked dependency on every call.
        for line in result.stderr.splitlines():
            if "warning:" in line and "not writing modified lock" not in line and "Git tree" not in line:
                print(line)
        return json.loads(result.stdout)

    def user(home, service=None):
        files = set(home["files"])
        enabled = service != "dms"
        check(home["enable"] == home["installed"] == enabled and
              ("ses/config.toml" in files) == (enabled and (home["settings"] is not None or home["imported"])),
              "Unexpected package or Home Manager configuration")
        for app in ("ses", "dms"):
            for subdir in ("", "graphical-session.target.wants/"):
                unit = f"systemd/user/{subdir}{app}.service"
                check((unit in files) == (app == service), f"Unexpected unit selection for {unit}")
        settings = home["settings"]
        if enabled and settings is not None:
            text = "".join(toml(settings))
            check(tomllib.loads(text) == settings, "Lossy TOML conversion")
            if args.binary:
                config = work / "evaluated.toml"
                config.write_text(text)
                subprocess.run([args.binary, "check-config", "--schema-only", "--config", config], cwd=work, check=True)
        return settings

    def homes(name):
        return evaluate(name, "homeConfigurations",
                        "builtins.mapAttrs (_: hm: (" + HOME + ") hm.config)")

    check({p.parent.name for p in EXAMPLES.glob("*/flake.nix")} == FLAKES,
          "Update coverage for the Nix consumer flakes")
    for name in sorted(FLAKES):
        target = work / name
        target.mkdir()
        for path in (EXAMPLES / name).glob("*.nix"):
            shutil.copyfile(path, target / path.name)
        # A local override would otherwise hide a typo or an obsolete tag.
        url = subprocess.check_output([*nix, "--file", target / "flake.nix", "inputs.ses.url"])
        check(json.loads(url) == expected, f"{name} must use {expected}")

    packages = evaluate("minimal-flake", "packages", "builtins.mapAttrs (_: p: p.default.drvPath)")
    check(set(packages) == {"x86_64-linux", "aarch64-linux"}, "Unexpected package platforms")

    machine = "nixosConfigurations.demo.config"
    evaluate("install-only", machine, """
        c:
        assert c.programs.ses.enable;
        assert builtins.elem c.programs.ses.package c.environment.systemPackages;
        assert !(c.environment.etc ? "xdg/ses/config.toml");
        assert !(c.systemd.user.services ? ses);
        c.system.build.toplevel.drvPath
    """)
    evaluate("home-bar", "packages.x86_64-linux.home-manager.drvPath", "p: p")
    bar = user(homes("home-bar")["demo"])
    check(bar["services"]["readOnly"], "The bar should start read-only")
    daily = evaluate("daily-shell", machine, """
        c: {
          drv = c.system.build.toplevel.drvPath;
          user = (""" + HOME + """) c.home-manager.users.demo;
        }
    """)
    settings = user(daily["user"], "ses")
    check(settings["modules"]["clipboard"] and settings["modules"]["notifications"],
          "The daily shell should manage clipboard and notifications")
    hosts = homes("multi-host")
    laptop, desktop = user(hosts["laptop"]), user(hosts["workstation"])
    check(laptop["bar"]["center"] == desktop["bar"]["center"] == ["clock"]
          and laptop["bar"]["right"] == ["audio", "battery"] and desktop["bar"]["right"] == ["audio"],
          "Unexpected host overrides")
    alternatives = homes("switch-shell")
    check(user(alternatives["ses"], "ses") == settings, "The selected SES profile differs")
    user(alternatives["dms"], "dms")

    # Substitute one documented module at a time in a disposable consumer.
    # A bare settings assignment expects the surrounding module to enable SES.
    # Provide the local picture used by the Home Manager wallpaper example.
    shutil.copyfile(ROOT / "assets/screenshots/clock.png", work / "home-bar/wallpaper.png")
    evaluated = {}
    for block, loc in snippets().items():
        print(loc, flush=True)
        module = block
        if block.startswith("programs.ses.settings"):
            module = "{ programs.ses.enable = true;\n" + block + "\n}"
        (work / "home-bar/home.nix").write_text(module + "\n")
        evaluated[block] = user(homes("home-bar")["demo"])
    check_mappings(evaluated)
    for example in sorted((ROOT / "examples/declarative").glob("*.nix")):
        shutil.copyfile(example, work / "home-bar/home.nix")
        check(user(homes("home-bar")["demo"]) == tomllib.loads(example.with_suffix(".toml").read_text()),
              f"{example.name} and TOML differ")
    for option in ("", "settings = {};", "configFile = ./config.toml;"):
        (work / "home-bar/config.toml").write_text('layout.center=["clock"]')
        (work / "home-bar/home.nix").write_text("{ programs.ses = { enable = true; " + option + " }; }")
        user(homes("home-bar")["demo"])
    print(f"Passed {len(FLAKES)} consumer flakes and {len(evaluated)} distinct Nix snippets.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--offline", action="store_true", help="use cached Nix inputs")
    parser.add_argument("--published", action="store_true", help="use the release tag instead of local Git")
    parser.add_argument("--binary", type=Path, help="also check evaluated settings with this SES executable")
    options = parser.parse_args()
    if options.binary:
        options.binary = options.binary.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="ses-nix-") as folder:
        run(Path(folder), options)
