//! Bluetooth (any brand): Windows already exposes the battery level as a device property.

use std::ptr::{null, null_mut};

use windows_sys::core::GUID;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
use windows_sys::Win32::Foundation::{DEVPROPKEY, INVALID_HANDLE_VALUE};

use crate::reading::{Kind, Reading};

const BATTERY: DEVPROPKEY = key(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5, 2);
const CONNECTED: DEVPROPKEY = key(0x83DA6326_97A6_4088_9453_A1923F573B29, 15);
const FRIENDLY_NAME: DEVPROPKEY = key(0xA45C254E_DF1C_4EFD_8020_67D146A850E0, 14);
const CATEGORY: DEVPROPKEY = key(0x78C34FC8_104A_4ACA_9EA4_524D52996E57, 90); // e.g. "Input.Mouse"
const CONTAINER: DEVPROPKEY = key(0x8C7ED206_3F8A_4827_B3AB_AE9E1FAEFC6C, 2);

const fn key(fmtid: u128, pid: u32) -> DEVPROPKEY {
    DEVPROPKEY { fmtid: GUID::from_u128(fmtid), pid }
}

pub fn read(out: &mut Vec<Reading>) {
    for enumerator in ["BTHLE", "BTHENUM"] {
        unsafe { read_enum(enumerator, out) };
    }
}

struct Node {
    id: String,
    dev: bool,
    container: Option<Vec<u8>>,
    battery: Option<u8>,
    connected: bool,
    name: Option<String>,
    category: String,
}

unsafe fn read_enum(enumerator: &str, out: &mut Vec<Reading>) {
    let mut nodes = Vec::new();
    unsafe {
        let wide: Vec<u16> = enumerator.encode_utf16().chain([0]).collect();
        let set = SetupDiGetClassDevsW(null(), wide.as_ptr(), null_mut(), DIGCF_ALLCLASSES | DIGCF_PRESENT);
        if set as isize == INVALID_HANDLE_VALUE as isize {
            return;
        }
        let mut i = 0;
        loop {
            let mut dev: SP_DEVINFO_DATA = std::mem::zeroed();
            dev.cbSize = size_of::<SP_DEVINFO_DATA>() as u32;
            if SetupDiEnumDeviceInfo(set, i, &mut dev) == 0 {
                break;
            }
            i += 1;
            let mut id = [0u16; 256];
            if SetupDiGetDeviceInstanceIdW(set, &dev, id.as_mut_ptr(), id.len() as u32, null_mut()) == 0 {
                continue;
            }
            let id = String::from_utf16_lossy(&id[..id.iter().position(|&c| c == 0).unwrap_or(0)]);
            nodes.push(Node {
                dev: id.contains("\\DEV_"),
                container: prop(set, &dev, &CONTAINER).filter(|c| c.len() == 16),
                battery: prop(set, &dev, &BATTERY).and_then(|b| b.first().copied()),
                connected: prop(set, &dev, &CONNECTED).is_some_and(|c| c.first() == Some(&0xFF)), // DEVPROP_BOOLEAN true is 0xFF; disconnected devices keep a stale level
                name: prop(set, &dev, &FRIENDLY_NAME).map(|n| utf16(&n)),
                category: prop(set, &dev, &CATEGORY).map(|c| utf16(&c)).unwrap_or_default(),
                id,
            });
        }
        SetupDiDestroyDeviceInfoList(set);
    }
    for (device, percent) in readable(&nodes) {
        let name = device.name.clone().unwrap_or_else(|| "Bluetooth".into());
        out.push(Reading {
            id: format!("bt:{}", device.id),
            name,
            percent: percent.min(100),
            charging: false,
            kind: Kind::guess(&device.category),
            asleep: false,
        });
    }
}

fn readable(nodes: &[Node]) -> Vec<(&Node, u8)> {
    let mut found: Vec<(&Node, u8)> = nodes
        .iter()
        .filter(|n| n.dev && n.connected)
        .filter_map(|n| Some((n, n.battery?)))
        .collect();
    for profile in nodes.iter().filter(|n| !n.dev) {
        let (Some(percent), Some(container)) = (profile.battery, &profile.container) else { continue };
        if found.iter().any(|(d, _)| d.container.as_ref() == Some(container)) {
            continue;
        }
        if let Some(device) = nodes.iter().find(|n| n.dev && n.connected && n.container.as_ref() == Some(container)) {
            found.push((device, percent));
        }
    }
    found
}

/// UTF-16 string or string list property -> text (list items joined with spaces).
fn utf16(b: &[u8]) -> String {
    let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16_lossy(&w).trim_end_matches('\0').replace('\0', " ")
}

unsafe fn prop(set: HDEVINFO, dev: &SP_DEVINFO_DATA, key: &DEVPROPKEY) -> Option<Vec<u8>> {
    unsafe {
        let mut ty = 0;
        let mut buf = [0u8; 512];
        let mut need = 0;
        let ok = SetupDiGetDevicePropertyW(set, dev, key, &mut ty, buf.as_mut_ptr(), buf.len() as u32, &mut need, 0);
        (ok != 0).then(|| buf[..need as usize].to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, container: u8, battery: Option<u8>, connected: bool) -> Node {
        Node {
            id: id.into(),
            dev: id.contains("\\DEV_"),
            container: Some(vec![container; 16]),
            battery,
            connected,
            name: None,
            category: String::new(),
        }
    }

    #[test]
    fn battery_on_the_device_node() {
        let nodes = [node("BTHLE\\DEV_AABBCCDDEEFF\\8&1&0", 1, Some(80), true)];
        let found = readable(&nodes);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].0.id.as_str(), found[0].1), (nodes[0].id.as_str(), 80));
    }

    #[test]
    fn battery_on_the_hands_free_node() {
        let nodes = [
            node("BTHENUM\\DEV_AC800A000001\\7&1&0&BLUETOOTHDEVICE_AC800A000001", 2, None, true),
            node("BTHENUM\\{0000111E-0000-1000-8000-00805F9B34FB}_VID&0001054C_PID&0DF0\\7&2&0&AC800A000001_C00000000", 2, Some(50), false),
        ];
        let found = readable(&nodes);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].0.id.as_str(), found[0].1), (nodes[0].id.as_str(), 50));
    }

    #[test]
    fn device_node_level_wins_over_the_profile() {
        let nodes = [node("BTHENUM\\DEV_1\\a", 3, Some(70), true), node("BTHENUM\\{0000111E}\\b", 3, Some(65), false)];
        let found = readable(&nodes);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].1, 70);
    }

    #[test]
    fn disconnected_or_orphan_profiles_are_skipped() {
        let nodes = [
            node("BTHENUM\\DEV_2\\a", 4, None, false),
            node("BTHENUM\\{0000111E}\\b", 4, Some(50), false),
            node("BTHENUM\\{0000111E}\\c", 5, Some(40), false),
        ];
        assert!(readable(&nodes).is_empty());
    }
}
