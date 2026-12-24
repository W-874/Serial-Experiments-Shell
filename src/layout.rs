//! Work exclusively in logical pixels. Every output gets its own measurement.
use crate::config::{Bar, Config, Module, Module::*};
use std::collections::BTreeSet;

pub(crate) const TRAY_CELL: i32 = 28;
const TRAY_GAP: i32 = 8;
const STATUS_CELL: i32 = 35;
pub(crate) const INDICATOR_ICON: i32 = 15;
pub(crate) const INDICATOR_GAP: i32 = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn contains(self, x: f64, y: f64) -> bool {
        x >= self.x as f64
            && x < (self.x + self.w) as f64
            && y >= self.y as f64
            && y < (self.y + self.h) as f64
    }
    pub fn cx(self) -> i32 {
        self.x + self.w / 2
    }
    pub fn cy(self) -> i32 {
        self.y + self.h / 2
    }
    pub fn translate(self, x: i32, y: i32) -> Self {
        Self {
            x: self.x + x,
            y: self.y + y,
            ..self
        }
    }
    pub fn intersect(self, other: Self) -> Option<Self> {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let w = (self.x + self.w).min(other.x + other.w) - x;
        let h = (self.y + self.h).min(other.y + other.h) - y;
        (w > 0 && h > 0).then_some(Self::new(x, y, w, h))
    }
    pub fn union(self, other: Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Self::new(
            x,
            y,
            (self.x + self.w).max(other.x + other.w) - x,
            (self.y + self.h).max(other.y + other.h) - y,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub module: Module,
    pub rect: Rect,
    pub value: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Collection {
    pub automatic: Vec<Module>,
    pub pinned: Vec<Module>,
}
impl Collection {
    pub fn is_empty(&self) -> bool {
        self.pinned.is_empty() && self.automatic.is_empty()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub height: i32,
    pub slots: Vec<Slot>,
    pub collection: Collection,
    pub tray_visible: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Capabilities {
    pub clock_width: i32,
    pub title_width: Option<i32>,
    pub media_width: Option<i32>,
    pub workspaces: usize,
    pub tray_items: usize,
    /// Indexed by Module. None means the icon has no accompanying text.
    pub percentages: [Option<u8>; Module::ALL.len()],
    // An offline radio is still an available capability.
    pub unavailable: BTreeSet<Module>,
}
impl Capabilities {
    pub fn allows(&self, cfg: &Config, m: Module) -> bool {
        cfg.local(m)
            && !self.unavailable.contains(&m)
            && (m != Workspaces || self.workspaces > 0)
            && (m != Tray || self.tray_items > 0)
    }
}

fn collect(cfg: &Config, caps: &Capabilities, visible: &[Slot]) -> Collection {
    let c = &cfg.control_center;
    let mut result = Collection::default();
    if !caps.allows(cfg, Controls) {
        return result;
    }
    let mut seen = BTreeSet::new();
    let mut eligible = |m: &Module| {
        m.collectable() && caps.allows(cfg, *m) && !c.exclude.contains(m) && seen.insert(*m)
    };
    for &m in &c.pinned {
        if eligible(&m) && !(m == Tray && visible.iter().any(|s| s.module == Tray)) {
            result.pinned.push(m);
        }
    }
    if c.auto_collect {
        for &m in c.order.iter().chain(Module::COLLECT) {
            if eligible(&m) && !visible.iter().any(|s| s.module == m) {
                result.automatic.push(m);
            }
        }
    }
    result
}

pub(crate) fn status_width(percent: Option<u8>) -> i32 {
    let digits = match percent {
        None => return STATUS_CELL,
        Some(0..=9) => 1,
        Some(10..=99) => 2,
        Some(_) => 3,
    };
    // Seven pixels of padding on each side and one 8px column per
    // character at 12px, including the '%' sign. Keep equal-length
    // labels stable across icon, mute and charging state changes.
    2 * 7 + INDICATOR_ICON + INDICATOR_GAP + 8 * (digits + 1)
}

fn right_slots(
    bar: &Bar,
    cfg: &Config,
    caps: &Capabilities,
    total: i32,
    limit: i32,
    controls: bool,
) -> Vec<Slot> {
    if !bar.enable {
        return vec![];
    }
    let mut right = bar
        .right
        .iter()
        .copied()
        .filter(|&m| (m != Controls || controls) && caps.allows(cfg, m))
        .map(|module| {
            let value = caps.percentages[module as usize].filter(|_| {
                Module::PERCENTAGES.contains(&module) && !bar.icon_only.contains(&module)
            });
            let width = if module == Tray {
                let count = caps.tray_items.min(cfg.tray.max_items)
                    + usize::from(caps.tray_items > cfg.tray.max_items);
                TRAY_CELL * count as i32
            } else {
                status_width(value)
            };
            Slot {
                module,
                rect: Rect::new(0, 0, width, bar.height as i32),
                value: value.is_some(),
            }
        })
        .collect::<Vec<_>>();
    let mut need = right.iter().map(|slot| slot.rect.w).sum::<i32>();
    // Shrink values before dropping entire actions. Keep connection and panel
    // navigation reachable for as long as the physical space permits.
    for slot in right.iter_mut().filter(|s| s.value) {
        if need <= limit {
            break;
        }
        need -= slot.rect.w - STATUS_CELL;
        slot.rect.w = STATUS_CELL;
        slot.value = false;
    }
    // Preserve whole tray cells. The last remaining cell becomes overflow.
    if need > limit
        && let Some(tray) = right.iter_mut().find(|s| s.module == Tray)
    {
        let cells = ((need - limit + TRAY_CELL - 1) / TRAY_CELL).min(tray.rect.w / TRAY_CELL - 1);
        need -= cells * TRAY_CELL;
        tray.rect.w -= cells * TRAY_CELL;
    }
    for m in [
        Nearby, Mic, Night, Display, Keyboard, Lock, Tray, Clipboard, Bluetooth, Brightness,
        Battery, Power, Audio, Network, Controls,
    ] {
        if need <= limit {
            break;
        }
        if let Some(i) = right.iter().position(|s| s.module == m) {
            need -= right.remove(i).rect.w;
        }
    }
    // Use spare space at tray boundaries only. A gap never displaces a
    // value, folds a tray item or becomes part of either adjacent target.
    let boundaries = right
        .windows(2)
        .filter(|pair| pair[0].module == Tray || pair[1].module == Tray)
        .count() as i32;
    let gap = ((limit - need) / boundaries.max(1)).min(TRAY_GAP);
    let mut x = total - need - gap * boundaries;
    let mut previous = None;
    for slot in &mut right {
        if previous == Some(Tray) || (previous.is_some() && slot.module == Tray) {
            x += gap;
        }
        slot.rect.x = x;
        x += slot.rect.w;
        previous = Some(slot.module);
    }
    right
}

impl Layout {
    pub fn measure(cfg: &Config, caps: &Capabilities, output: &str, total: i32) -> Self {
        let cfg = cfg.screen(output);
        let bar = cfg.bar_for(output);
        if cfg.resolved.declarative
            || bar
                .left
                .iter()
                .any(|m| !matches!(m, Launcher | Title | Workspaces))
            || bar.center.iter().any(|m| *m != Clock)
            || bar.right.iter().any(|m| !m.collectable() && *m != Controls)
        {
            return Self::flexible(cfg, caps, &bar, total.max(0));
        }
        let total = total.max(0);
        let height = if bar.enable { bar.height as i32 } else { 0 };
        let clock = bar.enable && bar.center.contains(&Clock) && caps.allows(cfg, Clock);
        let center_width = if clock { 64.min(total) } else { 0 };
        let left_limit = if clock {
            (total - center_width) / 2
        } else {
            // Without a center group the title may use any remaining space.
            // Measure controls first so variable text cannot displace them.
            let reserved = bar
                .left
                .iter()
                .filter(|&&m| caps.allows(cfg, m))
                .map(|m| match m {
                    Launcher => 37,
                    Workspaces => 32,
                    _ => 0,
                })
                .sum::<i32>()
                .min(total);
            let right = right_slots(&bar, cfg, caps, total, total - reserved, true);
            right.first().map_or(total, |s| s.rect.x)
        };
        let mut slots = Vec::new();
        let mut x = 0;
        if bar.enable {
            let mut remaining = left_limit;
            let mut left = Vec::new();
            for &m in &bar.left {
                if caps.allows(cfg, m) {
                    let w = match m {
                        Launcher if remaining >= 37 => 37,
                        Workspaces => {
                            (caps.workspaces.min(1024) as i32 * 32).min(remaining / 32 * 32)
                        }
                        _ => 0,
                    };
                    remaining -= w;
                    left.push((m, w));
                }
            }
            for (module, mut w) in left {
                if module == Title {
                    w = remaining;
                }
                if w > 0 {
                    slots.push(Slot {
                        module,
                        rect: Rect::new(x, 0, w, height),
                        value: false,
                    });
                    x += w;
                }
            }
            if clock {
                slots.push(Slot {
                    module: Clock,
                    rect: Rect::new(left_limit, 0, center_width, height),
                    value: false,
                });
            }
        }
        let right_limit = if clock { left_limit } else { total - x };
        let mut right = right_slots(&bar, cfg, caps, total, right_limit, false);
        let mut collection = collect(cfg, caps, &right);
        if !collection.is_empty() && bar.right.contains(&Controls) {
            right = right_slots(&bar, cfg, caps, total, right_limit, true);
            collection = collect(cfg, caps, &right);
        }
        let cells = right
            .iter()
            .find(|s| s.module == Tray)
            .map_or(0, |s| (s.rect.w / TRAY_CELL) as usize);
        let tray_visible = cells
            .saturating_sub(usize::from(caps.tray_items > cells))
            .min(cfg.tray.max_items);
        slots.extend(right);
        Self {
            height,
            slots,
            collection,
            tray_visible,
        }
    }
    // Allocate in logical pixels. Prefer absolute centering, shifting the
    // center only after flexible text, tray cells and percentages yield.
    fn flexible(cfg: &Config, caps: &Capabilities, bar: &Bar, total: i32) -> Self {
        let mut collection = Collection::default();
        if cfg.local(Controls) {
            for &m in &cfg.control_center.pinned {
                if caps.allows(cfg, m) {
                    collection.pinned.push(m);
                }
            }
        }
        if !bar.enable || total == 0 {
            return Self {
                collection,
                ..Default::default()
            };
        }
        let h = bar.height as i32;
        let mut slots = Vec::new();
        let mut regions = Vec::new();
        for (region, list) in [&bar.left, &bar.center, &bar.right].iter().enumerate() {
            for &module in *list {
                if !caps.allows(cfg, module) {
                    continue;
                }
                let percent = caps.percentages[module as usize].filter(|_| {
                    Module::PERCENTAGES.contains(&module) && !bar.icon_only.contains(&module)
                });
                let width = match module {
                    Title => caps
                        .title_width
                        .unwrap_or(480)
                        .clamp(48, (total / 3).clamp(48, 480)),
                    Media => caps
                        .media_width
                        .map_or(STATUS_CELL, |w| w.clamp(70, (total / 6).clamp(70, 220))),
                    Controls if collection.is_empty() => 0,
                    Clock => caps.clock_width.max(64),
                    Workspaces => 32 * caps.workspaces.min(32) as i32,
                    Launcher => 37,
                    Tray => {
                        TRAY_CELL
                            * (caps.tray_items.min(cfg.tray.max_items)
                                + usize::from(caps.tray_items > cfg.tray.max_items))
                                as i32
                    }
                    _ => status_width(percent),
                };
                slots.push(Slot {
                    module,
                    rect: Rect::new(0, 0, width, h),
                    value: percent.is_some(),
                });
                regions.push(region);
            }
        }
        // Short labels should not reserve the maximum label width. Where
        // possible, condense longer labels before shifting the center group.
        let mut widths = [0; 3];
        for (s, &i) in slots.iter().zip(&regions) {
            widths[i] += s.rect.w;
        }
        let mut excess = widths.iter().sum::<i32>() - total;
        for (module, min) in [(Title, 48), (Media, STATUS_CELL)] {
            if let Some((s, &region)) = slots
                .iter_mut()
                .zip(&regions)
                .find(|(s, _)| s.module == module)
            {
                let drift = if region != 1 && widths[1] > 0 {
                    widths[region] - (total - widths[1]) / 2
                } else {
                    0
                };
                let mut diff = excess.max(drift).max(0).min(s.rect.w - min);
                if module == Media && s.rect.w - diff < 70 {
                    diff = s.rect.w - STATUS_CELL;
                }
                s.rect.w -= diff;
                widths[region] -= diff;
                excess -= diff;
            }
        }
        for s in slots.iter_mut().filter(|s| s.value) {
            if excess <= 0 {
                break;
            }
            excess -= s.rect.w - STATUS_CELL;
            s.rect.w = STATUS_CELL;
            s.value = false;
        }
        for (m, min, unit) in [
            (Tray, TRAY_CELL, TRAY_CELL),
            (Workspaces, 32, 32),
            (Clock, 64, 1),
        ] {
            if excess <= 0 {
                break;
            }
            if let Some(s) = slots.iter_mut().find(|s| s.module == m) {
                let diff = ((excess + unit - 1) / unit * unit).min((s.rect.w - min).max(0));
                s.rect.w -= diff;
                excess -= diff;
            }
        }
        // A hidden control center, or an explicitly empty right group, must
        // stay hidden. Only make room for a button in a configured location.
        let controls = slots.iter().position(|s| s.module == Controls);
        if excess > 0 {
            for module in [
                Title,
                Nearby,
                Night,
                Mic,
                Lock,
                Calendar,
                PowerProfiles,
                Clipboard,
                Media,
                Bluetooth,
                Brightness,
                Battery,
                Notifications,
                Power,
                Network,
                Audio,
                Launcher,
                Workspaces,
                Clock,
                Tray,
                Controls,
            ] {
                if excess <= 0 {
                    break;
                }
                if let Some(s) = slots.iter_mut().find(|s| s.module == module) {
                    excess -= s.rect.w;
                    s.rect.w = 0;
                    if module.control_item()
                        && cfg.control_center.auto_collect
                        && cfg.local(Controls)
                        && !collection.pinned.contains(&module)
                    {
                        collection.automatic.push(module);
                        if let Some(i) = controls
                            && slots[i].rect.w == 0
                        {
                            slots[i].rect.w = STATUS_CELL;
                            excess += STATUS_CELL;
                        }
                    }
                }
            }
        }
        let mut widths = [0; 3];
        for (s, &i) in slots.iter().zip(&regions) {
            widths[i] += s.rect.w;
        }
        let [left, center, right] = widths;
        let mut x = [
            0,
            ((total - center) / 2).clamp(left, (total - right - center).max(left)),
            total - right,
        ];
        for (s, i) in slots.iter_mut().zip(regions) {
            s.rect.x = x[i];
            x[i] += s.rect.w;
        }
        slots.retain(|s| s.rect.w > 0 && s.rect.x >= 0 && s.rect.x + s.rect.w <= total);
        let cells = slots
            .iter()
            .find(|s| s.module == Tray)
            .map_or(0, |s| (s.rect.w / TRAY_CELL) as usize);
        let tray_visible = cells
            .saturating_sub(usize::from(caps.tray_items > cells))
            .min(cfg.tray.max_items);
        Self {
            height: if slots.is_empty() { 0 } else { h },
            slots,
            collection,
            tray_visible,
        }
    }
    pub fn slot(&self, module: Module) -> Option<Rect> {
        self.slots
            .iter()
            .find(|s| s.module == module)
            .map(|s| s.rect)
    }
    pub(crate) fn tray_cell(&self, index: usize) -> Option<Rect> {
        let strip = self.slot(Tray)?;
        let cell = index.min(self.tray_visible) as i32 * TRAY_CELL;
        (cell < strip.w).then(|| Rect::new(strip.x + cell, strip.y, TRAY_CELL, strip.h))
    }
    pub fn panel_rect(&self, module: Module, output_width: i32, size: (i32, i32)) -> Rect {
        let w = size.0.min(output_width);
        let x = if matches!(module, Clock | Calendar | Media)
            && self.slot(module).is_none_or(|r| r.cx() == output_width / 2)
        {
            (output_width - w) / 2
        } else {
            self.slot(module)
                .or_else(|| self.slot(Controls))
                .map_or(output_width - w, |r| {
                    if output_width - r.cx() <= w {
                        output_width - w
                    } else {
                        r.cx() - w / 2
                    }
                })
        };
        Rect::new(x.clamp(0, output_width - w), self.height, w, size.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn measure(cfg: &Config, w: i32) -> Layout {
        let mut caps = Capabilities {
            workspaces: 2,
            ..Default::default()
        };
        for (module, n) in [(Network, 82), (Audio, 64), (Brightness, 80), (Battery, 100)] {
            caps.percentages[module as usize] = Some(n);
        }
        Layout::measure(cfg, &caps, "eDP-1", w)
    }
    #[test]
    fn reference_geometry_and_collection() {
        let l = measure(&Config::default(), 1366);
        assert_eq!(l.height, 26);
        assert_eq!(l.slot(Clock), Some(Rect::new(651, 0, 64, 26)));
        assert_eq!(l.slot(Workspaces), Some(Rect::new(37, 0, 64, 26)));
        assert_eq!(l.slot(Network), Some(Rect::new(1056, 0, 58, 26)));
        assert_eq!(
            l.panel_rect(Clock, 1366, (720, 300)),
            Rect::new(323, 26, 720, 300)
        );
        assert_eq!(
            l.panel_rect(Network, 1366, (360, 224)),
            Rect::new(1006, 26, 360, 224)
        );
        assert_eq!(l.collection.pinned, [Mic, Night, Display, Keyboard, Lock]);
        assert!(l.collection.automatic.is_empty());
        let mut c = Config::parse(include_str!("../fixtures/legacy/example.toml")).unwrap();
        assert_eq!(
            measure(&c, 1366).collection.automatic,
            [Bluetooth, Brightness]
        );
        c.modules.insert(Bluetooth, false);
        c.control_center.pinned.push(Bluetooth);
        assert_eq!(measure(&c, 1366).collection.automatic, [Brightness]);
        assert!(!measure(&c, 1366).collection.pinned.contains(&Bluetooth));
    }
    #[test]
    fn collection_is_per_output_and_deduplicates() {
        let cfg=Config::parse("[outputs.DP-1]\nright=['network','audio','control-center']\n[controlCenter]\norder=['power','brightness']\npinned=['network','network','microphone']\nexclude=['battery']").unwrap();
        let a = measure(&cfg, 1366);
        let b = Layout::measure(&cfg, &Capabilities::default(), "DP-1", 1366);
        assert!(a.slot(Bluetooth).is_some());
        assert_eq!(b.slot(Bluetooth), None);
        assert_eq!(b.collection.pinned, [Network, Mic]);
        assert_eq!(
            &b.collection.automatic[..3],
            &[Power, Brightness, Bluetooth]
        );
        assert!(!b.collection.automatic.contains(&Battery));
        assert_eq!(a, measure(&cfg, 1366));
    }
    #[test]
    fn reserves_control_button_only_when_needed() {
        let mut c = Config::default();
        c.control_center.pinned.clear();
        c.control_center
            .exclude
            .extend([Mic, Night, Display, Keyboard, Lock]);
        assert_eq!(measure(&c, 1366).slot(Controls), None);
        let l = measure(&c, 420);
        assert!(l.slot(Controls).is_some());
        assert_eq!(l.collection.automatic, [Bluetooth, Brightness]);
        c.control_center.auto_collect = false;
        assert_eq!(measure(&c, 420).slot(Controls), None);
        c.bar.enable = false;
        assert!(measure(&c, 420).slots.is_empty());
    }
    #[test]
    fn tray_uses_only_the_available_cells_and_never_duplicates_visible_items() {
        let mut config = Config::parse(
            "[bar]\nleft=[]\ncenter=[]\nright=['tray','power']\n[modules]\ntray=true",
        )
        .unwrap();
        let mut caps = Capabilities::default();
        let at = |cfg: &Config, caps: &Capabilities, w| Layout::measure(cfg, caps, "test", w);
        assert_eq!(at(&config, &caps, 400).slot(Tray), None);
        caps.tray_items = 10;
        for width in 1..=500 {
            let layout = at(&config, &caps, width);
            let cells = ((width - 35).max(0) / TRAY_CELL) as usize;
            let visible = if cells >= 10 {
                10
            } else {
                cells.saturating_sub(1)
            };
            assert_eq!(layout.tray_visible, visible, "width {width}");
            assert_eq!(
                layout.tray_cell(visible).is_some(),
                (1..10).contains(&cells)
            );
            for i in 0..visible {
                assert_eq!(layout.tray_cell(i).unwrap().w, TRAY_CELL);
            }
            if let Some(rect) = layout.slot(Tray) {
                let gap = (width - 35 - rect.w).min(8);
                assert_eq!(rect.x + rect.w + gap, width - 35);
                assert_eq!(rect.w % TRAY_CELL, 0);
            }
        }
        config.tray.max_items = 2;
        let layout = at(&config, &caps, 800);
        assert_eq!(layout.tray_visible, 2);
        assert_eq!(layout.slot(Tray).unwrap().w, 3 * TRAY_CELL);
        assert_eq!(layout.tray_cell(9), layout.tray_cell(2));
        caps.tray_items = 3;
        let capped = at(&config, &caps, 800);
        assert_eq!(capped.tray_visible, 2);
        assert_eq!(capped.tray_cell(2), layout.tray_cell(2));
    }

    #[test]
    fn tray_spacing_yields_to_contents_on_both_sides() {
        let mut cfg = Config::parse(
            "[bar]\nleft=[]\ncenter=[]\nright=['audio','tray','power']\n[modules]\ntray=true",
        )
        .unwrap();
        let mut caps = Capabilities {
            tray_items: 2,
            ..Default::default()
        };
        caps.percentages[Audio as usize] = Some(0);
        let at = |cfg: &Config, w| Layout::measure(cfg, &caps, "test", w);
        let content = 50 + 2 * 28 + 35;
        for extra in 0..=32 {
            let layout = at(&cfg, content + extra);
            assert_eq!(layout.tray_visible, 2);
            let audio = layout.slot(Audio).unwrap();
            assert_eq!(audio.w, 50);
            let tray = layout.slot(Tray).unwrap();
            let gap = (extra / 2).min(8);
            assert_eq!(tray.x - audio.x - audio.w, gap);
            assert_eq!(layout.slot(Power).unwrap().x - tray.x - tray.w, gap);
        }
        cfg.bar.right = vec![Tray];
        assert_eq!(at(&cfg, 100).slot(Tray), Some(Rect::new(44, 0, 56, 26)));
    }

    #[test]
    fn narrow_outputs_remove_only_as_much_text_as_necessary() {
        let cfg = Config::parse(
            "[bar]\nleft=[]\ncenter=[]\nright=['network','audio','brightness','battery']",
        )
        .unwrap();
        let mut limit = 58 + 58 + 58 + 66;
        for (i, module) in Module::PERCENTAGES.into_iter().enumerate() {
            let full = measure(&cfg, limit);
            assert!(full.slots[i].value);
            let compact = measure(&cfg, limit - 1);
            assert_eq!(compact.slots.len(), 4);
            assert_eq!(compact.slot(module).unwrap().w, 35);
            assert!(compact.slots[..=i].iter().all(|s| !s.value));
            assert!(compact.slots[i + 1..].iter().all(|s| s.value));
            limit -= full.slot(module).unwrap().w - 35;
        }
    }

    #[test]
    fn variable_text_yields_before_actions_and_percentages_before_tray() {
        let cfg = Config::parse(
            "version=2\nlayout.left=['window-title','media']\n\
             layout.center=['clock']\nlayout.right=['tray','audio']",
        )
        .unwrap();
        let mut caps = Capabilities {
            title_width: Some(2_000),
            media_width: Some(2_000),
            tray_items: 6,
            ..Default::default()
        };
        caps.percentages[Audio as usize] = Some(50);
        let at = |caps: &Capabilities, w| Layout::measure(&cfg, caps, "A", w);
        for width in [1024, 1280, 1366, 1920] {
            let l = at(&caps, width);
            assert_eq!(l.slot(Clock).unwrap().cx(), width / 2);
            assert_eq!(l.tray_visible, 6);
        }
        let exact = 48 + STATUS_CELL + 64 + 6 * TRAY_CELL + STATUS_CELL;
        let l = at(&caps, exact);
        assert_eq!(l.slot(Title).unwrap().w, 48);
        assert_eq!(l.slot(Media).unwrap().w, STATUS_CELL);
        assert_eq!(l.slot(Audio).unwrap().w, STATUS_CELL);
        assert_eq!(l.tray_visible, 6);
        assert_eq!(at(&caps, exact - 1).tray_visible, 4);
        caps.media_width = None;
        caps.title_width = Some(60);
        let short = at(&caps, 1280);
        assert_eq!(short.slot(Media).unwrap().w, STATUS_CELL);
        assert_eq!(short.slot(Title).unwrap().w, 60);
    }

    #[test]
    fn narrow_groups_never_overlap_or_reinsert_a_hidden_control_center() {
        let caps = Capabilities {
            tray_items: 48,
            workspaces: 20,
            ..Default::default()
        };
        let config = "version=2\nlayout.left=['launcher','workspaces','control-center']\n\
                      layout.center=['clock']\nlayout.right=['audio','network','tray','power']";
        let cfg = Config::parse(config).unwrap();
        for width in 1..=1920 {
            let layout = Layout::measure(&cfg, &caps, "A", width);
            let mut end = 0;
            for slot in layout.slots {
                assert!(slot.rect.x >= end, "overlap at {width}");
                end = slot.rect.x + slot.rect.w;
                assert!(end <= width);
            }
        }
        let narrow = Layout::measure(&cfg, &caps, "A", 180);
        assert!(narrow.slot(Controls).is_some());
        assert!(narrow.collection.automatic.contains(&Power));
        let empty = Config::parse(&format!("{config}\nlayout.control-center=[]")).unwrap();
        let layout = Layout::measure(&empty, &caps, "A", 180);
        assert!(layout.collection.is_empty());
        assert!(layout.slot(Controls).is_none());
        let cfg = Config::parse(
            "version=2\nlayout.left=['launcher','workspaces','audio','network','power','clock','tray']\n\
             layout.right=[]\nlayout.hidden=['control-center']\nmodules.control-center.enable=true"
        ).unwrap();
        assert!(
            Layout::measure(&cfg, &caps, "A", 180)
                .slot(Controls)
                .is_none()
        );
    }

    #[test]
    fn legacy_bar_without_center_reserves_only_real_actions() {
        let cfg =
            Config::parse("[bar]\nleft=['window-title']\ncenter=[]\nright=['power']").unwrap();
        let l = measure(&cfg, 1024);
        assert_eq!(l.slot(Title).unwrap().w, 1024 - STATUS_CELL);
        assert_eq!(l.slot(Power).unwrap().x, 1024 - STATUS_CELL);
    }

    #[test]
    fn no_overlap_or_clock_drift() {
        for w in 1..=1920 {
            let l = measure(&Config::default(), w);
            assert_eq!(l.slot(Clock).unwrap().cx(), w / 2);
            for s in &l.slots {
                assert!(s.rect.x >= 0 && s.rect.x + s.rect.w <= w);
            }
            for pair in l.slots.windows(2) {
                assert!(pair[0].rect.intersect(pair[1].rect).is_none());
            }
        }
    }
}
