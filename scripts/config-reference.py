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
LEGACY = ROOT / "tests/fixtures/defaults-v1.toml"
V1_DEFAULTS = tomllib.loads(LEGACY.read_text())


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
    "bool": "bool", "usize": "int", "u8": "int", "u16": "int", "u32": "int", "i64": "int",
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
        "Rank launches using up to 512 desktop IDs, counts and relative order in `$XDG_STATE_HOME/ses/launcher.json`. Disabling leaves the file intact. Use `ses launcher clear-history` to remove it.",
        "在 `$XDG_STATE_HOME/ses/launcher.json` 保存最多 512 个桌面 ID、次数和相对顺序，用于启动排序。关闭后仍保留文件。用 `ses launcher clear-history` 删除。"),
    "notifications.historyLimit": (30,
        "Retain this many expired notices. Active and expired entries share a hard limit of 200. SES removes expired entries first.",
        "限制过期通知的保留条数。有效和过期通知合计最多 200 条，优先移除已过期的通知。"),
    "notifications.maxVisible": (2,"Maximum simultaneous popups. Further messages wait in order.","同时弹出的通知上限，其余通知依次排队。"),
    "notifications.timeoutMs": (3500,
        "Default expiry and maximum popup duration. Client expiry wins. Critical and resident notices have no default expiry.",
        "默认过期时间及弹窗时长上限。客户端指定的过期时间优先。紧急和常驻通知无默认过期时间。"),
    "notifications.quiet": (True,
        "Start in do-not-disturb mode. Changing this value on reload resets the temporary choice. History still works.",
        "启动时进入勿扰模式。重载时改动此值会重设临时选择，仍保留历史。"),
    "notifications.popups": (False,
        "Allow overlays outside quiet mode. Set to false to keep history without popups even after leaving quiet mode.",
        "允许在非勿扰状态下弹窗。关闭后即使退出勿扰模式，也只保留历史。"),
    "tray.maxItems": (6,
        "Cap visible application icons before overflow. Available space may reduce the number further.",
        "设置折叠前可见的应用图标数上限。空间不足时可能进一步减少。"),
    "clipboard.privacy": (True,
        "Set to true to start paused. F2 in the clipboard panel toggles capture and hides history when pausing. A manual pause survives reloads while enabled.",
        "设为 true 时启动后暂停记录。在剪贴板面板按 F2 切换，暂停时隐藏历史。保持启用时，手动暂停状态跨重载保留。"),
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
        "Local PNG, JPEG or WebP, 1 byte to 32 MiB. At most 8192 pixels per side and 33,554,432 total pixels. Ignored in `solid` mode.",
        "本地 PNG、JPEG 或 WebP，1 字节至 32 MiB。每边最多 8192 像素，总像素数不超过 33,554,432。`solid` 模式忽略此项。"),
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
        "Compatibility only. SES uses square corners and accepts only 0.",
        "仅用于兼容旧配置。SES 使用直角，只接受 0。"),
}

