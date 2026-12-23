#!/usr/bin/env python3
"""Generate and verify the bilingual SES field reference (Python 3.11+).

The Rust integration test checks the completed tables against Serde's compiled
field lists, the module registry and the parser's defaults. With --binary the
published examples and limits also go through the real SES CLI.
"""
import argparse
import json
import re
import subprocess
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / "manual/configuration"
EXAMPLES = ROOT / "examples/configs"
CONFIG = (ROOT / "src/config.rs").read_text()
DISPLAY = (ROOT / "src/config/display.rs").read_text()
THEME = (ROOT / "src/config/theme.rs").read_text()
DEFAULTS = tomllib.loads((EXAMPLES / "defaults.toml").read_text())


def macro_entries(source, name, pattern):
    body = re.search(rf"^{name}! \{{(.*?)^\}}", source, re.M | re.S)
    if not body or re.sub(pattern, "", body[1]).strip():
        raise ValueError(f"unrecognized {name}! declaration")
    return re.findall(pattern, body[1])


# Resolve public IDs rather than relying on Rust identifiers (Mic, Title, ...).
MODULES = macro_entries(CONFIG, "modules", r'(\w+) => "([\w-]+)", "[^"]+"([^;]*);')
MODULE_IDS = {name: key for name, key, flags in MODULES}
FLAGS = {key: "opt_in" not in flags for name, key, flags in MODULES}
ROLES = macro_entries(THEME, "roles", r'\w+ => "(\w+)",?')
PRESETS = re.findall(r'"([\w-]+)",\s+Palette \{', (ROOT / "src/config/theme/presets.rs").read_text())


def module_list(name):
    match = re.search(rf"const {name}: [^=]+=\s*&?\[(.*?)\];", CONFIG, re.S)
    return [MODULE_IDS[key] for key in re.findall(r"\w+", match[1])]


def enum_values(source, name):
    match = re.search(
        rf'#\[serde\(rename_all = "(kebab-case|lowercase)"\)\]\npub enum {name} \{{(.*?)^\}}',
        source, re.M | re.S,
    )
    if not match:
        raise ValueError(f"cannot find enum {name}")
    variants = [s.strip() for s in match[2].replace("#[default]", "").split(",") if s.strip()]
    if not variants or not all(s.isidentifier() for s in variants):
        raise ValueError(f"unrecognized variant in {name}")
    if match[1] == "kebab-case":
        variants = [re.sub(r"(?<!^)([A-Z])", r"-\1", s) for s in variants]
    return [s.lower() for s in variants]


ENUMS = {
    "Adapter": enum_values(CONFIG, "Adapter"),
    "ShortNumberFilter": enum_values((ROOT / "src/clipboard.rs").read_text(), "ShortNumberFilter"),
    "Position": enum_values(DISPLAY, "Position"),
    "WallpaperMode": enum_values(DISPLAY, "WallpaperMode"),
}
TYPES = {
    "bool": "bool", "usize": "int", "u8": "int", "u16": "int", "u32": "int",
    "String": "string", "PathBuf": "path", "Color": "#RRGGBB",
    "Vec<String>": "string[]", "Vec<Module>": "module[]",
    **dict.fromkeys(ENUMS, "enum"),
}


def declaration(source, name):
    match = re.search(rf"^( *)(?:pub )?struct {name} \{{\n(.*?)^\1\}}", source, re.M | re.S)
    if not match:
        raise ValueError(f"missing declaration for {name}")
    attribute = source[:match.start()].rstrip().splitlines()[-1]
    if "rename_all" in attribute and 'rename_all = "camelCase"' not in attribute:
        raise ValueError(f"unsupported rename rule for {name}")
    return match.group(2).splitlines(), "rename_all" in attribute


def fields(name, prefix=""):
    # Limited to SES's simple serde records. Reject unfamiliar syntax rather
    # than silently dropping a new field. Resolve the two Settings separately.
    if name.startswith("crate::"):
        _, module, name = name.split("::")
        source = (ROOT / f"src/{module}.rs").read_text()
    elif name == "Theme":
        source, name = THEME, "RawTheme"
    elif name == "Patch":
        source = THEME
    elif name in ("OsdConfig", "WallpaperConfig", "OsdOverride", "WallpaperOverride"):
        source = DISPLAY
    else:
        source = CONFIG
    rename = None
    rows, camel_case = declaration(source, name)
    for raw in rows:
        line = raw.strip()
        if not line or line.startswith("///"):
            continue
        if line == "#[serde(skip)]":
            rename = "skip"
            continue
        if m := re.fullmatch(r'#\[serde\(rename = "([\w-]+)"\)\]', line):
            rename = m[1]
            continue
        if name in ("RawTheme", "Patch") and line == "$(#[serde(rename = $key)] $field: Option<Color>),+":
            for role in ROLES:
                yield prefix + role, "Color"
            continue
        m = re.fullmatch(r"(?:pub(?:\(crate\))? )?(\w+): (.+),", line)
        if not m:
            raise ValueError(f"unhandled {name} field declaration: {line}")
        key, kind = m.groups()
        if camel_case:
            key = re.sub(r"_(\w)", lambda m: m[1].upper(), key)
        key = rename or key
        rename = None
        if key == "skip":
            continue
        path = prefix + key
        if kind.startswith("Option<"):
            kind = kind[7:-1]
        if kind == "BTreeMap<Module, bool>":
            for ident in FLAGS:
                yield f"{path}.{ident}", "bool"
        elif kind == "BTreeMap<String, Output>":
            yield from fields("Output", f"{path}.<name>.")
        elif kind in TYPES:
            yield path, kind
        else:
            yield from fields(kind, path + ".")


