use super::*;

fn header(b: &[u8], size: u32) {
    assert_eq!(b.len(), size as usize);
    assert_eq!(&b[0..8], &[size as u8, (size >> 8) as u8, 0, 0, 2, 0, 0, 0]);
}

#[test]
fn ioctl_codes_match_ctl_code() {
    // CTL_CODE(0x22, 0x800, 0, 3) computed by hand.
    assert_eq!(IOCTL_QUERY_INFO, 0x0022_E000);
    assert_eq!(IOCTL_CREATE_CONTROLLER, 0x0022_E004);
    assert_eq!(IOCTL_DESTROY_CONTROLLER, 0x0022_E008);
    assert_eq!(IOCTL_SUBMIT_INPUT_STATE, 0x0022_E00C);
    assert_eq!(IOCTL_POLL_FEEDBACK, 0x0022_E010);
    assert_eq!(IOCTL_SUBMIT_TOUCH_STATE, 0x0022_E014);
    assert_eq!(IOCTL_SUBMIT_MOTION_STATE, 0x0022_E018);
    assert_eq!(IOCTL_SUBMIT_BATTERY_STATE, 0x0022_E01C);
    assert_eq!(IOCTL_SET_STEAM_CONTROLLER_ATTRIBUTES, 0x0022_E020);
}

#[test]
fn steam_attributes_layout() {
    // protocol.h: 80 bytes, build_id at offset 32.
    let b = SteamAttributes::spoofed_current(3).encode();
    header(&b, 80);
    assert_eq!(&b[8..16], &[3, 0, 0, 0, 0x03, 0, 0, 0]);
    assert_eq!(&b[16..24], &[0xFF, 0xFF, 0xFF, 0x7F, 0xFF, 0xFF, 0xFF, 0x7F]);
    assert_eq!(&b[24..80], &[0; 56]);
}

#[test]
fn small_requests_match_static_asserts() {
    header(&query_info_request(), 8);
    let b = controller_id_request(0x0403_0201);
    header(&b, 12);
    assert_eq!(&b[8..12], &[1, 2, 3, 4]);
    let b = create_controller_request(3, Profile::DualSense);
    header(&b, 16);
    assert_eq!(&b[8..16], &[3, 0, 0, 0, 6, 0, 0, 0]);
}

#[test]
fn input_state_layout() {
    let b = InputState {
        controller_id: 1,
        buttons: 0x0012_1001,
        left: [-1, 0x7FFF],
        right: [0x0102, -32768],
        left_trigger: 0xAA,
        right_trigger: 0xBB,
    }
    .encode();
    header(&b, 28);
    assert_eq!(&b[8..12], &[1, 0, 0, 0]);
    assert_eq!(&b[12..16], &[0x01, 0x10, 0x12, 0x00]);
    assert_eq!(&b[16..24], &[0xFF, 0xFF, 0xFF, 0x7F, 0x02, 0x01, 0x00, 0x80]);
    assert_eq!(&b[24..28], &[0xAA, 0xBB, 0, 0]);
}

#[test]
fn touch_motion_battery_layout() {
    let b = TouchState { controller_id: 2, contact: 1, event: TouchEvent::Move, x: 0x1234, y: 0xFFFF, pressure: 7 }
        .encode();
    header(&b, 22);
    assert_eq!(&b[8..22], &[2, 0, 0, 0, 1, 3, 0x34, 0x12, 0xFF, 0xFF, 7, 0, 0, 0]);

    let b = MotionState { controller_id: 0, kind: MotionKind::Gyroscope, milli: [1, -1, 0x0102_0304] }.encode();
    header(&b, 28);
    assert_eq!(&b[12..16], &[2, 0, 0, 0]);
    assert_eq!(&b[16..28], &[1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 4, 3, 2, 1]);

    let b = BatteryRequest { controller_id: 5, percent: 80, state: BatteryState::Charging }.encode();
    header(&b, 16);
    assert_eq!(&b[8..16], &[5, 0, 0, 0, 80, 3, 0, 0]);
}

#[test]
fn profile_bits_and_kinds() {
    assert_eq!(Profile::GenericHid.bit(), 1);
    assert_eq!(Profile::DualSense.bit(), 1 << 5);
    assert_eq!(Profile::SteamController.bit(), 1 << 8);
    for kind in VirtualKind::ALL {
        assert_eq!(Profile::from_kind(kind).kind(), Some(kind));
    }
    assert_eq!(Profile::Xbox360.kind(), None);
    let mask = Profile::XboxSeries.bit() | Profile::DualSense.bit() | Profile::GenericHid.bit();
    assert_eq!(kinds_in_mask(mask), vec![VirtualKind::XboxSeries, VirtualKind::DualSense]);
}

fn info_bytes(min: u16, max: u16, slots: u32, counters: u32) -> Vec<u8> {
    let mut b = vec![28, 0, 0, 0, 2, 0, 0, 0];
    b.extend(min.to_le_bytes());
    b.extend(max.to_le_bytes());
    b.extend(0x1F8u32.to_le_bytes());
    b.extend(0x1Fu32.to_le_bytes());
    b.extend(slots.to_le_bytes());
    b.extend(counters.to_le_bytes());
    b
}

#[test]
fn query_info_accepts_a_protocol_2_device() {
    let info = QueryInfo::decode(&info_bytes(1, 2, 16, 0)).unwrap();
    assert_eq!(
        info,
        QueryInfo { min_version: 1, max_version: 2, profiles: 0x1F8, features: 0x1F, max_controllers: 16 }
    );
}