MODULE_NOTES = {
    "launcher": ("Search XDG applications and desktop actions. See `launcher.terminal` and `launcher.history`.",
                 "搜索 XDG 应用和桌面操作。参见 `launcher.terminal` 与 `launcher.history`。"),
    "workspaces": ("Show workspaces. Switching requires compositor support and write access.",
                   "显示工作区。切换需要合成器支持并允许写操作。"),
    "window-title": ("Show the focused title in the space left on each bar when the adapter supplies it.",
                     "在顶栏的剩余空间显示当前窗口的标题。没有标题或应用 ID 时留空。"),
    "clock": ("Show local time. The hub opens if calendar, media or notifications are available.",
              "显示本地时间。日历、媒体或通知可用时可打开信息中心。"),
    "bluetooth": ("Show BlueZ adapters and devices. Turning Bluetooth off keeps the button available. New pairing may need `services.bluetoothAgent` or an external agent.",
                  "通过 BlueZ 查看蓝牙适配器和设备。关闭蓝牙后保留按钮。新配对可能需要 `services.bluetoothAgent` 或外部代理。"),
    "network": ("Use NetworkManager to show the primary wired or wireless connection and available Wi-Fi networks. See `services.networkAgent` for authentication.",
                "通过 NetworkManager 显示主要有线或无线连接及可用的 Wi-Fi 网络。认证设置见 `services.networkAgent`。"),
    "audio": ("Show PulseAudio-compatible outputs and application streams. `services.volumeLimit` caps requests.",
              "显示 PulseAudio 兼容服务提供的输出设备和应用音频流。`services.volumeLimit` 限制音量请求。"),
    "brightness": ("Adjust the system backlight through logind, down to 5%. The icon disappears without a backlight. External monitors have no separate DDC/CI control.",
                   "通过 logind 调节系统背光，最低 5%。没有背光设备时自动隐藏。不支持通过 DDC/CI 单独调节外接屏。"),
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
    "tray": ("Host StatusNotifier items. Place `tray` on the bar or in the control center.",
             "托管 StatusNotifier 项。可将 `tray` 放在顶栏或控制中心。"),
    "osd": ("Show overlays for changes in enabled audio, microphone or brightness sources. Initial readings stay silent.",
            "音频、麦克风或亮度等已启用来源发生变化时显示屏幕提示。首次读取不弹出。"),
    "wallpaper": ("Draw an independent background layer on outputs allowed by `wallpaper.enable`. Avoid competing providers.",
                  "在 `wallpaper.enable` 已开启的屏幕上显示壁纸。"),
    "power-profiles": ("Select power modes even on a desktop without a battery. Choices can also appear in the battery panel.",
                       "通过电源模式服务切换模式。没有电池的台式机也能独立使用。"),
}
COLORS = {
    "background": ("#0c131c", "Bar fill. The `ses` preset also uses it for an omitted `surface`.",
                   "顶栏底色。使用 `ses` 预设时，省略的 `surface` 也跟随此值。"),
    "surface": ("#111c29", "Panel and OSD fill. Check text contrast on both fills.",
                "面板和屏幕提示的底色。正文需要在两种底色上都能看清。"),
    "foreground": ("#f3f5fa", "Main text and icons. Aim for contrast against both fills and `hover` of 4.5 to 1.",
                   "正文和主要图标。与两种底色和 `hover` 的对比度建议达到 4.5 比 1。"),
    "secondary": ("#a8b8cc", "Secondary labels and muted values. Recommended contrast against both fills is 3 to 1.",
                  "次要文字和静音状态。与两种底色的对比度建议达到 3 比 1。"),
    "accent": ("#83e8ca", "Selection and active controls. Aim for 3 to 1 against both fills and 4.5 to 1 against `onAccent`.",
               "选中项和活跃控件。与两种底色的对比度建议达到 3 比 1，与 `onAccent` 建议达到 4.5 比 1。"),
    "onAccent": ("#0c131c", "Text and icons on `accent`. Recommended contrast is 4.5 to 1.",
                 "强调色上的文字和图标。与 `accent` 的对比度建议达到 4.5 比 1。"),
    "track": ("#374259", "Unfilled slider and meter segments. In `ses` an omitted `border` follows it.",
              "滑块轨道和仪表未填充部分。使用 `ses` 预设时，省略的 `border` 跟随此值。"),
    "border": ("#43526c", "Panel dividers, including the line between hub sections.",
               "面板分隔线，包括信息中心各区域间的分隔线。"),
    "hover": ("#233041", "Fill under the pointer. Aim for 4.5 to 1 against `foreground`.",
              "指针悬停时的底色。与 `foreground` 的对比度建议达到 4.5 比 1。"),
    "disabled": ("#657184", "Unavailable controls and inactive radio icons.",
                 "不可用控件及关闭状态的无线设备图标。"),
    "danger": ("#ff8495", "Critical notices, destructive actions and low battery. Aim for 3 to 1 against both fills.",
               "紧急通知、破坏性操作和低电量提示。与两种底色的对比度建议达到 3 比 1。"),
    "success": ("#91db9e", "Checked states. Aim for 3 to 1 against both fills. Follows `accent` when omitted in `ses`.",
                "勾选状态。与两种底色的对比度建议达到 3 比 1。使用 `ses` 预设时，省略则跟随 `accent`。"),
    "warning": ("#ffd99e", "Urgent workspaces. Aim for 3 to 1 against both fills. Follows `danger` when omitted in `ses`.",
                "需要注意的工作区。与两种底色的对比度建议达到 3 比 1。使用 `ses` 预设时，省略则跟随 `danger`。"),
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
    value = V1_DEFAULTS
    for part in path.split("."):
        value = value[part]
    return literal(value)


def choices(path, kind):
    return PRESETS if path == "theme.preset" else ENUMS.get(kind, [])


def entries(values, lang):
    return (", ", "、")[lang].join(f"`{v}`" for v in values)


def description(path, kind, lang):
    key = canonical(path)
    _, en, zh = NOTES[key]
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
    return notes


def row(path, kind, lang):
    value = NOTES[canonical(path)][0]
    return (f"| `{path}` | `{TYPES[kind]}` | `{default(path, lang)}` | "
            f"`{literal(value)}` | {description(path, kind, lang)} |")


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
            '\n\nTo keep the microphone out of the control center, set both `pinned = ["display", "keyboard", "lock"]` and `exclude = ["microphone"]` under `[controlCenter]`. An explicit pin conflicts with an exclusion. Removing a pin alone still allows automatic collection.',
            f"开启 `modules.control-center` 后，面板内每个可用项最多出现一次。三个列表接受相同的模块名。日常控件的默认收纳顺序为 {collect}。默认固定列表还包含仅在[开发环境](../development/testing.zh-CN.md)中可用的 `night-light`。"
            '\n\n想让控制中心隐藏麦克风，可以在 `[controlCenter]` 下同时写入 `pinned = ["display", "keyboard", "lock"]` 和 `exclude = ["microphone"]`。同一项不能既显式固定又排除。只取消固定，自动收纳仍可能把它加回来。'),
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
            "All colors use quoted `#RRGGBB` strings. The table shows the built-in `ses` colors. Other presets supply their own values. Low contrast produces a warning and leaves the supplied colors intact.",
            "颜色均为带引号的 `#RRGGBB` 字符串。表中是内置 `ses` 配色。其他预设使用各自的颜色。对比度过低时会提示，保留用户指定的颜色。"),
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
    toml = ["version = 2", 'layout.control-center = ["microphone"]']
    nix = ["  version = 2;", '  layout.control-center = [ "microphone" ];']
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