# Canonical behavior only. Output overrides and legacy color names reuse the
# same examples and constraints. Each numeric limit drives CLI checks too.
LIMITS = {
    "bar.height": (20, 64, "logical pixels", "个逻辑像素"),
    "services.volumeLimit": (1, 100, "%", "%"),
    "notifications.historyLimit": (1, 200, "entries", "条"),
    "notifications.maxVisible": (1, 6, "cards", "条"),
    "notifications.timeoutMs": (500, 60000, "ms", "毫秒"),
    "tray.maxItems": (1, 64, "icons", "个图标"),
    "clipboard.historyLimit": (1, 200, "entries", "条"),
    "clipboard.maxBytes": (65536, 67108864, "bytes", "字节"),
    "osd.margin": (0, 4096, "logical pixels", "个逻辑像素"),
    "osd.timeoutMs": (100, 10000, "ms", "毫秒"),
    "theme.radius": (0, 0, "logical pixels", "个逻辑像素"),
}
# Sample TOML value, then usage notes in English and Simplified Chinese.
NOTES = {
    "bar.enable": (False,
        "Show the top bar. Panels, wallpaper and on-screen indicators work without it.",
        "显示顶栏。隐藏后仍可使用独立面板、壁纸和屏幕提示。"),
    "bar.height": (30,
        "Set the height and reserved top space on an enabled bar. Text size stays fixed.",
        "设置顶栏高度和顶部预留空间。字号保持不变。"),
    "bar.left": (["workspaces", "window-title"],
        "Order `launcher`, `workspaces` and `window-title` on the left. The title takes the remaining width.",
        "排列左侧的 `launcher`、`workspaces` 和 `window-title`。标题占用剩余宽度。"),
    "bar.center": ([],
        "Use `[\"clock\"]` for local time or `[]` to leave the center empty.",
        "用 `[\"clock\"]` 显示本地时间，或用 `[]` 留空。"),
    "bar.right": (["audio", "control-center"],
        "Order `control-center` and any IDs listed under [controlCenter](#controlcenter). Items may fold into the panel on a narrow bar.",
        "排列 `control-center` 和 [controlCenter](#controlcenter) 下列出的可收纳项。空间不足时，部分项目可移入面板。"),
    "bar.iconOnly": (["audio", "network"],
        "Hide percentage labels for the selected indicators. Keep their icons, tooltips and actions.",
        "隐藏指定状态项的百分比，保留图标、提示与操作。"),
    "controlCenter.autoCollect": (False,
        "Collect eligible entries absent from the visible bar on each output. Disable for pinned entries only.",
        "自动收纳各屏顶栏上看不到的可用项。关闭后只保留固定项。"),
    "controlCenter.pinned": (["microphone", "lock"],
        "Keep available entries in this order even with automatic collection off. A visible tray stays on the bar.",
        "按此顺序固定可用项，关闭自动收纳后仍保留。已显示的托盘留在顶栏上。"),
    "controlCenter.exclude": (["network"],
        "Omit these IDs from collection. Overlap with `pinned` rejects the file. Bar placement is independent.",
        "从控制中心隐藏这些项目，顶栏不受影响。同一项不能再写进 `pinned`。"),
    "controlCenter.order": (["network", "audio"],
        "Prioritize these IDs during automatic collection. Unlisted IDs follow in the order above.",
        "自动收纳时优先按此顺序排列。其余项目按上方顺序追加。"),
    "compositor.adapter": ("wayland",
        "Choose where SES reads workspaces, titles and focus. `auto` tries an existing absolute `NIRI_SOCKET`, then generic Wayland. Explicit `niri` retries an absolute path. Without one it uses Wayland.",
        "选择从哪里读取工作区、标题和焦点。`auto` 先尝试已存在的绝对路径 `NIRI_SOCKET`，失败后用通用 Wayland。`niri` 会重试绝对路径，没有绝对路径时使用 Wayland。"),
    "services.readOnly": (True,
        "Block device and session actions, workspace changes, app launches, agents, notifications, tray hosting and clipboard capture. `--read-only` takes precedence across reloads.",
        "禁止调节设备、执行会话操作、切换工作区和启动应用。代理、通知、托盘和剪贴板记录也会关闭。热重载后 `--read-only` 仍然优先。"),
    "services.volumeLimit": (85,
        "Cap volume requests from SES, including application streams. Other clients can still change the level.",
        "限制 SES 发出的音量请求，包括应用音频流。其他客户端仍可调整音量。"),
    "services.externalAgents": (True,
        "Allow Wi-Fi and Bluetooth operations that rely on an existing authentication agent. SES does not start one for you.",
        "允许依赖外部认证代理的 Wi-Fi 和蓝牙操作。需自行运行相应代理。"),
    "services.networkAgent": (True,
        "Allow a temporary NetworkManager credentials prompt for the selected network while its panel is open.",
        "网络面板打开时，允许 SES 临时为选定网络处理 NetworkManager 凭据提示。"),
    "services.bluetoothAgent": (True,
        "Allow temporary BlueZ prompts during pairing and service approval. SES does not request the default agent role.",
        "配对和批准服务时允许 SES 临时处理 BlueZ 提示。SES 不请求成为默认代理。"),
    "launcher.terminal": (["foot", "--"],
        "Prefix for `Terminal=true` entries. `[]` probes installed terminals. Supply up to 32 arguments of at most 4096 bytes each, without control characters. Start with a program name or absolute executable path without `=`.",
        "为 `Terminal=true` 的条目添加参数前缀。`[]` 自动查找终端。最多 32 项，每项不超过 4096 字节，不含控制字符。首项为程序名或绝对路径，不得含 `=`。"),
    "launcher.history": (False,
        "Rank launches using up to 512 desktop IDs, counts and relative order in `$XDG_STATE_HOME/ses/launcher.json`. Disabling leaves the old file intact.",
        "在 `$XDG_STATE_HOME/ses/launcher.json` 保存最多 512 个桌面 ID、次数和相对顺序，用于启动排序。关闭后保留旧文件。"),
    "notifications.historyLimit": (30,
        "Limit active and retained expired notices in memory. The oldest expired entries go first, then the oldest active ones.",
        "限制内存里的通知总数。先删最旧的过期通知，再删最旧的有效通知。"),
    "notifications.maxVisible": (2,"Maximum simultaneous popups. Further messages wait in order.","同时弹出的通知上限，其余通知依次排队。"),
    "notifications.timeoutMs": (3500,
        "Default expiry and maximum popup duration. Client expiry wins. Critical and resident notices have no default expiry.",
        "默认过期时间及弹窗时长上限。客户端指定的过期时间优先。紧急和常驻通知无默认过期时间。"),
    "notifications.quiet": (True,
        "Start in do-not-disturb mode. Changing this value on reload resets the temporary choice. History still works.",
        "启动时进入勿扰模式。重载时改动此值会重设临时选择，仍保留历史。"),
    "notifications.popups": (False,
        "Allow overlays outside quiet mode. Disable to keep history without popups even after leaving quiet mode.",
        "允许在非勿扰状态下弹窗。关闭后即使退出勿扰模式，也只保留历史。"),
    "tray.maxItems": (6,
        "Cap visible application icons before overflow. Available space may reduce the number further.",
        "设置折叠前可见的应用图标数上限。空间不足时可能进一步减少。"),
    "clipboard.privacy": (True,
        "Start paused. F2 in the clipboard panel toggles capture and hides history when pausing. A manual pause survives reloads while enabled.",
        "启动时暂停记录。在剪贴板面板按 F2 切换，暂停时隐藏历史。保持启用时，手动暂停状态跨重载保留。"),
    "clipboard.historyLimit": (20,
        "Keep at most this many entries in memory. `maxBytes` can evict older items sooner.",
        "限制内存中的条目数。若先达到 `maxBytes`，会先删除较旧的记录。"),
    "clipboard.maxBytes": (4194304,
        "Budget for stored items and previews. Individual limits are 1 MiB for UTF-8 text and 8 MiB for PNG or JPEG.",
        "限制保存内容和预览的总大小。单条 UTF-8 文本最多 1 MiB，单张 PNG 或 JPEG 最多 8 MiB。"),
    "clipboard.filterSensitive": (True,
        "Filter likely credentials and numbers in text. Sensitive MIME markers always block capture. Pause before copying secrets.",
        "过滤文本中疑似凭据和敏感数字的内容。敏感 MIME 标记始终阻止采集。复制敏感信息前可以按 F2 暂停。"),
    "clipboard.shortNumberFilter": ("otp",
        "With `filterSensitive` on, reject standalone numbers of 4–8 digits (`strict`) or 6 or 8 digits (`otp`). `off` disables only this rule. Valid `YYYY-MM-DD` dates are exempt.",
        "开启 `filterSensitive` 时，`strict` 拒收单独复制的 4–8 位数字，`otp` 拒收 6 位或 8 位。`off` 仅关闭这条规则。有效的 `YYYY-MM-DD` 日期豁免。"),
    "osd.output": ("all",
        "Choose `active`, `all` or an exact output name. It cannot be blank or contain control characters. Per-output settings can narrow this selection.",
        "选 `active`、`all` 或显示器的完整名称。不能留空或含控制字符。还可以单独排除某些屏幕。"),
    "osd.position": ("top-right",
        "Anchor the indicator within the output. The top bar stays clear.",
        "提示在屏幕上的位置，会避开顶栏。"),
    "osd.margin": (24,
        "Inset from the selected edges, clamped to available space. `center` ignores it.",
        "指定距所选边缘的距离，受可用空间限制。`center` 忽略此项。"),
    "osd.timeoutMs": (1200,
        "Hide the overlay after this interval. A new level or mute change restarts the timer.",
        "经过指定时间后隐藏提示。音量、静音或亮度再次改变时重新计时。"),
    "outputs.<name>.osd.enable": (False,
        "Exclude this output with `false`. Even `true` requires `modules.osd` and a match with `osd.output`.",
        "设为 `false` 时，这块屏幕不显示提示。设为 `true` 时仍需开启 `modules.osd` 并匹配 `osd.output`。"),
    "wallpaper.enable": (False,
        "Defaults to on. Setting this to `false` excludes screens without an explicit per-monitor override.",
        "默认已开启。设为 `false` 会关闭所有未单独指定此项的屏幕上的壁纸。"),
    "wallpaper.color": ("#172033",
        "Fill the background and any space around the image. Use six hex digits without alpha.",
        "填充背景以及图片周围的空白。使用六位十六进制颜色，不含透明度。"),
    "wallpaper.mode": ("fit",
        "Use color alone (`solid`), crop to cover (`fill`), show the whole image (`fit`), center original pixels (`center`) or repeat from the top left (`tile`). Non-solid modes require `image` when shown.",
        "`solid` 只用底色，`fill` 裁切铺满，`fit` 显示整张图，`center` 按原始像素居中，`tile` 从左上角平铺。启用非纯色背景时必须提供 `image`。"),
    "wallpaper.image": ("desktop.png",
        "Local PNG or JPEG, 1 byte to 32 MiB. At most 8192 pixels per side and 33,554,432 total pixels. Ignored in `solid` mode.",
        "本地 PNG 或 JPEG，1 字节至 32 MiB。每边最多 8192 像素，总像素数不超过 33,554,432。`solid` 模式忽略此项。"),
    "extensions.nearby.enable": (True,
        "Load the local list for `modules.nearby`. Requires `snapshot`.",
        "载入 `modules.nearby` 的本地列表，需指定 `snapshot`。"),
    "extensions.nearby.snapshot": ("nearby.json",
        "Read a local JSON snapshot up to 16 KiB, relative to the configuration directory or by absolute path.",
        "本地 JSON 文件，最大 16 KiB。路径相对于配置目录，也可以用绝对路径。"),
    "theme.preset": ("tokyo-night",
        "Choose the base colors before applying `theme.palette` and legacy overrides.",
        "选择基础配色，然后应用 `theme.palette` 和旧版颜色覆盖。"),
    "theme.font": ("monospace",
        "Choose the primary text face. Fontconfig may substitute another family. A usable text face is required. `SES_FONT` can supply the default font file.",
        "选择正文字体。Fontconfig 可替换为其他字体族。至少需要一种可用的正文字体。默认字体可用 `SES_FONT` 指定文件。"),
    "theme.cjkFont": ("Source Han Sans SC",
        "Supply a CJK fallback. If a family cannot be matched, SES tries Source Han Sans SC. `SES_CJK_FONT` can supply the default font file.",
        "指定中日韩文字的备用字体。字体族无法匹配时尝试 Source Han Sans SC。默认字体可用 `SES_CJK_FONT` 指定文件。"),
    "theme.iconFont": ("Symbols Nerd Font",
        "Select a font for symbols. Missing glyphs use short labels. `SES_ICON_FONT` can supply the default font file.",
        "选择图标字体。缺字时显示短标签。默认字体可用 `SES_ICON_FONT` 指定文件。"),
    "theme.mediaCover": ("cover.png",
        "Use a local PNG as fallback artwork with `modules.media` enabled. Up to 4 MiB and 2048 × 2048 pixels.",
        "开启 `modules.media` 时，将本地 PNG 用作备用封面。上限为 4 MiB、2048 × 2048 像素。"),
    "theme.radius": (0,
        "Keep square corners. SES rejects any other value.",
        "保持直角。其他数值会被拒绝。"),
}

