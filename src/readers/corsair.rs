//! Corsair headsets and wireless mice. Offsets count from the report id byte, as hid::query returns them.
//! Written from the notes of HeyOkay/HaloBattery v1.18.0 (MIT: docs/protocols.md, and the replies its users
//! captured, in tests/ and in #28, #56, #176, #204 and #411). Later versions have another license: not used.
//! Headsets: the ids of the Void family are the ones HeadsetControl lists (GPL-3.0: ids only), each checked
//! against the USB lists at linux-hardware.org.
//! Mice: the "Bragi"/Slipstream get-property exchange, seen on a Dark Core RGB Pro SE, an M65 RGB Ultra
//! Wireless and an M75; cross-checked against ckb-next (GPL-2.0) and OpenLinkHub (GPL-3.0), read for PIDs
//! and byte layout only, nothing translated.
//! Mice: Slipstream receivers 1B7F (Dark Core RGB Pro SE), 1B81 (Dark Core RGB Pro), 1B65 (Harpoon
//! RGB Wireless), 1BA6 / 1BDC / 2B00 (generic receivers: M65 RGB Ultra, M75, Sabre RGB Pro,
//! Scimitar Elite, Nightsabre, Katar...), and the M65 on its cable (1BB5).
//! None of this is verified on hardware by wattray itself.

use crate::hid::{self, Dev, HidInfo};
use crate::reading::{Kind, Reading};

/// How a headset is asked for its battery.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Via {
    /// A one-report exchange of its own, on collection 0xFFC5:0001.
    Void,
    /// "Get property" on collection 0xFF42:0001, with the headset itself on the cable.
    Cable,
    /// The same, but this one answers as source 0 instead of 1.
    XtCable,
    /// The same, with the headset behind a receiver.
    Receiver,
    /// The same on interface 4, after a wake-up; no known charge state.
    V2Receiver,
}

/// Void, Void Pro, Void Elite, HS70, H2100: shown with the name they give.
const VOID: &[u16] = &[
    0x0a14, 0x0a16, 0x0a17, 0x0a1a, 0x0a1d, 0x0a2b, 0x0a38, 0x0a4f, 0x0a51, 0x0a52, 0x0a55, 0x0a56, 0x0a75,
    0x1b1c, // same number as the vendor id, but a real product: "Gaming H2100 Headset Battery Charger"
    0x1b23, 0x1b27, 0x1b29, 0x1b2a,
];
const HEADSETS: &[(&[u16], &str, Via)] = &[
    (VOID, "Corsair Void", Via::Void),
    (&[0x0a3d], "Corsair Virtuoso SE", Via::Cable),
    (&[0x0a3e], "Corsair Virtuoso SE", Via::Receiver),
    (&[0x0a62], "Corsair Virtuoso XT", Via::XtCable),
    (&[0x0a64], "Corsair Virtuoso XT", Via::Receiver),
    (&[0x0a97], "Corsair HS80 Max", Via::V2Receiver),
    (&[0x2a02], "Corsair Virtuoso Max", Via::V2Receiver),
    (&[0x2a08], "Corsair Void Wireless V2", Via::V2Receiver),
];
/// Slipstream receivers ("Bragi", usage page 0xFF42:0001), mouse behind them on route 0x09.
/// The bool: also answers property 0x10 (charge state); measured on the 1BA6 only.
const SLIP: &[(u16, &str, bool)] = &[
    (0x1b7f, "Corsair Dark Core RGB Pro SE", false),
    (0x1b81, "Corsair Dark Core RGB Pro", false), // ckb-next + OpenLinkHub only
    (0x1b65, "Corsair Harpoon RGB Wireless", false), // ckb-next + OpenLinkHub only
    (0x1ba6, "Corsair Slipstream Mouse", true),
    (0x1bdc, "Corsair Slipstream Mouse", false),
    (0x2b00, "Corsair Slipstream Mouse", false), // OpenLinkHub only
];
/// M65 RGB Ultra Wireless on its cable: answers as itself (route 0x08, source 0x00) and shares the
/// receiver's icon id, since the receiver goes silent while the cable is in.
const M65_CABLE: u16 = 0x1bb5;

