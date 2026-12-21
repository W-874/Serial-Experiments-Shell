//! DisplayDevice supplies UPower's composite charge and remaining time.
//! Capacity, in contrast, comes from physical system batteries only.
use super::{
    BatterySnapshot, Bus, Charge, Feedback, Result, Service, Signals, Status, bus::PROPS, revision,
};
use dbus::{
    Path,
    arg::{PropMap, Variant, prop_cast},
};
use std::time::Duration;

const UPOWER: &str = "org.freedesktop.UPower";
const ROOT: &str = "/org/freedesktop/UPower";
const DEVICE: &str = "org.freedesktop.UPower.Device";

fn value<T: Copy + 'static>(data: &PropMap, key: &str) -> Option<T> {
    prop_cast(data, key).copied()
}

fn percent(level: f64) -> Option<u8> {
    (0.0..=100.0).contains(&level).then(|| level.round() as u8)
}

fn status(code: Option<u32>) -> Charge {
    match code {
        Some(1) => Charge::Charging,
        Some(2) => Charge::Discharging,
        Some(3) => Charge::Empty,
        Some(4) => Charge::Full,
        Some(5) => Charge::PendingCharge,
        Some(6) => Charge::PendingDischarge,
        _ => Charge::Unknown,
    }
}

#[derive(Default, Debug, PartialEq)]
struct Batteries {
    count: usize,
    full: f64,
    design: f64,
    known: usize,
    capacity: Option<u8>,
    ac: Option<bool>,
}

impl Batteries {
    fn add(&mut self, data: &PropMap) {
        if value::<bool>(data, "PowerSupply") != Some(true) {
            return;
        }
        match value::<u32>(data, "Type") {
            Some(1) => {
                if let Some(online) = value::<bool>(data, "Online") {
                    self.ac = Some(self.ac.unwrap_or_default() || online);
                }
            }
            Some(2) if value::<bool>(data, "IsPresent") == Some(true) => {
                self.count += 1;
                if let (Some(full), Some(design)) = (
                    value::<f64>(data, "EnergyFull"),
                    value::<f64>(data, "EnergyFullDesign"),
                ) && full.is_finite()
                    && design.is_finite()
                    && full > 0.0
                    && design > 0.0
                {
                    self.full += full;
                    self.design += design;
                    self.known += 1;
                }
                self.capacity = value::<f64>(data, "Capacity")
                    .and_then(percent)
                    .filter(|n| *n > 0);
            }
            _ => {}
        }
    }

    fn health(&self) -> Option<u8> {
        if self.count == 1 && self.capacity.is_some() {
            self.capacity
        } else if self.count > 0 && self.count == self.known {
            percent((self.full / self.design * 100.).min(100.))
        } else {
            None
        }
    }

    fn snapshot(&self, display: &PropMap, on_battery: Option<bool>) -> BatterySnapshot {
        let state = status(value(display, "State"));
        let seconds = match state {
            Charge::Charging => value::<i64>(display, "TimeToFull"),
            Charge::Discharging => value::<i64>(display, "TimeToEmpty"),
            _ => None,
        }
        .filter(|n| *n > 0)
        .map(|n| n as u64);
        BatterySnapshot {
            percent: value(display, "Percentage").and_then(percent),
            state,
            seconds,
            ac: self.ac.or_else(|| on_battery.map(|on| !on)),
            low: match value::<u32>(display, "WarningLevel") {
                Some(3..=5) => Some(true), // Low, Critical, Action
                Some(1 | 2) => Some(false),
                _ => None,
            },
            health: self.health(),
            count: self.count,
        }
    }
}

async fn props(bus: &Bus, owner: &str, path: &str) -> Result<PropMap> {
    let (props,) = bus.call(owner, path, PROPS, "GetAll", (DEVICE,)).await?;
    Ok(props)
}

async fn read(bus: &Bus, owner: &str) -> Result<Option<BatterySnapshot>> {
    let (paths,): (Vec<Path<'static>>,) = bus
        .call(owner, ROOT, UPOWER, "EnumerateDevices", ())
        .await?;
    let mut batteries = Batteries::default();
    for path in paths {
        batteries.add(&props(bus, owner, &path).await?);
    }
    if batteries.count == 0 {
        return Ok(None);
    }
    let (display,): (Path<'static>,) = bus
        .call(owner, ROOT, UPOWER, "GetDisplayDevice", ())
        .await?;
    let display = props(bus, owner, &display).await?;
    if value::<bool>(&display, "IsPresent") == Some(false) {
        return Err(Feedback::Stale);
    }
    let on_battery = if batteries.ac.is_none() {
        bus.call::<(Variant<bool>,)>(owner, ROOT, PROPS, "Get", (UPOWER, "OnBattery"))
            .await
            .ok()
            .map(|(Variant(on),)| on)
    } else {
        None
    };
    let data = batteries.snapshot(&display, on_battery);
    if data.percent.is_none() {
        return Err(Feedback::Failed);
    }
    Ok(Some(data))
}

pub(super) async fn run(
    service: &mut Service<BatterySnapshot>,
    bus: &Bus,
    owner: &str,
    signals: &mut Signals,
) -> Result<()> {
    let mut last = None;
    let identity = revision();
    loop {
        let data = read(bus, owner).await?;
        if last.as_ref() != Some(&data) {
            let status = if data.is_some() {
                Status::Ready
            } else {
                Status::Unsupported
            };
            service.tx.publish(
                identity,
                status,
                data.clone().unwrap_or_default(),
                Feedback::Idle,
            );
            last = Some(data);
        }
        signals.recv().await?;
        // Charger and battery events are often delivered as a small burst.
        // Read a single new composite after the burst, never on an idle timer.
        tokio::time::sleep(Duration::from_millis(60)).await;
        signals.discard_pending();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dbus::arg::RefArg;

    fn cell(full: f64, design: f64, supplies: bool) -> PropMap {
        fn v(t: impl RefArg + 'static) -> Variant<Box<dyn RefArg>> {
            Variant(Box::new(t))
        }
        PropMap::from([
            ("Type".into(), v(2u32)),
            ("IsPresent".into(), v(true)),
            ("PowerSupply".into(), v(supplies)),
            ("EnergyFull".into(), v(full)),
            ("EnergyFullDesign".into(), v(design)),
            ("Capacity".into(), v(0.0)),
        ])
    }

    #[test]
    fn health_uses_complete_system_cells_weighted_by_design_energy() {
        let mut b = Batteries::default();
        b.add(&cell(1., 2., false));
        assert_eq!(b.count, 0);
        assert_eq!(b.health(), None);
        b.add(&cell(15.60, 47.88, true));
        assert_eq!(b.health(), Some(33));
        b.add(&cell(12., 12., true));
        assert_eq!(b.health(), Some(46));
        b.add(&cell(12., 0., true));
        assert_eq!(b.health(), None);
    }

    #[test]
    fn unknown_and_zero_are_distinct() {
        assert_eq!(percent(0.), Some(0));
        for bad in [f64::NAN, f64::INFINITY, -1., 101.] {
            assert_eq!(percent(bad), None);
        }
        let data = Batteries::default().snapshot(&PropMap::new(), None);
        assert_eq!(data.state, Charge::Unknown);
        assert!(data.ac.is_none() && data.percent.is_none() && data.seconds.is_none());
    }
}