MODULE_NOTES = {
    "launcher": ("Search XDG applications and desktop actions. See `launcher.terminal` and `launcher.history`.",
                 "搜索 XDG 应用和桌面操作。参见 `launcher.terminal` 与 `launcher.history`。"),
    "workspaces": ("Show workspace indicators on the left. Switching requires compositor support and write access.",
                   "在左侧显示工作区。切换需要合成器支持并允许写操作。"),
    "window-title": ("Show the focused title in the space left on each bar when the adapter supplies it.",
                     "在顶栏左侧的剩余空间显示当前窗口的标题。没有标题或应用 ID 时留空。"),
    "clock": ("Show local `HH:MM` in `bar.center`. The hub opens if calendar, media or notifications are available.",
              "在 `bar.center` 显示本地时间 `HH:MM`。日历、媒体或通知可用时可打开信息中心。"),
    "bluetooth": ("Show BlueZ radios and devices. New pairing may need `services.bluetoothAgent` or an external agent.",
                  "通过 BlueZ 查看蓝牙适配器和设备。新配对可能需要 `services.bluetoothAgent` 或外部代理。"),
    "network": ("Show NetworkManager Wi-Fi status and networks. See `services.networkAgent` for authentication.",
                "通过 NetworkManager 显示 Wi-Fi 状态和网络。认证设置见 `services.networkAgent`。"),
    "audio": ("Show PulseAudio-compatible outputs and application streams. `services.volumeLimit` caps requests.",
              "显示 PulseAudio 兼容服务提供的输出设备和应用音频流。`services.volumeLimit` 限制音量请求。"),
    "brightness": ("Read the system backlight and adjust it through logind. The icon dims without a device. Minimum write is 5%.",
                   "读取系统背光并通过 logind 调节。没有设备时图标变暗。最低可调至 5%。"),
    "battery": ("Show UPower charge and warnings on supported hardware. Enable `modules.power-profiles` for profile choices.",
                "在受支持的硬件上通过 UPower 显示电量和警告。启用 `modules.power-profiles` 可选择电源模式。"),
    "control-center": ("Collect available actions using `controlCenter`. An empty collection hides the bar button.",
                       "按 `controlCenter` 设置收纳可用操作。没有内容时隐藏顶栏按钮。"),
    "power": ("Open the session menu. Actions need logind, authorization and confirmation.",
              "打开会话菜单。执行操作需要 logind 支持、相应权限和用户确认。"),
    "microphone": ("Show the input mute control on a PulseAudio-compatible server. Read-only mode prevents toggles.",
                   "使用 PulseAudio 兼容服务控制输入静音。只读模式禁止切换。"),
    "night-light": ("Available only with development data. Has no effect on the display.",
                    "只在开发环境中显示，不会调节屏幕色温。"),
    "display": ("Show guidance for display settings. Configure the outputs in your compositor.",
                "提示到合成器中调整显示器设置。"),
    "keyboard": ("Show guidance for keyboard settings. Configure layouts and bindings in your compositor.",
                 "提示到合成器中调整键盘布局和快捷键。"),
    "lock": ("Request a confirmed session lock through logind. A trusted locker must handle the signal.",
             "确认后通过 logind 请求锁定会话。需要可信锁屏器处理信号。"),
    "nearby": ("Allow the local list if `extensions.nearby.enable` is also true. No device discovery or transfers.",
               "允许显示本地列表。还要打开 `extensions.nearby.enable` 才会显示。没有设备发现或文件传输功能。"),
    "calendar": ("Show the calendar in the hub and allow `ses open calendar` independently of bar placement.",
                 "在信息中心显示日历。无论顶栏布局如何，都可用 `ses open calendar` 单独打开。"),
    "media": ("Show MPRIS tracks in the hub or media panel. Player capabilities determine available controls.",
              "在信息中心或媒体面板显示 MPRIS 曲目。可用操作取决于播放器能力。"),
    "notifications": ("Host desktop notifications on the session bus when the name is free. This role can take over after another server exits.",
                      "会话总线名称空闲时托管桌面通知。其他通知服务退出后可能接管。"),
    "clipboard": ("Keep an in-memory history on a named Wayland display with data control. See `clipboard.privacy` before enabling.",
                  "在内存里保留复制记录。需要有名称的 Wayland 连接和数据控制协议。暂停记录见 `clipboard.privacy`。"),
    "tray": ("Host StatusNotifier items. Place `tray` in `bar.right` or collect it in the control center.",
             "托管 StatusNotifier 项。可将 `tray` 放入 `bar.right`，或收纳到控制中心。"),
    "osd": ("Show overlays for changes in enabled audio, microphone or brightness sources. Initial readings stay silent.",
            "音频、麦克风或亮度等已启用来源发生变化时显示屏幕提示。首次读取不弹出。"),
    "wallpaper": ("Draw an independent background layer on outputs allowed by `wallpaper.enable`. Avoid competing providers.",
                  "在 `wallpaper.enable` 已开启的屏幕上显示壁纸。"),
    "power-profiles": ("Select modes from the power profiles service. Choices can also appear in the battery panel.",
                       "通过电源模式服务切换模式，也可在电池面板中查看。"),
}
COLORS = {
    "background": ("#0c131c", "Bar fill. The `ses` preset also uses it for an omitted `surface`.",
                   "顶栏底色。使用 `ses` 预设时，省略的 `surface` 也跟随此值。"),
    "surface": ("#111c29", "Panel and OSD fill. Check text contrast on both fills.",
                "面板和屏幕提示的底色。正文需要在两种底色上都能看清。"),
    "foreground": ("#f3f5fa", "Main text and icons. Contrast against both fills and `hover` must reach 4.5 to 1.",
                   "正文和主要图标。与两种底色和 `hover` 的对比度均须达到 4.5 比 1。"),
    "secondary": ("#a8b8cc", "Secondary labels and muted values. Minimum contrast against both fills is 3 to 1.",
                  "次要文字和静音状态。与两种底色的对比度均须达到 3 比 1。"),
    "accent": ("#83e8ca", "Selection and active controls. Require 3 to 1 against both fills and 4.5 to 1 against `onAccent`.",
               "选中项和活跃控件。与两种底色的对比度均须达到 3 比 1，与 `onAccent` 须达到 4.5 比 1。"),
    "onAccent": ("#0c131c", "Text and icons on `accent`. Minimum contrast is 4.5 to 1.",
                 "强调色上的文字和图标。与 `accent` 的对比度须达到 4.5 比 1。"),
    "track": ("#374259", "Unfilled slider and meter segments. In `ses` an omitted `border` follows it.",
              "滑块轨道和仪表未填充部分。使用 `ses` 预设时，省略的 `border` 跟随此值。"),
    "border": ("#43526c", "Panel dividers, including the line between hub sections.",
               "面板分隔线，包括信息中心各区域间的分隔线。"),
    "hover": ("#233041", "Fill under the pointer. Require 4.5 to 1 against `foreground`.",
              "指针悬停时的底色。与 `foreground` 的对比度须达到 4.5 比 1。"),
    "disabled": ("#657184", "Unavailable controls and inactive radio icons.",
                 "不可用控件及关闭状态的无线设备图标。"),
    "danger": ("#ff8495", "Critical notices, destructive actions and low battery. Require 3 to 1 against both fills.",
               "紧急通知、破坏性操作和低电量提示。与两种底色的对比度均须达到 3 比 1。"),
    "success": ("#91db9e", "Checked states. Require 3 to 1 against both fills. Follows `accent` when omitted in `ses`.",
                "勾选状态。与两种底色的对比度均须达到 3 比 1。使用 `ses` 预设时，省略则跟随 `accent`。"),
    "warning": ("#ffd99e", "Urgent workspaces. Require 3 to 1 against both fills. Follows `danger` when omitted in `ses`.",
                "需要注意的工作区。与两种底色的对比度均须达到 3 比 1。使用 `ses` 预设时，省略则跟随 `danger`。"),
}
for module, notes in MODULE_NOTES.items():
    NOTES["modules." + module] = (not FLAGS[module], *notes)