pub fn read(out: &mut Vec<Reading>) {
    let mut done: Vec<u16> = Vec::new();
    for info in hid::enumerate(0x1b1c) {
        if done.contains(&info.pid) {
            continue;
        }
        let usage = (info.usage_page, info.usage);
        let (name, result, kind) = if let Some((name, via)) = headset(&info) {
            let name = if via == Via::Void && !info.product.is_empty() { info.product.clone() } else { name.to_string() };
            (name, Dev::open(&info).map(|d| headset_battery(&d, via)), Kind::Headset)
        } else if let Some((_, name, charge)) = SLIP.iter().find(|m| m.0 == info.pid).filter(|_| usage == (0xff42, 0x0001)) {
            if out.iter().any(|r| r.id == format!("corsair:{:04x}", info.pid)) {
                continue; // the cable already answered for this mouse
            }
            // ponytail: mouse vs keyboard behind a generic receiver needs the device list (an
            // open/close endpoint session); everything is shown as a mouse, route 0x09 = first paired device.
            (name.to_string(), Dev::open(&info).map(|d| mouse(&d, 0x09, *charge)), Kind::Mouse)
        } else if info.pid == M65_CABLE && usage == (0xff42, 0x0001) {
            if let Some(Some((percent, charging))) = Dev::open(&info).map(|d| mouse(&d, 0x08, true)) {
                out.retain(|r| r.id != "corsair:1ba6");
                out.push(Reading { id: "corsair:1ba6".into(), name: "Corsair M65 RGB Ultra Wireless".into(), percent, charging, kind: Kind::Mouse, asleep: false });
            }
            done.push(info.pid);
            continue;
        } else {
            continue;
        };
        let Some(result) = result else { continue }; // could not open: maybe another interface works
        done.push(info.pid);
        if let Some((percent, charging)) = result {
            out.push(Reading { id: format!("corsair:{:04x}", info.pid), name, percent, charging, kind, asleep: false });
        }
    }
}

/// The headset behind this collection, if it is the collection that answers for it.
fn headset(info: &HidInfo) -> Option<(&'static str, Via)> {
    let &(_, name, via) = HEADSETS.iter().find(|h| h.0.contains(&info.pid))?;
    let usage = (info.usage_page, info.usage);
    let answers = match via {
        Via::Void => usage == (0xffc5, 0x0001),
        // The vendor collection of interface 4 that takes requests. On the Void V2 that is 0xFF42:0001 (its sibling
        // 0002 only sends notices); nobody has published the usage of the other two.
        Via::V2Receiver => info.mi == Some(4) && info.usage_page >= 0xff00 && info.output_len > 0,
        Via::Cable | Via::XtCable | Via::Receiver => usage == (0xff42, 0x0001),
    };
    answers.then_some((name, via))
}

/// Percent and charging, or None when the headset is off or says something else.
fn headset_battery(dev: &Dev, via: Via) -> Option<(u8, bool)> {
    // (target, source its answer carries), in the order to try. 0x08 is the USB device itself, 0x09 the headset
    // behind a receiver.
    let route = match via {
        Via::Void => return void(&hid::query(dev, &[0xc9, 0x64], 1000, |r| r.first() == Some(&0x64))?),
        Via::Cable => [(0x08, 0x01), (0x09, 0x01)],
        Via::XtCable => [(0x08, 0x00), (0x09, 0x01)],
        Via::Receiver => [(0x09, 0x01), (0x08, 0x01)],
        Via::V2Receiver => {
            // Wake-up, without the software mode that makes the headset pop: firmware and product id of the
            // receiver, then product id of the headset. What they answer does not matter.
            for (target, prop) in [(0x08, 0x13), (0x08, 0x12), (0x09, 0x12)] {
                if !request(dev, target, prop) {
                    return None;
                }
                hid::read_until(dev, 500, |r| matches!(r, [0x01, _, 0x02, ..]));
            }
            [(0x09, 0x01), (0x09, 0x01)] // a second chance: it sometimes answers with something else
        }
    };
    route.into_iter().find_map(|(target, source)| {
        // Tenths of a percent. (For the V2 family the notes say hundredths, but the replies they quote are tenths.)
        let level = || property(dev, target, source, 0x0f, |v| (10..=1000).contains(&v));
        let tenths = level()?;
        if level().is_some_and(|again| again != tenths) {
            return None; // as with the mice: the answer does not say which property it is for
        }
        let charging = via != Via::V2Receiver && property(dev, target, source, 0x10, |v| v < 10) == Some(1);
        Some(((tenths / 10) as u8, charging))
    })
}

/// Void family reply `64 00 <level> b1 <status>`: bit 7 of the level is the microphone lifted; status 0 is no
/// headset on the receiver, 1 normal, 2 low, 4 and 5 charging.
fn void(r: &[u8]) -> Option<(u8, bool)> {
    let &[0x64, _, level, _, status @ (1 | 2 | 4 | 5), ..] = r else { return None };
    let level = level & 0x7f;
    (level <= 100).then_some((level, status >= 4))
}