# A v2 field can have a different meaning from the record that stores it.
# Use the same scope declarations to publish the tables and exercise the CLI.
SCREEN_OPTIONS = {
    "clock.format", "calendar.weekStart", "launcher.terminal", "notifications.popups",
    "notifications.maxVisible", "osd.output", "osd.position", "osd.margin",
    "wallpaper.mode", "wallpaper.color", "wallpaper.image", "tray.maxItems",
}


def per_screen(key):
    return key.startswith("layout.") or (
        key.startswith("modules.")
        and (key.endswith(".enable") or key.removeprefix("modules.") in SCREEN_OPTIONS)
    )


EXTRA = {
    "authentication.clock.format": ("string", "%H:%M", "Time format. Add %S to show seconds.", "时间格式。加 %S 可以显示秒。"),
    "authentication.clock.size": ("int", 96, "Clock size in logical pixels, 24–180.", "时钟字号，24–180 逻辑像素。"),
    "authentication.clock.showDate": ("bool", False, "Show the date under the clock.", "在时钟下方显示日期。"),
    "authentication.input.width": ("int", 320, "Field width in logical pixels, 120–960.", "输入框宽度，120–960 逻辑像素。"),
    "authentication.input.height": ("int", 42, "Field height in logical pixels, 28–96.", "输入框高度，28–96 逻辑像素。"),
    "authentication.input.timeout": ("int", 30, "Clear input after 5–600 idle seconds.", "闲置多少秒清空输入，5–600。"),
    "authentication.input.alwaysVisible": ("bool", False, "Keep the input on the active screen.", "在当前交互屏幕上常显输入框。"),
    "authentication.wallpaper.blur": ("int", 32, "Blur in source pixels, 0–96.", "模糊强度按源图像素计算，0–96。"),
    "authentication.wallpaper.dim": ("float", 0.35, "Darken the image by 0–1, rounded to 1%.", "压暗比例，0–1，四舍五入到百分之一。"),
    "version": ("int", 2, "Use 2 for new files. Use 1 to retain legacy defaults.",
                "新文件写 2。要保留旧版默认行为可写 1。"),
    "layout.control-center": ("module[]", ["microphone", "power-profiles"],
        "Order the buttons in the panel. An empty list clears it. Add `control-center` to the bar if you supplied a right-hand list.",
        "按顺序列出面板按钮，空数组清空面板。如果指定了 `right` 列表，记得把 `control-center` 放进某个顶栏区域。"),
    "layout.hidden": ("module[]", ["launcher"],
        "Hide buttons on the bar and in the panel. This list never enables a module. Enabled panels still accept commands.",
        "隐藏顶栏和控制中心的按钮。这一项不会启用模块，已启用的面板仍可通过命令打开。"),
    "modules.clock.format": ("string", "%F %a %I:%M:%S %p",
        "Use up to 128 bytes of strftime text. Include `%S` or `%T` for seconds, `%a` for the weekday.",
        "strftime 格式，最多 128 字节。`%S` 或 `%T` 显示秒钟，`%a` 显示星期。"),
    "modules.calendar.weekStart": ("enum", "sunday",
        "Start the calendar on `monday` (default) or `sunday`. Hide `calendar` in `layout.hidden` to use it only through the clock or CLI.",
        "日历每周从 `monday`（默认）或 `sunday` 开始。将 `calendar` 放进 `layout.hidden` 可只通过时钟或命令打开日历。"),
    "outputs.<name>.enable": ("bool", False,
        "Hide all SES surfaces on this output with `false`. To hide only the bar, use `outputs.<name>.layout.enable`.",
        "设为 `false` 时关闭这块屏幕上的全部 SES 界面。只关顶栏请用 `outputs.<name>.layout.enable`。"),
}