for role, notes in COLORS.items():
    NOTES["theme.palette." + role] = notes


def canonical(path):
    if path.startswith("outputs.") and not path.endswith(".osd.enable"):
        suffix = path.removeprefix("outputs.<name>.")
        return suffix if "." in suffix else "bar." + suffix
    if path.removeprefix("theme.") in ROLES:
        return "theme.palette." + path.split(".")[1]
    return path


def literal(value):
    # These value types share the same literal syntax in TOML and JSON.
    return json.dumps(value, ensure_ascii=False)


def default(path, lang):
    if path.startswith("modules."):
        return literal(FLAGS[path.split(".")[1]])
    if path != canonical(path):
        return canonical(path)
    if path == "outputs.<name>.osd.enable":
        return "true"
    if path in ("theme.mediaCover", "wallpaper.image", "extensions.nearby.snapshot"):
        return ("unset", "未设置")[lang]
    value = DEFAULTS
    for part in path.split("."):
        value = value[part]
    return literal(value)


def choices(path, kind):
    return PRESETS if path == "theme.preset" else ENUMS.get(kind, [])


def entries(values, lang):
    return (", ", "、")[lang].join(f"`{v}`" for v in values)


def row(path, kind, lang):
    key = canonical(path)
    value, en, zh = NOTES[key]
    notes = (en, zh)[lang]
    if path == "outputs.<name>.wallpaper.enable":
        notes = ("Override `wallpaper.enable` for this monitor only. Requires `modules.wallpaper`.",
                 "只覆盖这一块屏幕上的 `wallpaper.enable`。需要开启 `modules.wallpaper`。")[lang]
    if TYPES[kind] == "int":
        low, high, *units = LIMITS[key]
        span = str(low) if low == high else f"{low}–{high}"
        suffix = "%" if units[lang] == "%" else " " + units[lang]
        notes = f"{span}{suffix}" + (". ", "。")[lang] + notes
    options = choices(path, kind)
    if any(f"`{option}`" not in notes for option in options):
        notes = entries(options, lang) + (". ", "。")[lang] + notes
    return f"| `{path}` | `{TYPES[kind]}` | `{default(path, lang)}` | `{literal(value)}` | {notes} |"


