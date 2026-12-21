"""Generate the Cargo dependency inventory without contacting the registry."""
import json
import subprocess

metadata = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--format-version", "1", "--locked", "--offline"],
))
print("""# Cargo 依赖清单

由 `python3 scripts/dependencies.py` 从 Cargo.lock 及本地 crate 元数据生成。覆盖锁文件中的第三方包，包括构建、测试和其他平台的条件依赖。下表按上游原样记录许可证表达式，不能代替发布审查。各版本链接指向对应的 crate 归档页。

| crate | 版本 | 上游声明 | 项目 |
|---|---|---|---|""")
for p in sorted(metadata["packages"], key=lambda p: (p["name"], p["version"])):
    if p["id"] in metadata["workspace_members"]:
        continue
    name, ver = p["name"], p["version"]
    url = f"https://crates.io/crates/{name}/{ver}"
    source = p.get("repository") or p.get("homepage") or url
    license_id = p["license"] or p["license_file"]
    print(f"| [{name}]({url}) | {ver} | {license_id} | [源码]({source}) |")
