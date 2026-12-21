//! Decode only the displayed properties. Never materialize an unbounded tree
//! of variants, tooltip images, menu icons, or an application's theme paths.
use super::{Address, Api, Bus, Feedback, Result};
use crate::backend::{Artwork, TrayEntry, TrayItem, label, native::bus::PROPS};
use dbus::arg::{ArgType, Iter, ReadAll, TypeMismatchError, Variant};
use std::{collections::BTreeSet, sync::Arc, time::Duration};
use tiny_skia::Pixmap;

pub(super) const MENU: &str = "com.canonical.dbusmenu";
pub(super) const TIMEOUT: Duration = Duration::from_secs(2);
const ROW_LIMIT: usize = 128;
const PROPERTIES: [&str; 7] = [
    "label",
    "enabled",
    "visible",
    "type",
    "children-display",
    "toggle-type",
    "toggle-state",
];

// Iter::next advances over a value without constructing a dynamic RefArg.
fn properties<'a>(args: &mut Iter<'a>, mut visit: impl FnMut(&'a str, Iter<'a>)) -> Option<()> {
    let mut fields = args.recurse(ArgType::Array)?;
    if args.signature() != "a{sv}" {
        return None;
    }
    Iter::next(args);
    for _ in 0..128 {
        if fields.arg_type() == ArgType::Invalid {
            return Some(());
        }
        let mut field = fields.recurse(ArgType::DictEntry)?;
        let name = field.read::<&str>().ok()?;
        visit(name, field.recurse(ArgType::Variant)?);
        Iter::next(&mut fields);
    }
    None
}

fn theme_name(name: &str) -> String {
    if name.len() > 128
        || name.starts_with('.')
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-' | b'+'))
    {
        String::new()
    } else {
        name.to_owned()
    }
}

#[derive(Clone, Copy)]
struct Icon<'a> {
    width: u32,
    height: u32,
    bytes: &'a [u8],
}

impl<'a> Icon<'a> {
    fn pick(mut value: Iter<'a>) -> Option<Self> {
        let mut list = value.recurse(ArgType::Array)?;
        if value.signature() != "a(iiay)" {
            return None;
        }
        let mut best = None;
        let mut score = u32::MAX;
        for _ in 0..16 {
            let Some((w, h, bytes)) = list.get::<(i32, i32, &[u8])>() else {
                break;
            };
            if (1..=256).contains(&w)
                && (1..=256).contains(&h)
                && bytes.len() == (w * h * 4) as usize
            {
                let edge = w.max(h) as u32;
                let cost = if edge >= 32 { edge - 32 } else { 256 - edge };
                if cost < score {
                    best = Some(Self {
                        width: w as u32,
                        height: h as u32,
                        bytes,
                    });
                    score = cost;
                }
            }
            if !Iter::next(&mut list) {
                break;
            }
        }
        best
    }

    // Network-order ARGB32 to tiny-skia's premultiplied RGBA. Retain at most
    // one 64x64 thumbnail per item, independent of all advertised resolutions.
    fn decode(self) -> Option<Artwork> {
        let extent = self.width.max(self.height).max(64);
        let width = (self.width * 64 / extent).max(1);
        let height = (self.height * 64 / extent).max(1);
        let mut pixmap = Pixmap::new(width, height)?;
        for (i, pixel) in pixmap
            .data_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
        {
            let x = (i as u32 % width) * self.width / width;
            let y = (i as u32 / width) * self.height / height;
            let from = ((y * self.width + x) * 4) as usize;
            let [a, r, g, b] = self.bytes[from..from + 4] else {
                return None;
            };
            let premultiply = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
            pixel.copy_from_slice(&[premultiply(r), premultiply(g), premultiply(b), a]);
        }
        Some(Artwork(Arc::new(pixmap)))
    }
}

pub(super) struct Item {
    pub display: TrayItem,
    pub menu: Option<String>,
    pub passive: bool,
}

impl Item {
    pub(super) fn parse(args: &mut Iter<'_>) -> Option<Self> {
        let (mut title, mut id, mut tooltip, mut status) = ("", "", "", "");
        let (mut name, mut attention_name) = ("", "");
        let (mut icon, mut attention_icon) = (None, None);
        let mut menu = None;
        let mut is_menu = false;
        properties(args, |key, mut value| match key {
            "Title" => title = value.get().unwrap_or_default(),
            "Id" => id = value.get().unwrap_or_default(),
            "Status" => status = value.get().unwrap_or_default(),
            "IconName" => name = value.get().unwrap_or_default(),
            "AttentionIconName" => attention_name = value.get().unwrap_or_default(),
            "IconPixmap" => icon = Icon::pick(value),
            "AttentionIconPixmap" => attention_icon = Icon::pick(value),
            "ToolTip" => {
                if let Some(mut tip) = value.recurse(ArgType::Struct)
                    && Iter::next(&mut tip)
                    && Iter::next(&mut tip)
                {
                    tooltip = tip.get().unwrap_or_default();
                }
            }
            "ItemIsMenu" => is_menu = value.get().unwrap_or(false),
            "Menu" => {
                menu = value
                    .get::<dbus::Path<'static>>()
                    .filter(|p| p.len() <= 512 && !matches!(&**p, "/" | "/NO_DBUSMENU"))
                    .map(|p| p.to_string())
            }
            _ => {}
        })?;
        if args.arg_type() != ArgType::Invalid {
            return None;
        }
        let attention = status == "NeedsAttention";
        let icon_name = theme_name(if attention && !attention_name.is_empty() {
            attention_name
        } else {
            name
        });
        let icon = if attention {
            attention_icon.or(icon)
        } else {
            icon
        }
        .and_then(Icon::decode);
        let title = [title, tooltip, id, &icon_name]
            .into_iter()
            .map(label)
            .find(|s| !s.is_empty());
        if title.is_none() && icon.is_none() && status.is_empty() && menu.is_none() {
            return None;
        }
        Some(Self {
            display: TrayItem {
                title: title.unwrap_or_else(|| "应用".into()),
                icon_name,
                icon,
                attention,
                is_menu,
            },
            menu,
            passive: status == "Passive",
        })
    }
}