DEVELOPMENT_MODULES = {"nearby", "night-light"}


def sections(lang):
    collect = entries([m for m in module_list("COLLECT") if m not in DEVELOPMENT_MODULES], lang)
    percentages = entries(module_list("PERCENTAGES"), lang)
    return {
        "bar": (
            f"Each ID can appear only once across `left`, `center` and `right`. The separate `iconOnly` list accepts {percentages} without duplicates. A disabled module stays hidden.",
            f"每个 ID 在 `left`、`center`、`right` 中总共只能出现一次。独立列表 `iconOnly` 只接受 {percentages}，不能重复。禁用的模块始终隐藏。"),
        "modules": (
            "A switch controls the feature everywhere. To hide just a button, change the [bar layout](../modules/bar.md). See [panels and topics](../modules/README.md) for the commands each module accepts.",
            "开关影响整项功能。只想去掉一个按钮，改[顶栏布局](../modules/bar.zh-CN.md)即可。各模块的面板和订阅命令见[模块索引](../modules/README.zh-CN.md)。"),
        "controlCenter": (
            f"With `modules.control-center` enabled, each available entry appears at most once in the panel. The three lists accept the same IDs. Everyday controls appear in this order unless reordered or pinned. {collect}. The default pins also include `night-light`, available only in [development sessions](../development/testing.md)."
            '\n\nTo keep the microphone out of the control center, set both `pinned = ["display", "keyboard", "lock"]` and `exclude = ["microphone"]` under `[controlCenter]`. A pinned ID cannot also be excluded, and removing a pin alone still allows automatic collection.',
            f"开启 `modules.control-center` 后，面板内每个可用项最多出现一次。三个列表接受相同的模块名。日常控件的默认收纳顺序为 {collect}。默认固定列表还包含仅在[开发环境](../development/testing.zh-CN.md)中可用的 `night-light`。"
            '\n\n想让控制中心隐藏麦克风，可以在 `[controlCenter]` 下同时写入 `pinned = ["display", "keyboard", "lock"]` 和 `exclude = ["microphone"]`。同一项不能既固定又排除。只取消固定，自动收纳仍可能把它加回来。'),
        "compositor": ("Monitor placement, scale and shortcuts stay in your [compositor configuration](../integration/compositors.md).",
                       "显示器排列、缩放和快捷键仍在[合成器](../integration/compositors.zh-CN.md)里设置。"),
        "services": (
            "Read-only mode takes priority over agent settings. Keep passwords, tokens and PINs out of the file.",
            "只读模式优先于代理设置。请勿在配置文件内填写密码、令牌或 PIN。"),
        "launcher": ("These settings apply the next time you open the [launcher](../modules/launcher.md) with `modules.launcher` enabled.",
                     "启用 `modules.launcher` 后，下次打开[应用启动器](../modules/launcher.zh-CN.md)时使用这些设置。"),
        "notifications": (
            "Enable `modules.notifications` outside read-only mode. Turning off popups keeps the [notification service](../modules/notifications.md) running.",
            "需要开启 `modules.notifications` 并退出只读模式。关闭弹窗后，[通知服务](../modules/notifications.zh-CN.md)仍然运行。"),
        "tray": ("Enable `modules.tray` outside read-only mode. An [empty tray](../modules/tray.md) takes no space.",
                 "需要开启 `modules.tray` 并退出只读模式。[系统托盘](../modules/tray.zh-CN.md)里没有应用时不占空间。"),
        "clipboard": (
            "Enable `modules.clipboard` outside read-only mode. Changing the sensitive-content filter clears [clipboard history](../modules/clipboard.md). Sensitive MIME markers always block capture.",
            "需要开启 `modules.clipboard` 并退出只读模式。修改敏感内容过滤规则会清空[剪贴板历史](../modules/clipboard.zh-CN.md)。带敏感标记的内容始终会跳过。"),
        "osd": ("Requires `modules.osd` and an enabled level source. Hiding the bar does not disable overlays.",
                "需要开启 `modules.osd` 和相应数据源。隐藏顶栏不影响提示。"),
        "wallpaper": ("Requires `modules.wallpaper`. Relative paths start at the selected configuration file's directory.",
                      "需要开启 `modules.wallpaper`。相对路径以所选配置文件所在目录为基准。"),
        "outputs": (
            "Replace `<name>` with a nonblank, exact name from `ses stats`, for example `\"DP-1\"`. A path in the default column means inheritance. Bar visibility, OSD and wallpaper are independent. Arrays replace the entire inherited list.",
            "将 `<name>` 换成 `ses stats` 给出的非空白完整名称，例如 `\"DP-1\"`。默认值栏中的路径表示继承该字段。顶栏、OSD 和壁纸相互独立。数组会替换整个继承列表。"),
        "theme": (
            "Font fields take a nonblank family name (≤128 bytes, no slash) or absolute path (≤4096 bytes), without control characters. Environment overrides only apply to the default family names. See [themes and exports](../integration/themes.md).",
            "字体字段接受非空白字体族名（最多 128 字节，无斜杠）或绝对路径（最多 4096 字节），不能含控制字符。环境变量只对默认字体族生效。参见[主题与导出](../integration/themes.zh-CN.md)。"),
        "theme.palette": (
            "All colors use quoted `#RRGGBB` strings. The table shows the built-in `ses` colors. Other presets supply their own values. SES checks contrast after resolving overrides.",
            "颜色均为带引号的 `#RRGGBB` 字符串。表中是内置 `ses` 配色。其他预设使用各自的颜色。SES 合并覆盖项后检查对比度。"),
        "legacy": (
            "Flat keys under `[theme]` override the corresponding `[theme.palette]` values. The default column identifies that role. For new configurations use the nested form. Remove flat keys after migration.",
            "`[theme]` 下的扁平字段会覆盖 `[theme.palette]` 中对应的值。默认值栏列出对应角色。新配置请使用嵌套形式，迁移后删除旧字段。"),
        "extensions": (
            "These fields are listed for compatibility. For setup and examples, see the [development guide](../development/testing.md).",
            "这里列出兼容的开发字段。使用方法和示例见[开发指南](../development/testing.zh-CN.md)。"),
    }