/// Asks a headset for a property and waits for an answer whose value `ok` takes. Volume reports (id 0x0e), idle
/// frames (`01 01 06`) and answers to somebody else's question do not end the wait.
fn property(dev: &Dev, target: u8, source: u8, prop: u8, ok: impl Fn(u16) -> bool) -> Option<u16> {
    let value = |r: &[u8]| headset_value(r, source).filter(|v| ok(*v));
    hid::flush(dev);
    if !request(dev, target, prop) {
        return None;
    }
    value(&hid::read_until(dev, 500, |r| value(r).is_some())?)
}

/// "Get property" goes out as report 0x02. Windows refuses it on a receiver without report ids, and there the
/// same bytes go behind a 0x00 (the notes give both forms; only the first one has been seen to work).
fn request(dev: &Dev, target: u8, prop: u8) -> bool {
    dev.write(&[0x02, target, 0x02, prop]) || dev.write(&[0x00, 0x02, target, 0x02, prop])
}

/// A headset answers like a mouse, behind report id 0x01.
fn headset_value(r: &[u8], source: u8) -> Option<u16> {
    parse_get(r.strip_prefix(&[0x01])?, source)
}

/// Mouse level (and charge state where known) through `route`: 0x09 the paired mouse behind a
/// receiver, 0x08 the device itself. Read-only property GETs, no session or software mode.
/// A sleeping mouse does not answer within the window (the Dark Core can take seconds), so it
/// simply gets no reading.
fn mouse(dev: &Dev, route: u8, charge: bool) -> Option<(u8, bool)> {
    let in_range = |v: u16| (10..=1000).contains(&v);
    let a = ask(dev, route, 0x0f, in_range)?;
    // The reply does not echo the property, so a stray answer to another request could pass as a
    // level: ask twice and refuse a disagreement (a silent second ask keeps the first).
    if ask(dev, route, 0x0f, in_range).is_some_and(|b| b != a) {
        return None;
    }
    let charging = charge && ask(dev, route, 0x10, |v| (1..=3).contains(&v)) == Some(1); // 1 charging, 2 battery, 3 full
    Some(((a / 10) as u8, charging))
}

/// GET `prop`: request [00 route 02 prop] (64 bytes behind report id 0).
fn ask(dev: &Dev, route: u8, prop: u8, ok: impl Fn(u16) -> bool) -> Option<u16> {
    let source = route & 1; // 0x09 answers as source 01, 0x08 as 00
    hid::flush(dev);
    let r = hid::query(dev, &[0x00, route, 0x02, prop], 500, |r| parse_get(r, source).is_some_and(&ok))?;
    parse_get(&r, source)
}

