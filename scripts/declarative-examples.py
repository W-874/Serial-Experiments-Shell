"""Keep the native Nix examples and the shipped standard settings reproducible."""
import argparse
import json
from pathlib import Path
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1] / "examples/declarative"


def nix(value, indent=""):
    if isinstance(value, list):
        return "[ " + " ".join(map(nix, value)) + " ]"
    if isinstance(value, dict):
        child = indent + "  "
        return "{\n" + "".join(
            f"{child}{key} = {nix(v, child)};\n" for key, v in value.items()
        ) + indent + "}"
    return json.dumps(value, ensure_ascii=False).replace("$" + "{", "\\$" + "{")


def expect(path, content):
    if args.write:
        path.write_text(content)
    elif path.read_text() != content:
        raise SystemExit(f"{path} differs. Regenerate with --write.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", default="target/debug/ses")
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    expect(ROOT / "default.toml", subprocess.check_output([args.binary, "config", "defaults"], text=True))
    for example in sorted(ROOT.glob("*.toml")):
        subprocess.run([args.binary, "check-config", "--schema-only", "--config", example], check=True)
        settings = tomllib.loads(example.read_text())
        module = {"programs.ses": {"enable": True, "settings": settings}}
        expect(example.with_suffix(".nix"), nix(module) + "\n")