def group(path):
    if path.startswith("modules.") and path.split(".")[1] in DEVELOPMENT_MODULES:
        return "extensions"
    if path.startswith("theme.palette."):
        return "theme.palette"
    if path.startswith("theme.") and path != canonical(path):
        return "legacy"
    return path.split(".")[0]


def public_key(path):
    if path.startswith("outputs.<name>."):
        rest = path.split(".", 2)[2]
        if rest.startswith(("osd.", "wallpaper.")):
            return "outputs.<name>.modules." + rest
        return "outputs.<name>.layout." + rest
    if path.startswith("modules."):
        return path + ".enable"
    if path.startswith("bar."):
        return "layout." + path[4:]
    if path.startswith(("tray.", "launcher.", "notifications.", "osd.", "wallpaper.", "clipboard.")):
        return "modules." + path
    return {"services.volumeLimit": "modules.audio.volumeLimit",
            "services.networkAgent": "modules.network.agent",
            "services.bluetoothAgent": "modules.bluetooth.agent"}.get(path, path)


def mapping_example():
    toml, nix = [], []
    for path in ("bar.right", "modules.osd", "osd.output", "outputs.<name>.height",
                 "outputs.<name>.osd.position", "theme.palette.accent"):
        value = NOTES[canonical(path)][0]
        key = public_key(path).replace("<name>", '"DP-1"')
        toml.append(f"{key} = {literal(value)}")
        formatted = literal(value)
        if isinstance(value, list):
            formatted = "[ " + " ".join(map(literal, value)) + " ]"
        nix.append(f"  {key} = {formatted};")
    return ["```toml", *toml, "```", "", "```nix", "programs.ses.settings = {", *nix, "};", "```"]


