//! Keeps virtual pads (ours and other virtual-gamepad drivers') out of physical input, which
//! would otherwise feed our own output back in as input.
//!
//! Walking a pad's PnP parent chain (itself first), it is virtual when a root-enumerated device
//! (`ROOT\...`: libvirtualgamepad's `ROOT\VIBESHINEVIRTUALGAMEPAD`, ViGEmBus's `ROOT\SYSTEM\...`)
//! or one naming ViGEm / Nefarius comes before any hardware anchor (a PCI / ACPI device or a USB
//! root hub). Real pads reach an anchor first: `HID -> USB -> USB\ROOT_HUB30 -> PCI -> ... ->
//! ROOT\ACPI_HAL -> HTREE\ROOT\0`.
//!
//! SDL reports XInput pads (Xbox-class, including our virtual Xbox pads through xinputhid) as
//! `XInput#<user index>`, which has no device to walk. Those are matched to the XUSB device
//! interfaces XInput itself talks to: each XUSB pad's LED state names its XInput user index (the
//! same mapping xinput1_4 uses), and that interface's parent chain says whether it is virtual.

/// The device instance id behind a device interface path:
/// `\\?\HID#VID_054C&PID_0CE6&MI_03#7&1a2b&0&0000#{4d1e55b2-...}` -> `HID\VID_054C&PID_0CE6&MI_03\7&1a2b&0&0000`.
pub fn instance_id_from_path(path: &str) -> Option<String> {
    let rest = path.strip_prefix(r"\\?\").or_else(|| path.strip_prefix(r"\\.\"))?;
    let (device, class) = rest.rsplit_once('#')?;
    if !class.starts_with('{') || device.matches('#').count() < 2 {
        return None;
    }
    Some(device.replace('#', "\\"))
}

/// Whether a device instance id belongs to a virtual-gamepad driver.
pub fn is_virtual_instance(id: &str) -> bool {
    let id = id.to_ascii_uppercase();
    id.starts_with(r"ROOT\") || id.contains("VIBESHINEVIRTUALGAMEPAD") || id.contains("VIGEM") || id.contains("NEFARIUS")
}

/// Whether a device instance id is real hardware that no virtual-gamepad driver sits above.
pub fn is_hardware_anchor(id: &str) -> bool {
    let id = id.to_ascii_uppercase();
    [r"PCI\", r"ACPI\", r"ACPI_HAL\", r"HTREE\", r"USB\ROOT_HUB"].iter().any(|p| id.starts_with(p))
}

/// Whether a parent chain (the device first, then its ancestors) is a virtual pad's.
pub fn is_virtual_chain<S: AsRef<str>>(chain: &[S]) -> bool {
    for id in chain.iter().map(AsRef::as_ref) {
        if is_virtual_instance(id) {
            return true;
        }
        if is_hardware_anchor(id) {
            return false;
        }
    }
    false
}

/// The XInput user index in an SDL XInput path: `XInput#1` -> 1.
pub fn xinput_user_index(path: &str) -> Option<u8> {
    path.strip_prefix("XInput#")?.parse().ok()
}

/// The XInput user index an XUSB LED state shows (`XINPUT_LED_1..4`, steady or after a blink),
/// or `None` while the LED shows no player (off, blinking, cycling).
pub fn user_index_from_led(led: u8) -> Option<u8> {
    match led {
        2..=5 => Some(led - 2),
        6..=9 => Some(led - 6),
        _ => None,
    }
}

/// One pad behind an XUSB device interface (XInput's own view of a controller).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct XusbPad {
    pub vid: u16,
    pub pid: u16,
    /// The XInput user index its LED shows, if any.
    pub user_index: Option<u8>,
    /// Whether the interface's device sits under a virtual-gamepad driver.
    pub is_virtual: bool,
}

/// Whether XInput user `index`, which SDL reports with `vid`/`pid`, is a virtual pad. The pad
/// whose LED shows that index decides; without one, it is virtual only when every pad with the
/// same VID/PID and no LED index is. Anything unmatched counts as real.
pub fn is_virtual_xinput(index: u8, vid: u16, pid: u16, pads: &[XusbPad]) -> bool {
    let same = |p: &&XusbPad| p.vid == vid && p.pid == pid;
    if let Some(pad) = pads.iter().filter(same).find(|p| p.user_index == Some(index)) {
        return pad.is_virtual;
    }
    let mut unassigned = pads.iter().filter(same).filter(|p| p.user_index.is_none()).peekable();
    unassigned.peek().is_some() && unassigned.all(|p| p.is_virtual)
}

/// Whether the pad at SDL path `path` (reported with `vid`/`pid`) is a virtual-gamepad driver's.
#[cfg(windows)]
pub fn is_virtual_path(path: &str, vid: u16, pid: u16) -> bool {
    if let Some(index) = xinput_user_index(path) {
        return is_virtual_xinput(index, vid, pid, &crate::xusb::pads());
    }
    is_virtual_interface(path)
}

/// Whether the device behind interface path `path` sits under a virtual-gamepad driver.
#[cfg(windows)]
pub fn is_virtual_interface(path: &str) -> bool {
    instance_id_from_path(path).is_some_and(|id| is_virtual_chain(&chain(&id)))
}

/// `id` and its ancestors' instance ids, nearest first.
#[cfg(windows)]
fn chain(id: &str) -> Vec<String> {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        CM_Get_Device_IDW, CM_Get_Parent, CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW, CR_SUCCESS, MAX_DEVICE_ID_LEN,
    };

    let mut ids = vec![id.to_owned()];
    let wide: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
    let mut node = 0u32;
    // SAFETY: `wide` is NUL-terminated and outlives the call; `node` is a valid out pointer.
    if unsafe { CM_Locate_DevNodeW(&mut node, wide.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) } != CR_SUCCESS {
        return ids;
    }
    for _ in 0..32 {
        let mut parent = 0u32;
        // SAFETY: `parent` is a valid out pointer; `node` came from cfgmgr32.
        if unsafe { CM_Get_Parent(&mut parent, node, 0) } != CR_SUCCESS {
            break;
        }
        let mut buf = [0u16; MAX_DEVICE_ID_LEN as usize + 1];
        // SAFETY: `buf` holds `buf.len()` u16s, including room for the NUL.
        if unsafe { CM_Get_Device_IDW(parent, buf.as_mut_ptr(), buf.len() as u32, 0) } != CR_SUCCESS {
            break;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        ids.push(String::from_utf16_lossy(&buf[..len]));
        node = parent;
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usb_hid_path_to_instance_id() {
        let path = r"\\?\HID#VID_054C&PID_0CE6&MI_03#7&1a2b3c&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        assert_eq!(instance_id_from_path(path).as_deref(), Some(r"HID\VID_054C&PID_0CE6&MI_03\7&1a2b3c&0&0000"));
    }

    #[test]
    fn bluetooth_hid_path_to_instance_id() {
        let path = r"\\?\hid#{00001124-0000-1000-8000-00805f9b34fb}_vid&0002054c_pid&0ce6#9&abc&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        assert_eq!(
            instance_id_from_path(path).as_deref(),
            Some(r"hid\{00001124-0000-1000-8000-00805f9b34fb}_vid&0002054c_pid&0ce6\9&abc&0&0000")
        );
    }

    #[test]
    fn non_interface_paths_have_no_instance() {
        assert_eq!(instance_id_from_path("XInput#0"), None);
        assert_eq!(instance_id_from_path(""), None);
        assert_eq!(instance_id_from_path(r"\\?\HID#{4d1e55b2-f16f-11cf-88cb-001111000030}"), None);
    }

    #[test]
    fn virtual_instances() {
        assert!(is_virtual_instance(r"ROOT\VIBESHINEVIRTUALGAMEPAD\0000"));
        assert!(is_virtual_instance(r"root\system\0001"));
        assert!(is_virtual_instance(r"SWD\VIGEMBUS\1"));
        assert!(is_virtual_instance(r"Nefarius\ViGEmBus\Gen1"));
        assert!(is_virtual_instance(r"HID\VIBESHINEVIRTUALGAMEPAD&COL01\1&2"));
    }

    #[test]
    fn real_usb_dualsense_chain_passes_its_root_enumerated_hal() {
        // Read from the dev desktop's USB DualSense.
        let chain = [
            r"HID\VID_054C&PID_0CE6&MI_03\8&170BFC9B&0&0000",
            r"USB\VID_054C&PID_0CE6&MI_03\7&9452079&1&0003",
            r"USB\VID_054C&PID_0CE6\6&3365fbaf&0&8",
            r"USB\ROOT_HUB30\5&2bce96aa&0&0",
            r"PCI\VEN_1022&DEV_43EE&SUBSYS_11421B21&REV_00\4&20e120c7&0&000A",
            r"ACPI\PNP0A08\0",
            r"ACPI_HAL\PNP0C08\0",
            r"ROOT\ACPI_HAL\0000",
            r"HTREE\ROOT\0",
        ];
        assert!(!is_virtual_chain(&chain));
    }

    #[test]
    fn virtual_chains() {
        let ours = [r"HID\VID_054C&PID_0CE6\9&1&0&0000", r"ROOT\VIBESHINEVIRTUALGAMEPAD\0000", r"HTREE\ROOT\0"];
        assert!(is_virtual_chain(&ours));
        let vigem = [r"USB\VID_045E&PID_028E\1&2&3", r"ROOT\SYSTEM\0001", r"HTREE\ROOT\0"];
        assert!(is_virtual_chain(&vigem));
        assert!(!is_virtual_chain::<&str>(&[]));
    }

    #[test]
    fn xusb_interface_paths_to_instance_ids() {
        // Read from the dev desktop: our virtual Xbox Series (xinputhid) and the Razer pad (xusb22).
        let ours = r"\\?\HID#VID_045E&PID_0B12&IG_00#2&140e42c1&0&0000#{ec87f1e3-c13b-4100-b5f7-8b84d54260cb}";
        assert_eq!(instance_id_from_path(ours).as_deref(), Some(r"HID\VID_045E&PID_0B12&IG_00\2&140e42c1&0&0000"));
        let razer = r"\\?\USB#VID_045E&PID_028E&REV_0110#01#{ec87f1e3-c13b-4100-b5f7-8b84d54260cb}";
        assert_eq!(instance_id_from_path(razer).as_deref(), Some(r"USB\VID_045E&PID_028E&REV_0110\01"));
    }

    #[test]
    fn observed_xusb_chains() {
        let ours = [
            r"HID\VID_045E&PID_0B12&IG_00\2&140E42C1&0&0000",
            r"HID\VID_045E&PID_0B12&IG_00\1&2510ced4&0&VibeshineGamepad0",
            r"ROOT\VIBESHINEVIRTUALGAMEPAD\0000",
            r"HTREE\ROOT\0",
        ];
        assert!(is_virtual_chain(&ours));
        // A Razer keyboard's built-in XInput pad: an XUSB function of a real USB device.
        let razer = [
            r"USB\VID_045E&PID_028E&REV_0110\01",
            r"USB\VID_1532&PID_02D0&MI_01\7&cf979d5&0&0001",
            r"USB\VID_1532&PID_02D0\PM2539G032005260000000",
            r"USB\ROOT_HUB30\5&2bce96aa&0&0",
            r"PCI\VEN_1022&DEV_43EE&SUBSYS_11421B21&REV_00\4&20e120c7&0&000A",
            r"ACPI\PNP0A08\0",
            r"ROOT\ACPI_HAL\0000",
            r"HTREE\ROOT\0",
        ];
        assert!(!is_virtual_chain(&razer));
    }

    #[test]
    fn xinput_paths() {
        assert_eq!(xinput_user_index("XInput#0"), Some(0));
        assert_eq!(xinput_user_index("XInput#3"), Some(3));
        assert_eq!(xinput_user_index(r"\\?\HID#VID_054C&PID_0CE6#1#{x}"), None);
    }

    #[test]
    fn led_states() {
        assert_eq!(user_index_from_led(6), Some(0));
        assert_eq!(user_index_from_led(9), Some(3));
        assert_eq!(user_index_from_led(3), Some(1));
        for led in [0, 1, 10, 13, 14] {
            assert_eq!(user_index_from_led(led), None);
        }
    }

    // Observed: Razer pad 046D/0000 at LED 6 (XInput#0), virtual Xbox Series 045E/0B12 at LED 7.
    const RAZER: XusbPad = XusbPad { vid: 0x046d, pid: 0x0000, user_index: Some(0), is_virtual: false };
    const OURS: XusbPad = XusbPad { vid: 0x045e, pid: 0x0b12, user_index: Some(1), is_virtual: true };

    #[test]
    fn xinput_slots_follow_their_led() {
        let pads = [RAZER, OURS];
        assert!(!is_virtual_xinput(0, 0x046d, 0x0000, &pads));
        assert!(is_virtual_xinput(1, 0x045e, 0x0b12, &pads));
        // A real Xbox Series with the same VID/PID as ours, told apart by its LED.
        let real = XusbPad { user_index: Some(2), is_virtual: false, ..OURS };
        assert!(!is_virtual_xinput(2, 0x045e, 0x0b12, &[RAZER, OURS, real]));
        assert!(is_virtual_xinput(1, 0x045e, 0x0b12, &[RAZER, OURS, real]));
    }

    #[test]
    fn xinput_slots_without_led_fall_back_to_vid_pid() {
        let ours = XusbPad { user_index: None, ..OURS };
        assert!(is_virtual_xinput(1, 0x045e, 0x0b12, &[RAZER, ours]));
        let real = XusbPad { is_virtual: false, ..ours };
        assert!(!is_virtual_xinput(1, 0x045e, 0x0b12, &[RAZER, ours, real]));
        // Nothing matches: real.
        assert!(!is_virtual_xinput(3, 0x045e, 0x02ea, &[RAZER, OURS]));
        assert!(!is_virtual_xinput(0, 0x045e, 0x0b12, &[]));
    }

    #[test]
    fn real_instances() {
        assert!(!is_virtual_instance(r"HID\VID_054C&PID_0CE6&MI_03\7&1A2B&0&0000"));
        assert!(!is_virtual_instance(r"USB\VID_054C&PID_0CE6\5&2B3C&0&2"));
        assert!(!is_virtual_instance(r"USB\ROOT_HUB30\4&1&0&0"));
        assert!(!is_virtual_instance(r"HTREE\ROOT\0"));
        assert!(!is_virtual_instance(r"BTHENUM\{00001124-0000-1000-8000-00805F9B34FB}_VID&0002054C_PID&0CE6\8&1"));
    }
}
