"""Check the advertised globals of the two private compositors, without
connecting to any text-input service or registering any D-Bus ownership.
"""
import argparse
import json
import re
from headless import Session


def protocols(s):
    listing = s.run("wayland-info")
    globals_ = dict(re.findall(r"interface: '([^']+)',\s+version:\s*(\d+)", listing))
    names = [
        "wl_compositor", "wl_output", "wl_shm", "wl_seat", "zwlr_layer_shell_v1",
        "wp_viewporter", "wp_fractional_scale_manager_v1", "zwp_text_input_manager_v3",
        "zwp_input_method_manager_v2", "wp_cursor_shape_manager_v1",
        "ext_workspace_manager_v1", "zwlr_foreign_toplevel_manager_v1",
        "ext_foreign_toplevel_list_v1", "ext_data_control_manager_v1", "zwlr_data_control_manager_v1",
    ]
    if "wl_compositor" not in globals_:
        raise RuntimeError("unexpected wayland-info format")
    return {key: int(globals_.get(key, 0)) for key in names}


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", default="target/release/ses")
    args = parser.parse_args()
    with Session(args.binary) as s:
        s.seat()
        results = {"sway": protocols(s)}
        s.nest_niri()
        results["niri"] = protocols(s)
        print(json.dumps(results, indent=2))