def index(schema, lang):
    headings = sections(lang)
    intro = [
        "# Configuration reference", "",
        "[简体中文](fields.zh-CN.md) · [Manual](../README.md) · [File locations and reload](README.md) · "
        "[Configuration examples](cookbook.md) · [Expanded defaults](../../examples/declarative/default.toml)", "",
        "Search for a full key such as `bar.height`, or jump to a table below. "
        "Write `bar.height = 30` at the top of the file or `height = 30` inside `[bar]`. "
        "Omit keys to keep their defaults. All fields support hot reload of the selected file.", "",
        "Each example is a single value. `bool` takes `true` or `false`. `int` ranges include both ends. "
        "Quote strings, paths, enum values and `#RRGGBB` colors. `string[]` and `module[]` take lists of quoted strings or module IDs. "
        "A field name in the default column means the value is inherited. An unset file is needed only when its feature requires it.",
    ] if lang == 0 else [
        "# 配置字段参考", "",
        "[English](fields.md) · [手册首页](../README.zh-CN.md) · [配置路径与热重载](README.zh-CN.md) · "
        "[配置示例](cookbook.zh-CN.md) · [展开的默认值](../../examples/declarative/default.toml)", "",
        "可以直接搜索 `bar.height` 这样的完整字段名，也可以从下方跳到对应的表。"
        "在文件开头写 `bar.height = 30`，或在 `[bar]` 下写 `height = 30`，两种写法效果相同。"
        "省略的字段使用默认值。当前配置文件里的所有字段都支持热重载。", "",
        "表中各行的示例值可以单独使用。`bool` 填 `true` 或 `false`。`int` 是整数，范围包含两端。"
        "字符串、路径、枚举值和 `#RRGGBB` 颜色都要加引号。`string[]` 和 `module[]` 是字符串或模块名列表，每项加引号。"
        "默认值栏写着字段名时，表示继承那一项。标为「未设置」的文件路径只在相关功能需要时填写。",
    ]
    ticks = chr(96)
    lines = intro[:4] + [
        ("Version 2 uses the keys below. A module starts when placed or configured. Explicit false wins. See the [upgrade guide](README.md#upgrade-an-existing-file).",
         "新版使用以下字段。写入布局或设置参数就会启用模块，显式关闭优先。详见[旧配置升级](README.zh-CN.md#升级旧配置)。")[lang],
        "", ("## Version 2 fields", "## 新版字段")[lang], "",
        ("| Field | Type | Example |", "| 字段 | 类型 | 示例 |")[lang], "| --- | --- | --- |"]
    added = set()
    def entry(key, kind, value):
        if key in added:
            return
        added.add(key)
        lines.append(f"| **{ticks}{key}{ticks}** | {kind} | {ticks}{value}{ticks} |")
    for key, kind, value in [
        ("version","int","2"), ("layout.control-center","module[]",'["microphone", "clipboard"]'),
        ("layout.hidden","module[]",'["launcher"]'), ("modules.clock.format","string",'"%H:%M"'),
        ("outputs.<name>.enable","bool","false"),
        ("outputs.<name>.modules.<id>.enable","bool","false"),
        ("outputs.<name>.layout.hidden","module[]",'["tray"]'),
        ("outputs.<name>.layout.control-center","module[]","[]")
    ]:
        entry(key,kind,value)
    for path, kind in schema:
        if not path.startswith(("controlCenter.","extensions.","modules.display","modules.keyboard")):
            main = row(path,kind,lang).split(" | ")
            entry(public_key(path), main[1], literal(NOTES[canonical(path)][0]))
    lines += ["", ("Use the same module fields under each output. The standard [desktop example](../../examples/declarative/default.toml) lists the defaults. The tables below retain version 1 names, ranges and migration details.",
                   "每台显示器都可以用同样的模块字段。[标准配置](../../examples/declarative/default.toml)列出各项默认值。下方保留旧版字段、取值范围和兼容说明。")[lang], "",
              ("## Version 1 reference", "## 旧版字段参考")[lang], "", *intro[4:]]
    titles = {key: key for key in headings}
    titles["legacy"] = ("Legacy colors", "旧版颜色字段")[lang]
    titles["extensions"] = ("Development settings", "开发选项")[lang]
    lines.append(" · ".join(
        f"[{name}](#{name.lower().replace('.', '').replace(' ', '-')})" for name in titles.values()
    ))
    lines += ["", ("For example, these [Nix settings](../integration/nix.md) and TOML settings give the same layout and colors. Replace `DP-1` with your monitor name.",
                   "下面的 TOML 和 [Nix 设置](../integration/nix.zh-CN.md)会得到相同的布局和配色。把 `DP-1` 换成自己的显示器名称。")[lang], "", *mapping_example()]
    for key, notes in headings.items():
        lines += [
            "", f"## {titles[key]}", "", notes[lang], "",
            ("| TOML path | Type | Default | Example | When to use it |",
             "| TOML 路径 | 类型 | 默认值 | 示例值 | 用途与限制 |")[lang],
            "|---|---|---|---|---|",
        ]
        lines += [row(path, kind, lang) for path, kind in schema if group(path) == key]
    lines += ["", "<!-- Generated by scripts/config-reference.py. -->"]
    return "\n".join(lines) + "\n"


def checked_schema():
    schema = list(fields("Config"))
    paths = {path for path, _ in schema}
    if len(paths) != len(schema):
        raise ValueError("duplicate generated field paths")
    keys = {canonical(path) for path in paths}
    if keys != NOTES.keys():
        raise ValueError(f"field documentation out of sync: {sorted(keys ^ NOTES.keys())}")
    if not all(en.strip() and zh.strip() for _, en, zh in NOTES.values()):
        raise ValueError("each field needs both English and Chinese notes")
    numeric = {canonical(path) for path, kind in schema if TYPES[kind] == "int"}
    if numeric != LIMITS.keys():
        raise ValueError(f"numeric limits out of sync: {sorted(numeric ^ LIMITS.keys())}")
    if {group(path) for path in paths} != sections(0).keys():
        raise ValueError("field groups and reference headings differ")
    return schema


def snippets(page):
    """Read fenced examples including indented, quoted and tilde fences."""
    lines = iter(enumerate(page.read_text().splitlines(), 1))
    for number, line in lines:
        start = re.fullmatch(r"((?:\s*>\s*)*)\s*(`{3,}|~{3,})\s*(.*)", line)
        if not start:
            continue
        quote, fence, info = start.groups()
        body = []
        for _, content in lines:
            content = content.removeprefix(quote)
            if re.fullmatch(rf"\s*{fence[0]}{{{len(fence)},}}\s*", content):
                break
            body.append(content)
        else:
            raise ValueError(f"{page.relative_to(ROOT)}:{number}: unclosed code fence")
        yield number, info.split(maxsplit=1)[0].lower() if info else "", "\n".join(body) + "\n"


def check_guides(schema):
    en, zh = DOCS / "README.md", DOCS / "README.zh-CN.md"
    blocks = [[(kind, body) for _, kind, body in snippets(page)] for page in (en, zh)]
    if not blocks[0] or blocks[0] != blocks[1]:
        raise SystemExit("configuration guides must contain matching code blocks")
    if tomllib.loads(blocks[0][0][1]) != tomllib.loads((EXAMPLES.parent / "declarative/minimal.toml").read_text()):
        raise SystemExit("opening configuration must match examples/declarative/minimal.toml")
    for guide in (en, zh):
        doc = guide.read_text()
        prose = re.sub(r"```.*?```", "", doc, flags=re.S)
        terms = set(re.findall(r"[\w-]+", " ".join(re.findall(r"`([^`]+)`", prose))))
        dev = (DOCS.parent / "development" / guide.name.replace("README", "testing")).read_text()
        reference = index(schema, int(guide == zh))
        for path, _ in schema:
            if group(path) == "extensions":
                if f"`{path}`" not in dev:
                    raise SystemExit(f"missing developer guide entry for {path}")
            elif path.split(".")[-1] not in terms and public_key(path) not in reference and not path.startswith("controlCenter.") and path not in ("modules.display", "modules.keyboard"):
                raise SystemExit(f"{guide.name}: missing guide entry for {path}")
        for recipe in EXAMPLES.glob("*.toml"):
            if f"configs/{recipe.name})" not in doc:
                raise SystemExit(f"{guide.name}: missing link for {recipe.name}")


