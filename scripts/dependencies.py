"""Write a Markdown inventory of the locked registry packages to stdout."""
import json
import subprocess
import tomllib
from pathlib import Path

metadata = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--format-version", "1", "--locked", "--offline"],
))
workspace = Path(metadata["workspace_root"])
with (workspace / "Cargo.lock").open("rb") as source:
    packages = tomllib.load(source)["package"]
locked = {(p["name"], p["version"], p["source"]) for p in packages if "source" in p}
external = [p for p in metadata["packages"] if p["id"] not in metadata["workspace_members"]]
if {(p["name"], p["version"], p["source"]) for p in external} != locked:
    raise SystemExit("Cargo metadata differs from Cargo.lock. Review dependencies before updating.")

print("""# Cargo dependencies · Cargo 依赖清单

Generated with `python3 scripts/dependencies.py`. Covers build, test and target-specific
packages across platforms. See [provenance](provenance.md) for native libraries and packaging checks.

本表按上游声明列出锁定的第三方包，包括构建、测试和其他平台的条件依赖。另见[系统库和分发检查](provenance.zh-CN.md)。

| Crate | Version | Declared license | Upstream |
|---|---|---|---|""")
for p in sorted(external, key=lambda p: (p["name"], p["version"])):
    name, ver = p["name"], p["version"]
    if p["source"] != "registry+https://github.com/rust-lang/crates.io-index":
        raise SystemExit(f"Review new source for {name} before linking it")
    url = f"https://crates.io/crates/{name}/{ver}"
    source = p.get("repository") or p.get("homepage") or url
    license_id = p["license"] or p["license_file"]
    if not license_id or Path(license_id).is_absolute():
        raise SystemExit(f"Check license for {name} {ver}")
    print(f"| [{name}]({url}) | {ver} | {license_id} | [Source]({source}) |")
