//! Work exclusively in logical pixels. Every output gets its own measurement.
use crate::config::{Bar, Config, Module, Module::*};
use std::collections::BTreeSet;

pub(crate) const TRAY_CELL: i32 = 28;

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
    pub workspaces: usize,
    pub tray_items: usize,
    // An offline radio is still an available capability.
    pub unavailable: BTreeSet<Module>,
}
impl Capabilities {
    pub fn allows(&self, cfg: &Config, m: Module) -> bool {
        cfg.enabled(m)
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

fn width(m: Module, value: bool) -> i32 {
    match (m, value) {
        (Audio | Brightness | Network, true) => 58,
        (Battery, true) => 66,
        _ => 35,
    }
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
        .collect::<Vec<_>>();
    let mut sizes = right
        .iter()
        .map(|&m| {
            if m == Tray {
                let count = caps.tray_items.min(cfg.tray.max_items)
                    + usize::from(caps.tray_items > cfg.tray.max_items);
                TRAY_CELL * count as i32
            } else {
                width(m, true)
            }
        })
        .collect::<Vec<i32>>();
    let mut need = sizes.iter().sum::<i32>();
    // Take only the necessary whole cells from the tray. Its last remaining
    // cell becomes the overflow button if not all applications fit.
    if need > limit
        && let Some(i) = right.iter().position(|m| *m == Tray)
    {
        let cells = ((need - limit + TRAY_CELL - 1) / TRAY_CELL).min(sizes[i] / TRAY_CELL - 1);
        need -= cells * TRAY_CELL;
        sizes[i] -= cells * TRAY_CELL;
    }
    // Shrink values before dropping entire actions. Keep connection and panel
    // navigation reachable for as long as the physical space permits.
    for (m, size) in right.iter().zip(&mut sizes) {
        if need <= limit {
            break;
        }
        if *m == Tray {
            continue;
        }
        let compact = width(*m, false);
        need -= *size - compact;
        *size = compact;
    }
    for m in [
        Nearby, Mic, Night, Display, Keyboard, Lock, Tray, Clipboard, Bluetooth, Brightness,
        Battery, Power, Audio, Network, Controls,
    ] {
        if need <= limit {
            break;
        }
        if let Some(i) = right.iter().position(|&id| id == m) {
            need -= sizes.remove(i);
            right.remove(i);
        }
    }
    let mut x = total - need;
    right
        .into_iter()
        .zip(sizes)
        .map(|(module, w)| {
            let rect = Rect::new(x, 0, w, bar.height as i32);
            x += w;
            Slot {
                module,
                rect,
                value: w > width(module, false),
            }
        })
        .collect()
}

impl Layout {
    pub fn measure(cfg: &Config, caps: &Capabilities, output: &str, total: i32) -> Self {
        let bar = cfg.bar_for(output);
        let total = total.max(0);
        let height = if bar.enable { bar.height as i32 } else { 0 };
        let clock = bar.enable && bar.center.contains(&Clock) && caps.allows(cfg, Clock);
        let center_width = if clock { 64.min(total) } else { 0 };
        let left_limit = (total - center_width) / 2;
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
        let x = if matches!(module, Clock | Calendar | Media) {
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
        Layout::measure(
            cfg,
            &Capabilities {
                workspaces: 2,
                ..Default::default()
            },
            "eDP-1",
            w,
        )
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
        let mut c = Config::parse(include_str!("../example.toml")).unwrap();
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
                assert_eq!(rect.x + rect.w, width - 35);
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
