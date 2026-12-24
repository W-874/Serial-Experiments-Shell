//! The bar never retains IP configuration. Only fetch the two objects belonging
//! to the primary link while its panel is open. A new source or signal
//! supersedes both the previous result and any outstanding reads.
use super::{ACTIVE, Bus, DEVICE, Objects, PROPS, Path, PropMap, Result, Targets, prop_cast};
use crate::backend::NetworkDetails;
use dbus::{Message, arg::cast};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

const IP4: &str = "org.freedesktop.NetworkManager.IP4Config";
const IP6: &str = "org.freedesktop.NetworkManager.IP6Config";
const LIMIT: usize = 3;

#[derive(Clone, PartialEq)]
pub(super) struct Source {
    active: Path,
    paths: [Option<Path>; 2],
}

impl Source {
    pub(super) fn current(cache: &Objects, ids: &Targets, panel: bool) -> Option<Self> {
        if !panel {
            return None;
        }
        let card = ids.uplink.as_ref()?;
        let wifi = ids.device.as_ref() == Some(card);
        if wifi && ids.current.is_none() {
            return None;
        }
        let expected = if wifi {
            "802-11-wireless"
        } else {
            "802-3-ethernet"
        };
        let active = cache.property::<Path>(card, DEVICE, "ActiveConnection")?;
        if cache.property::<u32>(active, ACTIVE, "State") != Some(&2)
            || cache
                .property::<String>(active, ACTIVE, "Type")
                .is_some_and(|t| t != expected)
            || cache
                .property::<Vec<Path>>(active, ACTIVE, "Devices")
                .is_some_and(|d| !d.contains(card))
        {
            return None;
        }
        let paths = ["Ip4Config", "Ip6Config"].map(|field| {
            let link = cache.property::<Path>(active, ACTIVE, field);
            let device = cache.property::<Path>(card, DEVICE, field);
            if link.zip(device).is_some_and(|(a, b)| a != b) {
                return None;
            }
            let path = link.or(device)?;
            let prefix = if field == "Ip4Config" {
                "/org/freedesktop/NetworkManager/IP4Config/"
            } else {
                "/org/freedesktop/NetworkManager/IP6Config/"
            };
            let id = path.strip_prefix(prefix)?;
            (!id.is_empty() && id.bytes().all(|c| c.is_ascii_digit())).then(|| path.clone())
        });
        Some(Self {
            active: active.clone(),
            paths,
        })
    }

    pub(super) fn changed(&self, event: &Message) -> bool {
        let affected = match (event.interface().as_deref(), event.member().as_deref()) {
            (Some(PROPS), Some("PropertiesChanged"))
                if matches!(event.get1::<&str>(), Some(IP4 | IP6)) =>
            {
                event.path()
            }
            (Some(super::super::bus::OBJECTS), Some("InterfacesAdded" | "InterfacesRemoved")) => {
                event.get1::<Path>()
            }
            _ => None,
        };
        affected.is_some_and(|path| self.paths.iter().flatten().any(|p| *p == path))
    }

    pub(super) async fn read(self, bus: &Bus, owner: &str) -> Result<NetworkDetails> {
        let mut data = NetworkDetails::default();
        for (path, interface) in self.paths.into_iter().zip([IP4, IP6]) {
            let Some(path) = path else { continue };
            let result: Result<(PropMap,)> =
                bus.call(owner, &path, PROPS, "GetAll", (interface,)).await;
            if let Ok((properties,)) = result {
                project(&properties, interface == IP6, &mut data);
            }
        }
        Ok(data)
    }
}

