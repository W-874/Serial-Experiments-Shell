//! Decode only the displayed properties. Never materialize an unbounded tree
//! of variants, tooltip images, menu icons, or an application's theme paths.
use super::{Address, Api, Bus, Feedback, Result};
use crate::backend::{Artwork, TrayEntry, TrayItem, label, native::bus::PROPS};
use dbus::arg::{ArgType, Iter, ReadAll, TypeMismatchError, Variant};
use std::{collections::BTreeSet, time::Duration};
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
        let mut budget = 8usize << 20;
        for _ in 0..16 {
            let Some((w, h, bytes)) = list.get::<(i32, i32, &[u8])>() else {
                break;
            };
            let Some(left) = budget.checked_sub(bytes.len()) else {
                break;
            };
            budget = left;
            if (1..=1024).contains(&w)
                && (1..=1024).contains(&h)
                && bytes.len() == (w * h * 4) as usize
            {
                let edge = w.max(h) as u32;
                let cost = if edge >= 32 { edge - 32 } else { 1024 - edge };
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
        use std::{
            cell::RefCell,
            collections::VecDeque,
            hash::{BuildHasher, RandomState},
            sync::Weak,
        };
        // Cache thumbnails, never the full untrusted SNI payload.
        type Thumbnails = VecDeque<(u64, Weak<crate::backend::Pixels>)>;
        thread_local! {
            static HASH:RandomState=RandomState::new();
            static CACHE:RefCell<Thumbnails>=const{RefCell::new(VecDeque::new())};
        }
        let key = HASH.with(|h| h.hash_one((self.width, self.height, self.bytes)));
        if let Some(pixel) = CACHE.with_borrow(|c| {
            c.iter()
                .find(|(k, _)| *k == key)
                .and_then(|(_, w)| w.upgrade())
        }) {
            return Some(Artwork(pixel));
        }
        let extent = self.width.max(self.height).max(64);
        let w = (self.width * 64 / extent).max(1);
        let h = (self.height * 64 / extent).max(1);
        let mut pixels = Pixmap::new(w, h)?;
        // Box-filter in premultiplied space. Sampling just the top-left
        // pixel of each block loses fine strokes on 512/1024 px exports.
        for (i, pixel) in pixels
            .data_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
        {
            let (x, y) = (i as u32 % w, i as u32 / w);
            let mut sum = [0u64; 4];
            let mut count = 0;
            for row in y * self.height / h..(y + 1) * self.height / h {
                let base = row * self.width;
                let a = (base + x * self.width / w) as usize * 4;
                let b = (base + (x + 1) * self.width / w) as usize * 4;
                for &[alpha, r, g, b] in self.bytes[a..b].as_chunks::<4>().0 {
                    for (dst, c) in sum.iter_mut().zip([r, g, b, 255]) {
                        *dst += u64::from(c) * u64::from(alpha);
                    }
                    count += 255;
                }
            }
            *pixel = sum.map(|v| ((v + count / 2) / count) as u8);
        }
        let art = Artwork::new(pixels);
        CACHE.with_borrow_mut(|c| {
            c.truncate(63);
            c.push_front((key, std::sync::Arc::downgrade(&art.0)));
        });
        Some(art)
    }
}

pub(super) struct Item {
    pub display: TrayItem,
    pub sources: crate::icons::TraySources,
    pub menu: Option<String>,
    pub passive: bool,
}

impl Item {
    pub(super) fn parse(args: &mut Iter<'_>) -> Option<Self> {
        let (mut title, mut id, mut tooltip, mut status) = ("", "", "", "");
        let (mut name, mut attention_name) = ("", "");
        let (mut icon, mut attention_icon) = (None, None);
        let (mut theme, mut overlay_name, mut overlay) = ("", "", None);
        let mut menu = None;
        let mut is_menu = false;
        properties(args, |key, mut value| match key {
            "Title" => title = value.get().unwrap_or_default(),
            "Id" => id = value.get().unwrap_or_default(),
            "Status" => status = value.get().unwrap_or_default(),
            "IconName" => name = value.get().unwrap_or_default(),
            "AttentionIconName" => attention_name = value.get().unwrap_or_default(),
            "IconThemePath" => theme = value.get().unwrap_or_default(),
            "OverlayIconName" => overlay_name = value.get().unwrap_or_default(),
            "OverlayIconPixmap" => overlay = Icon::pick(value),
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
        let icon_name = crate::icons::tray_name(if attention && !attention_name.is_empty() {
            attention_name
        } else {
            name
        })
        .unwrap_or_default()
        .to_owned();
        let icon = if attention {
            attention_icon.or(icon)
        } else {
            icon
        }
        .and_then(Icon::decode);
        let title = [
            title,
            tooltip,
            id,
            crate::icons::theme_name(&icon_name).unwrap_or_default(),
        ]
        .into_iter()
        .map(label)
        .find(|s| !s.is_empty());
        if title.is_none() && icon.is_none() && status.is_empty() && menu.is_none() {
            return None;
        }
        Some(Self {
            sources: crate::icons::TraySources {
                theme: (theme.len() <= 4096)
                    .then_some(theme)
                    .unwrap_or_default()
                    .to_owned(),
                id: crate::icons::theme_name(id).unwrap_or_default().to_owned(),
                normal: crate::icons::tray_name(name).unwrap_or_default().to_owned(),
                overlay: overlay.and_then(Icon::decode),
                overlay_name: crate::icons::tray_name(overlay_name)
                    .unwrap_or_default()
                    .to_owned(),
            },
            display: TrayItem {
                token: 0,
                has_menu: menu.is_some(),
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