V2_NOTES = {
    "layout.left": ("Arrange the left group. The window title shrinks when space is tight.",
                    "指定左侧组件顺序。空间不足时会缩短窗口标题。"),
    "layout.center": ("Center one or more items. Use `[]` to leave the middle empty.",
                      "一项或多项居中排列。写 `[]` 留空。"),
    "layout.right": ("Arrange the right group. Use `[]` to keep it empty even with audio enabled.",
                     "指定右侧组件顺序。写 `[]` 留空，即使开启音量模块也不会自动加回。"),
    "modules.control-center.enable": ("Open the controls listed in `layout.control-center`.",
                                      "打开 `layout.control-center` 中列出的控件。"),
    "modules.wallpaper.enable": ("Let SES draw the background. Use `ses wallpaper set IMAGE` to change it.",
                                 "由 SES 绘制背景。用 `ses wallpaper set IMAGE` 换图。"),
    "modules.wallpaper.mode": (
        "Crop to cover (`fill`), fit the whole picture (`fit`), center it (`center`), repeat it (`tile`) or show only the color (`solid`). Defaults to `fill` unless you specify only a color.",
        "`fill` 裁切铺满、`fit` 显示全图、`center` 居中、`tile` 平铺、`solid` 只显示底色。默认 `fill`，只写颜色时默认 `solid`。"),
    "modules.wallpaper.color": (
        "With `mode = \"fill\"` and no `image`, show this color until you choose a picture. A color alone selects a solid background.",
        "指定 `mode = \"fill\"` 并省略 `image`，选图前显示此底色。只写颜色会固定为纯色。"),
    "modules.osd.output": (
        "Use `active`, `all` or an exact monitor name. Explicitly enabling OSD for one monitor targets it unless you also set its `output`.",
        "可选 `active`、`all` 或完整显示器名。在某块屏幕上显式开启 OSD 时，若未另填 `output`，默认指向该屏。"),
}


def public_fields(schema, lang):
    for key, (kind, value, *notes) in EXTRA.items():
        yield key, kind, value, notes[lang]
    for path, kind in schema:
        if (group(path) in ("controlCenter", "outputs", "extensions", "legacy")
                or path in ("modules.display", "modules.keyboard", "theme.radius", "wallpaper.enable")):
            continue
        key = public_key(path)
        if key in V2_NOTES:
            note = V2_NOTES[key][lang]
        else:
            note = description(path, kind, lang)
            # Module descriptions can refer to another option by its v1 name.
            note = re.sub(r"`([\w-]+\.[\w.-]+)`",
                          lambda m: f"`{public_key(m[1])}`" if m[1] in NOTES else m[0], note)
        value = True if path.startswith("modules.") else NOTES[path][0]
        yield key, TYPES[kind], value, note


def omitted(key, lang):
    if key.startswith("authentication."):
        return literal(EXTRA[key][1])
    # The standard desktop deliberately sets flags and lists. Their absence
    # means inference, even when the standard desktop supplies a fixed value.
    if key in ("version", "layout.left", "layout.center", "layout.right", "layout.control-center"):
        return ("automatic", "自动")[lang]
    if key.startswith("modules.") and key.endswith(".enable"):
        return ("inferred", "推导")[lang]
    if key in ("theme.mediaCover", "modules.wallpaper.image"):
        return ("unset", "未设置")[lang]
    if key == "outputs.<name>.enable":
        return "true"
    if key == "modules.calendar.weekStart":
        return '"monday"'
    if key == "layout.hidden":
        return "[]"
    source = V1_DEFAULTS if key.startswith("theme.palette.") else DEFAULTS
    for part in key.split("."):
        source = source[part]
    return literal(source)


