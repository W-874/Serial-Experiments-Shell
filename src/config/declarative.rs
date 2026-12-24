//! Preserve presence until each output has inherited its declarations.
//! The existing typed validators remain authoritative for individual settings.
use super::*;
use toml::{Table, Value as V};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resolved {
    pub authentication: authentication::Authentication,
    pub declarative: bool,
    pub off: bool,
    pub clock: Option<String>,
    pub(crate) clock_seconds: bool,
    pub(crate) sunday_first: bool,
    pub reasons: BTreeMap<Module, String>,
    pub warnings: Vec<String>,
    pub screens: BTreeMap<String, Config>,
    pub local_wall: bool,
    pub fixed_wall: bool,
}
const REGIONS: [&str; 4] = ["left", "center", "right", "control-center"];
fn section(t: &mut Table, key: &str) -> Result<Table, String> {
    match t.remove(key) {
        None => Ok(Table::new()),
        Some(V::Table(t)) => Ok(t),
        _ => Err(format!("{key} expects a table")),
    }
}
fn boolean(t: &mut Table, key: &str) -> Result<Option<bool>, String> {
    t.remove(key)
        .map(|v| {
            v.as_bool()
                .ok_or_else(|| format!("{key} expects true or false"))
        })
        .transpose()
}
fn location(source: &str, key: &str) -> String {
    let key = key.rsplit('.').next().unwrap_or(key);
    source
        .lines()
        .enumerate()
        .find_map(|(i, line)| {
            let line = line.split('#').next()?;
            let pos = line
                .match_indices(key)
                .find(|(i, _)| {
                    let boundary = |c: char| !c.is_alphanumeric() && c != '-' && c != '_';
                    line[..*i].chars().next_back().is_none_or(boundary)
                        && line[i + key.len()..].chars().next().is_none_or(boundary)
                })?
                .0;
            Some(format!(
                "line {}, column {}: ",
                i + 1,
                line[..pos].chars().count() + 1
            ))
        })
        .unwrap_or_default()
}
fn distance(a: &str, b: &str) -> usize {
    let mut row: Vec<_> = (0..=b.len()).collect();
    for (i, x) in a.bytes().take(80).enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, y) in b.bytes().enumerate() {
            let cost = (prev + usize::from(x != y)).min(row[j].min(row[j + 1]) + 1);
            prev = row[j + 1];
            row[j + 1] = cost;
        }
    }
    row[b.len()]
}
fn unknown<'a>(key: &str, choices: impl Iterator<Item = &'a str>) -> String {
    let field = key.rsplit('.').next().unwrap_or(key);
    let hint = choices
        .map(|s| (distance(field, s), s))
        .min()
        .filter(|(d, _)| *d <= 3)
        .map_or(String::new(), |(_, s)| format!("; did you mean \"{s}\"?"));
    let safe = key.len() <= 128
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b));
    format!(
        "unknown field or module {}{hint}",
        if safe { key } else { "(invalid name)" }
    )
}
fn module(key: &str) -> Result<Module, String> {
    Module::parse(key).ok_or_else(|| unknown(key, Module::ALL.iter().map(|m| m.id())))
}
fn ids(t: &mut Table, key: &str) -> Result<Vec<Module>, String> {
    let Some(list) = t.remove(key) else {
        return Ok(vec![]);
    };
    let mut result = vec![];
    for v in list
        .as_array()
        .ok_or_else(|| format!("layout.{key} expects an array"))?
    {
        let m = module(v.as_str().ok_or("layout expects module names")?)?;
        if result.contains(&m) {
            return Err(format!("duplicate layout.{key} entry: {}", m.id()));
        }
        result.push(m);
    }
    Ok(result)
}
pub(super) fn overlay(base: &mut Table, patch: Table) {
    for (k, v) in patch {
        if let Some(V::Table(target)) = base.get_mut(&k)
            && let V::Table(p) = v
        {
            overlay(target, p);
        } else {
            base.insert(k, v);
        }
    }
}
fn nested(t: &Table, key: &str) -> bool {
    t.get(key)
        .and_then(V::as_table)
        .is_some_and(|t| t.values().any(V::is_table))
}
fn legacy(t: &Table) -> bool {
    !t.is_empty()
        && !t.contains_key("layout")
        && !t.contains_key("authentication")
        && !nested(t, "modules")
        && !t.get("outputs").and_then(V::as_table).is_some_and(|o| {
            o.values()
                .any(|v| v.get("layout").is_some() || v.get("modules").is_some())
        })
}
fn parse_typed(source: &str) -> Result<Config, String> {
    toml::from_str(source).map_err(|e| parse_error(source, e))
}
pub(super) fn parse(source: &str) -> Result<Config, String> {
    let mut raw = toml::from_str::<Table>(source).map_err(|e| parse_error(source, e))?;
    let version = raw.remove("version");
    let theme = raw.get("theme").and_then(V::as_table).cloned();
    let old = match version {
        Some(V::Integer(1)) => true,
        Some(V::Integer(2)) => false,
        None => legacy(&raw),
        _ => return Err("version must be 1 or 2".into()),
    };
    if old {
        if !raw.is_empty() && !legacy(&raw) {
            return Err("version = 1 cannot use layout or nested modules. Migrate the legacy fields with ses config migrate before using version = 2".into());
        }
        for name in ["notification", "wallpapper"] {
            if raw.contains_key(name) || raw.get("modules").is_some_and(|t| t.get(name).is_some()) {
                return Err(diagnostic(
                    source,
                    &unknown(name, Module::ALL.iter().map(|m| m.id())),
                ));
            }
        }
        let implicit_pins = raw
            .get("controlCenter")
            .is_some_and(|c| c.get("pinned").is_none());
        let mut cfg = if version.is_none() {
            parse_typed(source)?
        } else {
            parse_typed(&toml::to_string(&raw).map_err(|_| "invalid configuration")?)?
        };
        if version.is_none()
            && raw.keys().all(|key| {
                matches!(
                    key.as_str(),
                    "theme" | "services" | "compositor" | "extensions"
                )
            })
        {
            cfg.resolved.warnings.push("No version specified. Keeping version 1 desktop defaults. Set version = 1 to keep them or version = 2 to enable only declared modules.".into());
        }
        if implicit_pins {
            let c = &mut cfg.control_center;
            c.pinned.retain(|m| !c.exclude.contains(m));
        }
        cfg.validate()?;
        cfg.theme
            .collect_warnings(theme.as_ref(), &mut cfg.resolved.warnings);
        return Ok(cfg);
    }
    let mut cfg = resolve(raw).map_err(|e| diagnostic(source, &e))?;
    cfg.theme
        .collect_warnings(theme.as_ref(), &mut cfg.resolved.warnings);
    Ok(cfg)
}