fn entries<'a, T: 'static>(properties: &'a PropMap, key: &str) -> impl Iterator<Item = &'a T> {
    let values = properties.get(key);
    (0..32)
        .map_while(move |i| values?.0.as_static_inner(i))
        .filter_map(cast::<T>)
}

fn project(properties: &PropMap, v6: bool, data: &mut NetworkDetails) {
    let parse = |p: &PropMap, key: &str| {
        let addr: IpAddr = prop_cast::<String>(p, key)?.parse().ok()?;
        (addr.is_ipv6() == v6 && !addr.is_unspecified() && !addr.is_multicast()).then_some(addr)
    };
    let mut addresses = Vec::new();
    for p in entries::<PropMap>(properties, "AddressData") {
        if let Some(ip) = parse(p, "address")
            && let Some(prefix) = prop_cast::<u32>(p, "prefix")
            && *prefix <= if v6 { 128 } else { 32 }
        {
            let text = format!("{ip}/{prefix}");
            if !addresses.contains(&text) {
                addresses.push(text);
            }
        }
    }
    data.addresses.extend(addresses.into_iter().take(LIMIT));
    if let Some(gateway) = parse(properties, "Gateway") {
        data.gateways.push(gateway.to_string());
    }

    let mut dns = Vec::new();
    let mut add = |ip: IpAddr| {
        if !ip.is_unspecified() && !ip.is_multicast() && !dns.contains(&ip) {
            dns.push(ip);
        }
    };
    if properties.contains_key("NameserverData") {
        for p in entries::<PropMap>(properties, "NameserverData") {
            if let Some(addr) = parse(p, "address") {
                add(addr);
            }
        }
    } else if v6 {
        for addr in entries::<Vec<u8>>(properties, "Nameservers") {
            if let Ok(bytes) = <[u8; 16]>::try_from(addr.as_slice()) {
                add(Ipv6Addr::from(bytes).into());
            }
        }
    } else if let Some(servers) = prop_cast::<Vec<u32>>(properties, "Nameservers") {
        // The legacy IPv4 integer is in network byte order.
        for raw in servers.iter().take(32) {
            add(Ipv4Addr::from(raw.to_ne_bytes()).into());
        }
    }
    data.dns
        .extend(dns.into_iter().take(LIMIT).map(|ip| ip.to_string()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::native::radio::fixtures::value;

    fn decode(values: PropMap, v6: bool) -> NetworkDetails {
        let message = Message::new_signal("/", IP4, "Fixture")
            .unwrap()
            .append1(values);
        let (props,) = message.read_all().unwrap();
        let mut data = NetworkDetails::default();
        project(&props, v6, &mut data);
        data
    }

    fn address(text: &str, prefix: u32) -> PropMap {
        PropMap::from([
            ("address".into(), value(text.to_owned())),
            ("prefix".into(), value(prefix)),
        ])
    }

    #[test]
    fn address_prefix_gateway_and_dns_are_family_checked_and_deduplicated() {
        let data = decode(
            PropMap::from([
                (
                    "AddressData".into(),
                    value(vec![
                        address("192.0.2.4", 24),
                        address("192.0.2.4", 24),
                        address("192.0.2.9", 33),
                        address("2001:db8::1", 32),
                        address("invalid", 24),
                    ]),
                ),
                ("Gateway".into(), value("192.0.2.1".to_owned())),
                (
                    "NameserverData".into(),
                    value(vec![address("192.0.2.53", 32)]),
                ),
            ]),
            false,
        );
        assert_eq!(data.addresses, ["192.0.2.4/24"]);
        assert_eq!(data.gateways, ["192.0.2.1"]);
        assert_eq!(data.dns, ["192.0.2.53"]);
        let ip = "2001:db8::53".parse::<Ipv6Addr>().unwrap();
        let data = decode(
            PropMap::from([
                (
                    "AddressData".into(),
                    value(vec![address("2001:db8::2", 64)]),
                ),
                ("Gateway".into(), value("::".to_owned())),
                (
                    "Nameservers".into(),
                    value(vec![ip.octets().to_vec(), vec![0; 15]]),
                ),
            ]),
            true,
        );
        assert_eq!(data.addresses, ["2001:db8::2/64"]);
        assert!(data.gateways.is_empty());
        assert_eq!(data.dns, ["2001:db8::53"]);
        let data = decode(
            PropMap::from([(
                "Nameservers".into(),
                value(vec![u32::from_ne_bytes([192, 0, 2, 53])]),
            )]),
            false,
        );
        assert_eq!(data.dns, ["192.0.2.53"]);
    }
}