/// Reply `[source, 02, status 00, value u16 LE, ...]`. Anything else on that collection (error
/// status `01 02 06`, the receiver's own `00 02 00 <its pid>`, `00 12 ..` device records) is no value.
fn parse_get(r: &[u8], source: u8) -> Option<u16> {
    (r.len() >= 5 && r[..3] == [source, 0x02, 0x00]).then(|| u16::from_le_bytes([r[3], r[4]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every headset id of 0.7.2 with the reader it had there: none may get lost, change reader or be in two.
    #[test]
    fn headset_ids_keep_their_reader() {
        let via = |pid, mi, (usage_page, usage)| {
            let (path, product) = (Vec::new(), String::new());
            let info = HidInfo { path, vid: 0x1b1c, pid, mi: Some(mi), usage_page, usage, input_len: 64, output_len: 64, feature_len: 0, product };
            headset(&info).map(|(_, via)| via)
        };
        for pid in [
            0x0a14, 0x0a16, 0x0a17, 0x0a1a, 0x0a1d, 0x0a2b, 0x0a38, 0x0a4f, 0x0a51, 0x0a52, 0x0a55, 0x0a56, 0x0a75, 0x1b1c,
            0x1b23, 0x1b27, 0x1b29, 0x1b2a,
        ] {
            assert_eq!(via(pid, 3, (0xffc5, 1)), Some(Via::Void), "{pid:04x}");
            assert_eq!(via(pid, 3, (0xff00, 1)), None, "{pid:04x}");
        }
        for pid in [0x0a97, 0x2a02, 0x2a08] {
            assert_eq!(via(pid, 4, (0xff42, 1)), Some(Via::V2Receiver), "{pid:04x}");
            assert_eq!(via(pid, 3, (0xff13, 1)), None, "{pid:04x}");
        }
        for (pid, expected) in [(0x0a3d, Via::Cable), (0x0a3e, Via::Receiver), (0x0a62, Via::XtCable), (0x0a64, Via::Receiver)] {
            assert_eq!(via(pid, 3, (0xff42, 1)), Some(expected), "{pid:04x}");
            assert_eq!(via(pid, 3, (0xff42, 2)), None, "{pid:04x}");
        }
        assert_eq!(HEADSETS.iter().map(|h| h.0.len()).sum::<usize>(), 18 + 3 + 4);
    }

    #[test]
    fn void_replies() {
        assert_eq!(void(&[0x64, 0x00, 0x4b, 0xb1, 0x01]), Some((75, false)));
        assert_eq!(void(&[0x64, 0x00, 0x80 | 0x32, 0xb1, 0x02]), Some((50, false))); // low, microphone lifted
        assert_eq!(void(&[0x64, 0x00, 0x4b, 0xb1, 0x05, 0, 0]), Some((75, true)));
        assert_eq!(void(&[0x64, 0x00, 0x4b, 0xb1, 0x00]), None); // no headset
        assert_eq!(void(&[0x64, 0x00, 0x7f, 0xb1, 0x01]), None); // not a percentage
        assert_eq!(void(&[0x64, 0x00, 0x4b, 0xb1]), None);
    }

    /// Real replies from HaloBattery v1.18.0 (MIT): a Void V2 at 81 % and its product id (tests, #28 and #176), a
    /// Virtuoso SE at 97 % (docs, #204). The XT's is the form its notes describe.
    #[test]
    fn headset_property_replies() {
        assert_eq!(headset_value(&[0x01, 0x01, 0x02, 0x00, 0x2a, 0x03, 0, 0], 1), Some(810));
        assert_eq!(headset_value(&[0x01, 0x01, 0x02, 0x00, 0xca, 0x03, 0, 0], 1), Some(970));
        assert_eq!(headset_value(&[0x01, 0x01, 0x02, 0x00, 0x09, 0x2a, 0, 0], 1), Some(0x2a09)); // out of range for a level
        assert_eq!(headset_value(&[0x01, 0x00, 0x02, 0x00, 0x10, 0x03, 0, 0], 0), Some(784)); // XT on its cable
        assert_eq!(headset_value(&[0x01, 0x00, 0x02, 0x00, 0x10, 0x03, 0, 0], 1), None);
        assert_eq!(headset_value(&[0x01, 0x01, 0x06, 0x00, 0x00, 0x00, 0, 0], 1), None); // idle frame
        assert_eq!(headset_value(&[0x01, 0x01, 0x02, 0x05, 0x00, 0x00, 0, 0], 1), None); // no such property
        assert_eq!(headset_value(&[0x0e, 0x01, 0x02, 0x00, 0x2a, 0x03, 0, 0], 1), None); // volume report
        assert_eq!(headset_value(&[0x01, 0x01, 0x02, 0x00, 0x2a], 1), None);
    }

    // Real replies from HaloBattery v1.18.0 (MIT, issues #56 and #411), hid::strip applied where noted.
    #[test]
    fn mouse_receiver_replies() {
        assert_eq!(parse_get(&[0x01, 0x02, 0x00, 0x26, 0x02, 0, 0], 1), Some(550)); // 55 %
        assert_eq!(parse_get(&[0x01, 0x02, 0x00, 0xd4, 0x03, 0, 0], 1), Some(980));
        assert_eq!(parse_get(&[0x01, 0x02, 0x00, 0x02, 0x00, 0, 0], 1), Some(2)); // charge: on battery
        assert_eq!(parse_get(hid::strip(&[0x00, 0x01, 0x02, 0x00, 0x26, 0x02]), 1), Some(550));
    }

    #[test]
    fn mouse_cable_replies() {
        assert_eq!(parse_get(&[0x00, 0x02, 0x00, 0x3e, 0x03, 0], 0), Some(830)); // 83 %
        assert_eq!(parse_get(&[0x00, 0x02, 0x00, 0xe8, 0x03, 0], 0), Some(1000));
        assert_eq!(parse_get(&[0x00, 0x02, 0x00, 0x01, 0x00, 0], 0), Some(1)); // charging
        assert_eq!(parse_get(hid::strip(&[0x00, 0x00, 0x02, 0x00, 0x48, 0x03]), 0), Some(840));
    }

    #[test]
    fn mouse_refuses_other_frames() {
        assert_eq!(parse_get(&[0x01, 0x02, 0x06, 0, 0], 1), None); // error status
        assert_eq!(parse_get(&[0x00, 0x02, 0x00, 0x7f, 0x1b], 1), None); // receiver's own answer: wrong source
        assert_eq!(parse_get(&[0x00, 0x12, 0x00, 0x21, 0x00, 0x01, 0x1c, 0x1b], 0), None); // device record
        assert_eq!(parse_get(&[0x01, 0x02, 0x00, 0x26], 1), None); // short
        assert_eq!(parse_get(&[], 1), None);
        // a charge answer (2) or a pid (0x1b7f) is outside the level range used by `mouse`
        assert!(![2u16, 0x1b7f].iter().any(|v| (10..=1000).contains(v)));
    }
}