// On a scoped validation error the same field may also occur globally.
// Parse spans only on failure, so we never point at the inherited value.
fn output_location(source: &str, scope: &str, field: &str) -> Option<String> {
    #[derive(Deserialize)]
    struct OutputFields {
        #[serde(default)]
        modules: BTreeMap<String, BTreeMap<String, toml::Spanned<V>>>,
    }
    #[derive(Deserialize)]
    struct Document {
        outputs: BTreeMap<String, OutputFields>,
    }
    let name = scope.strip_prefix("outputs.")?;
    let (module, key) = field.strip_prefix("modules.")?.split_once('.')?;
    let doc = toml::from_str::<Document>(source).ok()?;
    let value = doc.outputs.get(name)?.modules.get(module)?.get(key)?;
    let prefix = source.get(..value.span().start)?;
    let line = prefix.bytes().filter(|b| *b == b'\n').count() + 1;
    let col = prefix.rsplit('\n').next()?.chars().count() + 1;
    Some(format!("line {line}, column {col}: "))
}

// The typed validator consumes normalized TOML. Its offsets are meaningless
// to the user. Recover a field name without echoing its value or comments.
fn diagnostic(source: &str, error: &str) -> String {
    let (scope, detail) = error
        .split_once(": ")
        .filter(|(k, _)| k.starts_with("outputs."))
        .unwrap_or(("", error));
    let mut field = detail.split_whitespace().next().unwrap_or_default();
    if let Some(unknown) = detail.strip_prefix("unknown field or module ") {
        field = unknown.split(';').next().unwrap_or_default();
    }
    if let Some(duplicate) = detail.strip_prefix("duplicate ") {
        field = duplicate.split_whitespace().next().unwrap_or_default();
    }
    let message = if detail.starts_with("TOML parse error") {
        if let Some((_, rest)) = detail.split_once(" (")
            && let Some((key, hint)) = rest.split_once("): ")
        {
            field = key;
            format!("{key}: {hint}")
        } else {
            detail
                .rsplit_once(": ")
                .map_or("invalid value", |(_, hint)| hint)
                .to_string()
        }
    } else {
        detail
            .replace("bar.height", "layout.height")
            .replace("services.volumeLimit", "modules.audio.volumeLimit")
    };
    let prefix = if scope.is_empty() {
        String::new()
    } else {
        format!("{scope}: ")
    };
    let offset = if scope.is_empty() {
        location(source, field)
    } else {
        output_location(source, scope, field).unwrap_or_default()
    };
    format!("{offset}{prefix}{message}")
}
// Validate the patch before merging. Inherited session settings are valid,
// but a local declaration must never appear to change a shared service.
fn validate_output(patch: &Table, global: &Table) -> Result<(), String> {
    if patch.contains_key("services") {
        return Err("services is session-wide. Move services outside outputs".into());
    }
    let Some(modules) = patch.get("modules").and_then(V::as_table) else {
        return Ok(());
    };
    for (name, value) in modules {
        let kind = module(name)?;
        let Some(settings) = value.as_table() else {
            return Err(format!("modules.{name} expects a table with enable"));
        };
        if matches!(kind, Clipboard | Tray | Notifications)
            && settings.get("enable").and_then(V::as_bool) == Some(true)
            && global
                .get("modules")
                .and_then(|m| m.get(name))
                .and_then(|m| m.get("enable"))
                .and_then(V::as_bool)
                == Some(false)
        {
            return Err(format!(
                "modules.{name}.enable conflicts with the session-wide disable. Remove modules.{name}.enable = false outside outputs to allow per-output opt-in"
            ));
        }
        for key in settings.keys() {
            if matches!(
                (kind, key.as_str()),
                (
                    Clipboard,
                    "historyLimit"
                        | "maxBytes"
                        | "privacy"
                        | "filterSensitive"
                        | "shortNumberFilter"
                ) | (Notifications, "historyLimit" | "quiet" | "timeoutMs")
                    | (Audio, "volumeLimit")
                    | (Network | Bluetooth, "agent")
                    | (Launcher, "history")
                    | (Osd, "timeoutMs")
            ) {
                let path = format!("modules.{name}.{key}");
                return Err(format!(
                    "{path} is a session-wide setting. Move it to {path} outside outputs"
                ));
            }
        }
    }
    Ok(())
}