struct ItemReply(Option<Item>);
impl ReadAll for ItemReply {
    fn read(args: &mut Iter<'_>) -> std::result::Result<Self, TypeMismatchError> {
        Ok(Self(Item::parse(args)))
    }
}

pub(super) async fn read(bus: &Bus, endpoint: &Address) -> Result<(Api, Item)> {
    for api in [endpoint.api, endpoint.api.other()] {
        let response = bus
            .call_timeout::<ItemReply>(
                &endpoint.owner,
                &endpoint.path,
                PROPS,
                "GetAll",
                (api.item(),),
                TIMEOUT,
            )
            .await;
        match response {
            Ok(ItemReply(Some(item))) => return Ok((api, item)),
            Err(error @ (Feedback::Timeout | Feedback::Denied)) => return Err(error),
            _ => {}
        }
    }
    Err(Feedback::Failed)
}

pub(super) struct Layout {
    pub parent: i32,
    pub rows: Vec<(i32, TrayEntry)>,
}

fn mnemonic(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars().take(512).peekable();
    while let Some(c) = chars.next() {
        if c != '_' || chars.next_if_eq(&'_').is_some() {
            out.push(c);
        }
    }
    label(&out)
}

fn row(mut node: Iter<'_>) -> Option<(i32, Option<TrayEntry>)> {
    let id = node.read::<i32>().ok()?;
    let mut entry = TrayEntry {
        enabled: true,
        ..Default::default()
    };
    let mut visible = true;
    let mut toggle = false;
    let mut state = None;
    properties(&mut node, |name, mut value| match name {
        "label" => entry.label = mnemonic(value.get().unwrap_or_default()),
        "visible" => visible = value.get().unwrap_or(false),
        "enabled" => entry.enabled = value.get().unwrap_or(false),
        "type" => entry.separator = value.get::<&str>() == Some("separator"),
        "children-display" => entry.submenu = value.get::<&str>() == Some("submenu"),
        "toggle-type" => toggle = matches!(value.get::<&str>(), Some("checkmark" | "radio")),
        "toggle-state" => state = value.get::<i32>(),
        _ => {}
    })?;
    let mut children = node.recurse(ArgType::Array)?;
    entry.submenu |= children.arg_type() == ArgType::Variant;
    if toggle && let Some(value @ (0 | 1)) = state {
        entry.checked = Some(value == 1);
    }
    if entry.separator {
        entry.enabled = false;
        entry.submenu = false;
        entry.checked = None;
    } else if entry.label.is_empty() {
        // Do not offer an unlabeled action that a user cannot identify.
        visible = false;
    }
    Some((id, visible.then_some(entry)))
}

impl Layout {
    pub(super) fn parse(args: &mut Iter<'_>) -> Option<Self> {
        let _revision = args.read::<u32>().ok()?;
        let mut root = args.recurse(ArgType::Struct)?;
        if args.signature() != "(ia{sv}av)" || Iter::next(args) {
            return None;
        }
        let parent = root.read::<i32>().ok()?;
        Iter::next(&mut root);
        let mut children = root.recurse(ArgType::Array)?;
        let mut rows = Vec::new();
        let mut seen = BTreeSet::from([parent]);
        for _ in 0..ROW_LIMIT {
            if children.arg_type() == ArgType::Invalid {
                break;
            }
            let mut value = children.recurse(ArgType::Variant)?;
            let node = value.recurse(ArgType::Struct)?;
            if value.signature() != "(ia{sv}av)" {
                return None;
            }
            let (id, entry) = row(node)?;
            if !seen.insert(id) {
                return None;
            }
            if let Some(entry) = entry {
                rows.push((id, entry));
            }
            Iter::next(&mut children);
        }
        Some(Self { parent, rows })
    }
}

struct LayoutReply(Option<Layout>);
impl ReadAll for LayoutReply {
    fn read(args: &mut Iter<'_>) -> std::result::Result<Self, TypeMismatchError> {
        Ok(Self(Layout::parse(args)))
    }
}

pub(super) async fn layout(
    bus: &Bus,
    owner: &str,
    path: &str,
    parent: i32,
    showing: bool,
) -> Result<Layout> {
    if showing {
        // Some otherwise usable implementations omit AboutToShow.
        let _: Result<(bool,)> = bus
            .call_timeout(owner, path, MENU, "AboutToShow", (parent,), TIMEOUT)
            .await;
    }
    let LayoutReply(result) = bus
        .call_timeout(
            owner,
            path,
            MENU,
            "GetLayout",
            (parent, 1i32, PROPERTIES.to_vec()),
            TIMEOUT,
        )
        .await?;
    result
        .filter(|layout| layout.parent == parent)
        .ok_or(Feedback::Stale)
}

pub(super) async fn click(bus: &Bus, owner: &str, path: &str, id: i32) -> Result<()> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u32;
    bus.call_timeout(
        owner,
        path,
        MENU,
        "Event",
        (id, "clicked", Variant(0i32), stamp),
        TIMEOUT,
    )
    .await
}