def sample(path, value):
    """Expand one table example with the minimum dependencies for check-config."""
    path = path.replace("<name>", '"DP-1"')
    lines = [f"{path} = {literal(value)}"]
    if path.startswith("extensions.nearby."):
        if path.endswith(".snapshot"):
            lines.append("extensions.nearby.enable = true")
        else:
            lines.append('extensions.nearby.snapshot = "nearby.json"')
    if path.split(".")[-1] in ("left", "center", "right"):
        # A slot is legal on its own even if a different inherited group
        # already contains it. Isolate placement from duplicate detection.
        prefix, region = path.rsplit(".", 1)
        lines.extend(f"{prefix}.{other} = []" for other in ("left","center","right") if other != region)
    if path == "controlCenter.exclude":
        # Isolate allowed IDs from the independent pinned/exclude conflict rule.
        lines.append("controlCenter.pinned = []")
    if "wallpaper." in path:
        lines.append("modules.wallpaper = true")
        prefix, key = path.rsplit(".", 1)
        if key == "image":
            lines.append(f'{prefix}.mode = "fill"')
        elif key == "mode":
            lines.append(f'{prefix}.image = "desktop.png"')
    return "\n".join(lines) + "\n"


def probes(path, kind):
    key = canonical(path)
    value = NOTES[key][0]
    if key in LIMITS:
        low, high, *_ = LIMITS[key]
        for option in sorted({low - 1, low, high, high + 1} - {value}):
            yield option, low <= option <= high
    elif options := choices(path, kind):
        for option in options:
            if option != value:
                yield option, True
        yield "invalid-option", False
    elif kind == "Vec<Module>":
        if key.startswith("controlCenter."):
            allowed = module_list("COLLECT")
        elif key == "bar.iconOnly":
            allowed = module_list("PERCENTAGES")
        else:
            allowed = [m for m in FLAGS if m not in ("osd", "wallpaper")]
        for ident in FLAGS:
            yield [ident], ident in allowed
        yield [allowed[0], allowed[0]], key.startswith("controlCenter.")
    elif key == "launcher.terminal":
        for n in (32, 33):
            yield ["foot"] * n, n == 32
        for size in (4096, 4097):
            yield ["foot", "x" * size], size == 4096
    elif key in ("theme.font", "theme.cjkFont", "theme.iconFont"):
        for prefix, size in (("", 128), ("/", 4096)):
            value = prefix + "x" * (size - len(prefix))
            yield value, True
            yield value + "x", False


def check_binary(binary, schema, examples, blocks):
    def run(path, label, valid=True):
        result = subprocess.run([binary, "check-config", "--config", path],
                                text=True, capture_output=True, timeout=15)
        expected = 0 if valid else 1
        if result.returncode != expected:
            raise SystemExit(f"{label}: expected exit {expected}, got {result.returncode}. "
                             f"{result.stderr.strip()}")

    presets = subprocess.check_output([binary, "theme", "list"], text=True).splitlines()
    if presets != PRESETS:
        raise SystemExit("theme list differs from documented preset names")
    theme = json.loads(subprocess.check_output([binary, "theme", "export"]))
    if (theme["preset"], theme["colors"]) != (DEFAULTS["theme"]["preset"], DEFAULTS["theme"]["palette"]):
        raise SystemExit("default theme differs from examples/configs/defaults.toml")
    for file in examples:
        run(file, file.relative_to(ROOT))
    checked = 0
    with tempfile.TemporaryDirectory(prefix="ses-config-") as tmp:
        folder = Path(tmp)
        (folder / "nearby.json").symlink_to(ROOT / "fixtures/nearby.json")
        for image in ("cover.png", "desktop.png"):
            (folder / image).symlink_to(ROOT / "assets/screenshots/clock.png")
        file = folder / "sample.toml"
        for path, kind in schema:
            file.write_text(sample(path, NOTES[canonical(path)][0]))
            run(file, path)
            for value, valid in probes(path, kind):
                file.write_text(sample(path, value))
                run(file, f"{path} = {value!r}"[:120], valid)
                checked += 1
        # Run the manual examples in their own configuration directory.
        snippets_dir = folder / "snippets"
        snippets_dir.mkdir()
        # The wallpaper walkthrough asks the reader to supply this image.
        wallpaper = ROOT / "assets/screenshots/clock.png"
        file = snippets_dir / "config.toml"
        for location, body in blocks:
            file.write_text(body.replace('"/mnt/pictures/mountains.png"', literal(str(wallpaper))))
            run(file, location)
    print(f"SES checked {len(examples)} files, {len(blocks)} TOML blocks, "
          f"{len(schema)} field samples and {checked} boundary/option cases.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--binary", help="run all examples, field samples and bounds through SES")
    args = parser.parse_args()
    schema = checked_schema()
    for lang, name in enumerate(("fields.md", "fields.zh-CN.md")):
        dest = DOCS / name
        result = index(schema, lang)
        if args.write:
            dest.write_text(result)
        elif not dest.exists() or dest.read_text() != result:
            raise SystemExit(f"{name} changed. Run python3 scripts/config-reference.py --write")
    check_guides(schema)
    examples = [ROOT / "example.toml", *sorted((ROOT / "examples").rglob("*.toml"))]
    pages = sorted(ROOT.glob("README*.md")) + sorted((ROOT / "manual").rglob("*.md"))
    blocks = [(f"{page.relative_to(ROOT)}:{line}", body)
              for page in pages for line, kind, body in snippets(page) if kind == "toml"]
    print(f"Verified {len(schema)} fields in each language, including {len(FLAGS)} module switches.")
    if args.binary:
        check_binary(args.binary, schema, examples, blocks)


if __name__ == "__main__":
    main()