fn resolve(mut raw: Table) -> Result<Config, String> {
    let outputs = section(&mut raw, "outputs")?;
    let mut cfg = scope(raw.clone())?;
    for (name, v) in outputs {
        if name.trim().is_empty() || name.len() > 256 || name.chars().any(char::is_control) {
            return Err("invalid output name".into());
        }
        let V::Table(mut patch) = v else {
            return Err("outputs expects named tables".into());
        };
        validate_output(&patch, &raw).map_err(|e| format!("outputs.{name}: {e}"))?;
        let off = boolean(&mut patch, "enable")? == Some(false);
        if patch
            .keys()
            .any(|k| !matches!(k.as_str(), "layout" | "modules"))
        {
            return Err(format!("outputs.{name} expects enable, layout or modules"));
        }
        let mut base = raw.clone();
        // Enabling the indicator on a named screen supplies a more specific
        // destination than the global "active" or named-output selector.
        if let Some(osd) = patch
            .get_mut("modules")
            .and_then(|v| v.get_mut("osd"))
            .and_then(V::as_table_mut)
            && osd.get("enable").and_then(V::as_bool) == Some(true)
            && !osd.contains_key("output")
        {
            osd.insert("output".into(), V::from(name.as_str()));
        }
        // A local wallpaper declaration wins over inherited image/solid policy.
        let local = patch.get("modules").and_then(|v| v.get("wallpaper"));
        let fixed = local.is_some_and(fixed_wall);
        if let Some(local) = local
            && let Some(V::Table(w)) = base.get_mut("modules").and_then(|v| v.get_mut("wallpaper"))
        {
            if fixed {
                w.remove("image");
            }
            if local.get("image").is_some() || local.get("color").is_some() && fixed {
                w.remove("mode");
            }
        }
        let mut suppressed = vec![];
        if let Some(layout) = patch.get("layout").and_then(V::as_table) {
            // Moving an entry on one monitor supersedes its inherited slot.
            // Duplicate entries within the patch itself are still errors.
            let moved: BTreeSet<_> = REGIONS[..3]
                .iter()
                .filter_map(|key| layout.get(*key).and_then(V::as_array))
                .flatten()
                .filter_map(V::as_str)
                .collect();
            if let Some(inherited) = base.get_mut("layout").and_then(V::as_table_mut) {
                for key in &REGIONS[..3] {
                    if let Some(items) = inherited.get_mut(*key).and_then(V::as_array_mut) {
                        items.retain(|v| v.as_str().is_none_or(|id| !moved.contains(id)));
                    }
                }
            }
            for region in REGIONS {
                if layout.contains_key(region)
                    && let Some(items) = raw
                        .get("layout")
                        .and_then(|v| v.get(region))
                        .and_then(V::as_array)
                {
                    suppressed.extend(items.iter().filter_map(V::as_str).map(str::to_owned));
                }
            }
        }
        overlay(&mut base, patch);
        let mut screen =
            scope_inner(base, &suppressed).map_err(|e| format!("outputs.{name}: {e}"))?;
        screen.resolved.off = off;
        screen.resolved.local_wall = fixed;
        if off {
            screen.bar.enable = false;
        }
        for warning in &screen.resolved.warnings {
            if !cfg.resolved.warnings.contains(warning) {
                cfg.resolved
                    .warnings
                    .push(format!("outputs.{name}: {warning}"));
            }
        }
        cfg.resolved.screens.insert(name, screen);
    }
    Ok(cfg)
}
fn fixed_wall(v: &V) -> bool {
    v.get("image").is_some()
        || v.get("mode").and_then(V::as_str) == Some("solid")
        || (v.get("color").is_some() && v.get("mode").is_none())
}
fn scope(raw: Table) -> Result<Config, String> {
    scope_inner(raw, &[])
}
fn scope_inner(mut raw: Table, suppressed: &[String]) -> Result<Config, String> {
    let authentication =
        authentication::Authentication::parse(section(&mut raw, "authentication")?)?;
    let mut modules = section(&mut raw, "modules")?;
    let mut layout = section(&mut raw, "layout")?;
    for key in raw.keys() {
        if !matches!(
            key.as_str(),
            "theme" | "compositor" | "services" | "extensions"
        ) {
            return Err(format!(
                "{}; use ses config migrate for legacy settings",
                unknown(
                    key,
                    [
                        "theme",
                        "compositor",
                        "modules",
                        "outputs",
                        "layout",
                        "services",
                        "extensions"
                    ]
                    .into_iter()
                )
            ));
        }
    }
    let mut services = section(&mut raw, "services")?;
    let mut res = Resolved {
        authentication,
        declarative: true,
        ..Default::default()
    };
    let hidden = ids(&mut layout, "hidden")?;
    // An explicit list is complete, including an explicitly empty list.
    let explicit_region = REGIONS.map(|key| layout.contains_key(key));
    let mut places = [vec![], vec![], vec![], vec![]];
    let mut seen = BTreeSet::new();
    for (i, key) in REGIONS.iter().enumerate() {
        places[i] = ids(&mut layout, key)?;
        for &m in &places[i] {
            if !m.placeable() || i == 3 && !m.control_item() {
                return Err(format!("{} has no entry for layout.{key}", m.id()));
            }
            if i < 3 && !seen.insert(m) {
                return Err(format!(
                    "duplicate layout.{key} module {}: use it once per bar",
                    m.id()
                ));
            }
        }
    }
    let icons = ids(&mut layout, "iconOnly")?;
    let bar_on = boolean(&mut layout, "enable")?.unwrap_or(true);
    let height = layout
        .remove("height")
        .map(|v| {
            v.as_integer()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or("layout.height expects 20..64")
        })
        .transpose()?
        .unwrap_or(26);
    if let Some(key) = layout.keys().next() {
        return Err(unknown(
            &format!("layout.{key}"),
            REGIONS
                .into_iter()
                .chain(["enable", "height", "iconOnly", "hidden"]),
        ));
    }
    for key in modules.keys() {
        module(key)?;
    }
    let mut flags = BTreeMap::new();
    for &m in Module::ALL {
        let id = m.id();
        let mut settings = section(&mut modules, id).map_err(|_| {
            format!("modules.{id} expects a table; migrate legacy booleans to enable")
        })?;
        let explicit = boolean(&mut settings, "enable")
            .map_err(|_| format!("modules.{id}.enable expects true or false"))?;
        let pos = places.iter().position(|list| list.contains(&m));
        let declared = !settings.is_empty();
        let active = explicit.unwrap_or(declared || pos.is_some());
        let reason = match explicit {
            Some(true) => "explicitly enabled",
            Some(false) => "explicitly disabled",
            None if declared => "enabled by settings",
            None if pos.is_some() => "enabled by layout",
            _ => "not configured",
        };
        res.reasons.insert(m, reason.into());
        if !active && let Some(i) = pos {
            res.warnings.push(format!(
                "modules.{id} explicitly disabled; ignored layout.{}",
                REGIONS[i]
            ));
        }
        if active && explicit.is_none() && matches!(m, Tray | Clipboard | Notifications) {
            let origin = pos.map_or_else(
                || format!("modules.{id}"),
                |i| format!("layout.{}", REGIONS[i]),
            );
            let consequence = match m {
                Clipboard => "collect clipboard contents in memory",
                Tray => "request system tray ownership",
                _ => "request notification service ownership",
            };
            res.warnings
                .push(format!("{id} enabled by {origin}. SES will {consequence}."));
        }
        flags.insert(m, active);
        if !active || hidden.contains(&m) {
            for list in &mut places {
                list.retain(|&n| n != m);
            }
        } else if pos.is_none() && m.placeable() && !suppressed.iter().any(|s| s == id) {
            let region = m.default_region();
            if !explicit_region[region] {
                places[region].push(m);
            }
        }
        if m == Wallpaper {
            res.fixed_wall = fixed_wall(&V::Table(settings.clone()));
            if !settings.contains_key("mode") {
                settings.insert(
                    "mode".into(),
                    V::from(
                        if settings.contains_key("image") || !settings.contains_key("color") {
                            "fill"
                        } else {
                            "solid"
                        },
                    ),
                );
            }
            if let Some(mode) = settings.get("mode")
                && !matches!(
                    mode.as_str(),
                    Some("fill" | "fit" | "center" | "tile" | "solid")
                )
            {
                return Err(
                    "modules.wallpaper.mode expects fill, fit, center, tile or solid".into(),
                );
            }
        }
        if m == Clock
            && let Some(value) = settings.remove("format")
        {
            let format = value
                .as_str()
                .ok_or("modules.clock.format expects a string")?;
            res.set_clock(format)?;
        }
        if m == Calendar
            && let Some(value) = settings.remove("weekStart")
        {
            res.sunday_first = match value.as_str() {
                Some("monday") => false,
                Some("sunday") => true,
                _ => return Err("modules.calendar.weekStart expects monday or sunday".into()),
            };
        }
        for (module, field, service) in [
            (Audio, "volumeLimit", "volumeLimit"),
            (Network, "agent", "networkAgent"),
            (Bluetooth, "agent", "bluetoothAgent"),
        ] {
            if m == module
                && let Some(v) = settings.remove(field)
                && services.insert(service.into(), v).is_some()
            {
                return Err(format!(
                    "conflicting services.{service} and modules.{id}.{field}"
                ));
            }
        }
        if matches!(
            m,
            Wallpaper | Osd | Notifications | Tray | Clipboard | Launcher
        ) {
            raw.insert(id.into(), V::Table(settings));
        } else if let Some(k) = settings.keys().next() {
            return Err(unknown(
                &format!("modules.{id}.{k}"),
                ["enable", "format", "weekStart", "agent", "volumeLimit"].into_iter(),
            ));
        }
    }
    if !places[3].is_empty() && !flags[&Controls] && res.reasons[&Controls] == "not configured" {
        flags.insert(Controls, true);
        res.reasons
            .insert(Controls, "enabled by layout.control-center".into());
        if !hidden.contains(&Controls)
            && !explicit_region[2]
            && !suppressed.iter().any(|id| id == Controls.id())
        {
            places[2].push(Controls);
        }
    }
    raw.insert("services".into(), V::Table(services));
    let mut cfg = parse_typed(&toml::to_string(&raw).map_err(|_| "invalid module settings")?)?;
    let [left, center, right, pinned] = places;
    cfg.bar = Bar {
        enable: bar_on && !(left.is_empty() && center.is_empty() && right.is_empty()),
        height,
        left,
        center,
        right,
        icon_only: icons,
    };
    cfg.control_center = ControlCenter {
        auto_collect: !explicit_region[3],
        pinned,
        exclude: vec![],
        order: vec![],
    };
    cfg.modules = flags;
    cfg.resolved = Box::new(res);
    cfg.validate()?;
    Ok(cfg)
}
impl Module {
    pub fn placeable(self) -> bool {
        !matches!(self, Wallpaper | Osd | Display | Keyboard)
    }
    pub fn control_item(self) -> bool {
        self.placeable() && !matches!(self, Controls | Title | Workspaces)
    }
    fn default_region(self) -> usize {
        match self {
            Launcher | Title | Workspaces => 0,
            Clock => 1,
            Mic | Night | Lock | PowerProfiles | Clipboard => 3,
            _ => 2,
        }
    }
}
impl Config {
    pub fn screen(&self, name: &str) -> &Self {
        self.resolved.screens.get(name).unwrap_or(self)
    }
    pub fn on_output(&self, name: &str, m: Module) -> bool {
        self.screen(name).local(m)
    }
    // A clock can show a local calendar on click without subscribing to any service.
    pub fn clock_calendar(&self) -> bool {
        self.resolved
            .reasons
            .get(&Calendar)
            .is_some_and(|r| r == "not configured")
    }
    pub fn clock_format(&self) -> &str {
        self.resolved.clock.as_deref().unwrap_or("%H:%M")
    }
    pub fn warn(&self) {
        for message in &self.resolved.warnings {
            eprintln!("warning: {message}");
        }
    }
}