def current_reference(schema, lang):
    lines = [
        ("Start a new file with `version = 2`. Only modules that you enable, configure or place in a layout run. "
         "An explicit `enable = false` wins. See [upgrading](README.md#upgrade-an-existing-file) for older files.",
         "新文件开头写 `version = 2`。只启用手动开启、设置参数或放进布局的模块。显式 `enable = false` 优先。"
         "旧文件请看[升级方法](README.zh-CN.md#升级旧配置)。")[lang], "",
        ("## Version 2 fields", "## 新版字段")[lang], "",
        ("The examples show individual values. For the complete desktop used when no file exists, run `ses config defaults`. "
         "The [minimal example](../../examples/configs/minimal.toml) is a shorter starting point.",
         "表中给出各字段的示例值。用 `ses config defaults` 查看无配置文件时使用的标准桌面。"
         "想从简开始可以用[精简配置](../../examples/configs/minimal.toml)。")[lang], "",
        ("Keep **Session** fields outside `outputs`. You can also set **Screen** fields under `outputs.\"DP-1\"`. "
         "Use the exact name from `ses stats`. Tables inherit omitted fields. Lists replace the whole inherited list.",
         "**会话**字段只能在全局设置。**分屏**字段也能写在 `outputs.\"DP-1\"` 下。"
         "显示器名称以 `ses stats` 为准。表逐项继承，列表整体替换。")[lang], "",
        ("The following TOML and [Home Manager settings](../integration/nix.md) match.",
         "下面的 TOML 与 [Home Manager 设置](../integration/nix.zh-CN.md)等价。")[lang], "",
        *mapping_example(), "",
    ]
    groups = [
        ("Layout and screens", "布局与显示器", ("version", "layout.", "outputs."),
         "Use each module at most once across `left`, `center` and `right`. Omit a list for automatic placement or set `[]` to keep it empty. "
         "OSD and wallpapers do not have bar buttons. The panel cannot contain itself, workspaces or the window title. "
         "`iconOnly` accepts " + entries(module_list("PERCENTAGES"), lang) + ".",
         "同一个组件在 `left`、`center`、`right` 中总共只能出现一次。省略列表允许自动放置，写 `[]` 留空。"
         "OSD 和壁纸没有顶栏按钮。控制中心不能放入自身、工作区或窗口标题。"
         "`iconOnly` 支持 " + entries(module_list("PERCENTAGES"), lang) + "。"),
        ("Modules and services", "模块与服务", ("modules.", "services.", "compositor."),
         "Clipboard, tray and notifications each use one service per session. Disabling an entry on one screen does not disable the global service. "
         "A screen cannot override an explicit global ban on these services. Use `layout.hidden` to [hide a button](cookbook.md#hide-a-button-or-stop-a-service).",
         "剪贴板、托盘和通知在整个会话中各运行一份。单独关闭某块屏幕上的入口不会停止全局服务。"
         "如果全局显式禁用这些服务，单屏无法重新开启。只想[隐藏按钮](cookbook.zh-CN.md#隐藏按钮或停用服务)可用 `layout.hidden`。"),
        ("Lock and login appearance", "锁屏和登录外观", ("authentication.",),
         "These settings style [authentication screens](../integration/authentication.md). The system greeter has its own copy. They never enable a login service.",
         "这些选项控制[认证界面](../integration/authentication.zh-CN.md)的外观。系统登录页使用自己的配置。设置外观不会启用登录服务。"),
        ("Fonts and colors", "字体与颜色", ("theme.",),
         "Choose a preset, then set individual `theme.palette` colors. Legacy flat colors such as `theme.accent` override both. "
         "Color defaults show the `ses` preset. Low contrast produces a warning. Invalid `#RRGGBB` syntax is an error. The compatibility field `theme.radius` accepts only 0.",
         "先选预设，再用 `theme.palette` 单独改色。旧的扁平字段如 `theme.accent` 优先于前两者。"
         "表中的默认颜色来自 `ses` 预设。对比度低时会提示，颜色格式不符合 `#RRGGBB` 才会报错。`theme.radius` 只为兼容保留，仅接受 0。"),
    ]
    fields = sorted(public_fields(schema, lang), key=lambda row: (row[0] != "version", row[0]))
    for en, zh, prefixes, english, chinese in groups:
        lines += ["### " + (en, zh)[lang], "", (english, chinese)[lang], "",
                  ("| Field | Scope | Type | When omitted | Example | Usage |",
                   "| 字段 | 作用域 | 类型 | 省略时 | 示例 | 说明 |")[lang],
                  "|---|---|---|---|---|---|"]
        for key, kind, value, notes in fields:
            if not key.startswith(prefixes):
                continue
            if key.startswith("outputs.") or per_screen(key):
                scope = ("Screen", "分屏")[lang]
            else:
                scope = ("Session", "会话")[lang]
            lines.append(f"| **`{key}`** | {scope} | `{kind}` | `{omitted(key, lang)}` | "
                         f"`{literal(value)}` | {notes} |")
        lines.append("")
    return lines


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
    lines = intro[:4] + current_reference(schema, lang)
    lines += [("## Version 1 reference", "## 旧版字段参考")[lang], "", *intro[4:], ""]
    titles = {key: key for key in headings}
    titles["legacy"] = ("Legacy colors", "旧版颜色字段")[lang]
    titles["extensions"] = ("Development settings", "开发选项")[lang]
    lines.append(" · ".join(
        f"[{name}](#{name.lower().replace('.', '').replace(' ', '-')})" for name in titles.values()
    ))
    for key, notes in headings.items():
        lines += [
            "", f"### {titles[key]}", "", notes[lang], "",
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
    current = [key for key, *_ in public_fields(schema, 0)]
    if len(current) != len(set(current)):
        raise ValueError("duplicate version 2 key")
    for lang in (0, 1):
        rows = re.findall(r"^\| \*\*`([^`]+)`\*\* \|", index(schema, lang), re.M)
        if sorted(rows) != sorted(current):
            raise ValueError("missing version 2 field in generated tables")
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
            elif path.startswith("outputs."):
                # The scope column replaces one row per monitor override.
                key = public_key(path).removeprefix("outputs.<name>.")
                if not per_screen(key) or f"**`{key}`**" not in reference:
                    raise SystemExit(f"{guide.name}: missing per-screen entry for {key}")
            elif (path.split(".")[-1] not in terms and public_key(path) not in reference
                  and not path.startswith("controlCenter.") and path not in ("modules.display", "modules.keyboard")):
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
    if (theme["preset"], theme["colors"]) != (DEFAULTS["theme"]["preset"], V1_DEFAULTS["theme"]["palette"]):
        raise SystemExit("default theme differs from the original SES palette")
    run(LEGACY, LEGACY.relative_to(ROOT))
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
        for key, _, value, _ in public_fields(schema, 0):
            field = key.replace("<name>", '"DP-1"')
            declaration = f"{field} = {literal(value)}\n"
            file.write_text(("" if key == "version" else "version = 2\n") + declaration)
            run(file, key)
            if key.startswith("outputs."):
                continue
            # Probe forbidden overrides too, so a silently ignored privacy
            # setting cannot make the documented scope appear to work.
            file.write_text('version = 2\noutputs."DP-1".' + declaration)
            run(file, f"outputs.DP-1.{key}", per_screen(key))
            checked += 1
        # Run the manual examples in their own configuration directory.
        snippets_dir = folder / "snippets"
        snippets_dir.mkdir()
        # The wallpaper walkthrough asks the reader to supply this image.
        wallpaper = ROOT / "assets/screenshots/clock.png"
        file = snippets_dir / "config.toml"
        for location, body in blocks:
            if tomllib.loads(body).get("version") != 2:
                raise SystemExit(f"{location}: user examples must declare version = 2")
            file.write_text(body.replace('"/mnt/pictures/mountains.png"', literal(str(wallpaper))))
            run(file, location)
    print(f"SES checked {len(examples)} files, {len(blocks)} TOML blocks, "
          f"{len(schema)} legacy fields and {checked} boundary, option and scope cases.")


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
    current = list(public_fields(schema, 0))
    print(f"Verified {len(current)} v2 and {len(schema)} legacy fields in each language.")
    if args.binary:
        check_binary(args.binary, schema, examples, blocks)


if __name__ == "__main__":
    main()