#[test]
fn query_info_rejects_other_generations() {
    let bad = [
        info_bytes(3, 3, 16, 0),
        info_bytes(1, 1, 16, 0),
        info_bytes(2, 2, 0, 0),
        info_bytes(2, 2, 17, 0),
        info_bytes(2, 2, 16, 1),
        info_bytes(2, 2, 16, 0)[..27].to_vec(),
    ];
    for b in bad {
        assert_eq!(QueryInfo::decode(&b), Err(VpadError::RevisionMismatch), "{b:?}");
    }
    let mut wrong_version = info_bytes(2, 2, 16, 0);
    wrong_version[4] = 1;
    assert_eq!(QueryInfo::decode(&wrong_version), Err(VpadError::RevisionMismatch));
}

pub(crate) fn event(slot: u32, ty: u16, size: u16, payload: &[u8]) -> Vec<u8> {
    let mut b = vec![48, 0, 0, 0, 2, 0, 0, 0];
    b.extend(slot.to_le_bytes());
    b.extend(ty.to_le_bytes());
    b.extend(size.to_le_bytes());
    let mut p = [0u8; 32];
    p[..payload.len()].copy_from_slice(payload);
    b.extend(p);
    b
}

#[test]
fn feedback_decodes_each_type() {
    let d = |ty, size, p: &[u8]| Feedback::decode(&event(1, ty, size, p), 1).unwrap();
    assert_eq!(d(0, 0, &[]), Feedback::None);
    assert_eq!(
        d(1, 8, &[0x34, 0x12, 0xFF, 0xFF, 1, 2, 3, 0]),
        Feedback::Generic { low: 0x1234, high: 0xFFFF, rgb: Some([1, 2, 3]) }
    );
    assert_eq!(d(3, 8, &[1, 0, 2, 0, 9, 9, 9, 0]), Feedback::Generic { low: 1, high: 2, rgb: None });
    assert_eq!(
        d(4, 8, &[1, 0, 2, 0, 3, 0, 4, 0]),
        Feedback::XboxRumble { low: 1, high: 2, left_trigger: 3, right_trigger: 4 }
    );
    let mut ps = vec![0x00, 0x80, 0x00, 0x40, 10, 20, 30, 0x0F, 0x15, 2];
    ps.extend([0x02, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    ps.extend([0x26, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20]);
    assert_eq!(ps.len(), 32);
    assert_eq!(
        d(5, 32, &ps),
        Feedback::PlayStation {
            low: 0x8000,
            high: 0x4000,
            rgb: [10, 20, 30],
            valid: 0x0F,
            player_leds: 0x15,
            mic_led: 2,
            left: TriggerProgram { mode: 2, params: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10] },
            right: TriggerProgram { mode: 0x26, params: [11, 12, 13, 14, 15, 16, 17, 18, 19, 20] },
        }
    );
    let mut haptic = [0u8; 16];
    haptic[0] = 3;
    haptic[4..7].copy_from_slice(&[0x80, 1, 2]);
    let Feedback::SteamHaptic { len: 3, report } = d(6, 16, &haptic) else { panic!() };
    assert_eq!(&report[..3], &[0x80, 1, 2]);
    let Feedback::SteamSettings { command: 0x87, count: 1, triples } = d(7, 32, &[0x87, 1, 0, 0, 0, 9, 8, 7])
    else {
        panic!()
    };
    assert_eq!(&triples[..3], &[9, 8, 7]);
    let Feedback::RawOutputReport { operation: 1, report_id: 5, len: 2, data } = d(2, 16, &[1, 5, 2, 0, 0xAB])
    else {
        panic!()
    };
    assert_eq!(data[0], 0xAB);
}

#[test]
fn feedback_validation_matches_client_cpp() {
    let invalid = Err(VpadError::Win32(win32::ERROR_INVALID_DATA));
    let ok = event(1, 4, 8, &[]);
    assert!(Feedback::decode(&ok, 1).is_ok());
    assert_eq!(Feedback::decode(&ok, 2), invalid, "another slot");
    assert_eq!(Feedback::decode(&ok[..47], 1), invalid, "short read");
    assert_eq!(Feedback::decode(&event(1, 4, 16, &[]), 1), invalid, "size disagrees with type");
    assert_eq!(Feedback::decode(&event(1, 8, 8, &[]), 1), invalid, "unknown type");
    assert_eq!(Feedback::decode(&event(1, 5, 33, &[]), 1), invalid, "oversized payload");
    let mut bad_header = ok.clone();
    bad_header[6] = 1;
    assert_eq!(Feedback::decode(&bad_header, 1), invalid, "reserved header word");
    let mut bad_size = ok;
    bad_size[0] = 40;
    assert_eq!(Feedback::decode(&bad_size, 1), invalid, "header size");
}

#[test]
fn errors_map_like_client_cpp() {
    use win32::*;
    assert_eq!(map_error(ERROR_INVALID_USER_BUFFER), VpadError::RevisionMismatch);
    assert_eq!(map_error(ERROR_REVISION_MISMATCH), VpadError::RevisionMismatch);
    assert_eq!(map_error(ERROR_BUSY), VpadError::Busy);
    assert_eq!(map_error(ERROR_DEVICE_REMOVED), VpadError::DeviceRemoved);
    assert_eq!(map_error(ERROR_NOT_FOUND), VpadError::NotFound);
    assert_eq!(map_error(ERROR_NOT_SUPPORTED), VpadError::NotSupported);
    assert_eq!(map_error(5), VpadError::Win32(5));
    assert_eq!(map_connect_error(ERROR_NOT_FOUND), VpadError::NotInstalled);
    assert_eq!(map_connect_error(ERROR_INVALID_USER_BUFFER), VpadError::RevisionMismatch);
}
