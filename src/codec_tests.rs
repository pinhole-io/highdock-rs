use super::*;

fn info_body(serial: &str) -> Vec<u8> {
    let mut body = vec![0x00, 0x06, 0x03, 0x00];
    body.extend_from_slice(serial.as_bytes());
    body.resize(17, 0);
    body
}

#[test]
fn identity_reads_h1e_version_and_serial() {
    let identity = parse_identity(DeviceModel::H1e, &info_body("ABC123")).unwrap();
    assert_eq!(identity.version, "6.3.0");
    assert_eq!(identity.version_number, 393_984);
    assert_eq!(identity.serial, "ABC123");
}

#[test]
fn h1e_rejects_nonzero_bytes_after_the_serial_field() {
    let mut body = info_body("ABC123");
    body.push(1);
    assert!(parse_identity(DeviceModel::H1e, &body).is_err());
}

#[test]
fn clock_decodes_bcd_and_the_zero_sentinel() {
    let clock = parse_clock(&[0x20, 0x26, 0x11, 0x23, 0x08, 0x04, 0x05]).unwrap();
    let DeviceClock::Set(time) = clock else {
        panic!("expected a set clock");
    };
    assert_eq!(
        (
            time.year(),
            time.month(),
            time.day(),
            time.hour(),
            time.minute(),
            time.second()
        ),
        (2026, 11, 23, 8, 4, 5)
    );
    assert_eq!(parse_clock(&[0; 7]).unwrap(), DeviceClock::Unknown);
    assert!(parse_clock(&[0x20, 0x26, 0x11, 0x23, 0x08, 0x04, 0x1a]).is_err());
}

#[test]
fn wall_time_rejects_a_missing_leap_day() {
    assert!(WallTime::new(2024, 2, 29, 0, 0, 0).is_ok());
    assert!(WallTime::new(2023, 2, 29, 0, 0, 0).is_err());
    assert!(WallTime::new(1900, 2, 29, 0, 0, 0).is_err());
    assert!(WallTime::new(2000, 2, 29, 0, 0, 0).is_ok());
}

#[test]
fn settings_card_and_battery_match_the_reference_layout() {
    let settings = parse_settings(&[0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0]).unwrap();
    assert!(settings.auto_record);
    assert!(!settings.auto_play);
    assert_eq!(settings.notification, Some(true));
    assert_eq!(settings.bluetooth_tone, Some(true));
    assert_eq!(encode_auto_record(false), [0, 0, 0, 2, 0, 0, 0, 0]);
    let p1 = parse_settings(&[0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 2]).unwrap();
    assert!(p1.auto_record);
    assert!(!p1.auto_play);
    assert_eq!(p1.notification, Some(true));
    assert_eq!(p1.bluetooth_tone, Some(true));

    let card = parse_card(&{
        let mut body = Vec::new();
        body.extend_from_slice(&10u32.to_be_bytes());
        body.extend_from_slice(&64u32.to_be_bytes());
        body.extend_from_slice(&0u32.to_be_bytes());
        body
    })
    .unwrap();
    assert_eq!(card.used_mib(), 54);

    let battery = parse_battery(&[1, 80, 0, 0, 0x10, 0x68]).unwrap();
    assert_eq!(battery.state, Charge::Charging);
    assert_eq!(battery.level, 80);
    assert_eq!(battery.voltage_raw, Some(0x1068));
}

fn entry(name: &str, len: u32) -> Vec<u8> {
    let mut body = vec![5, 0, 0, name.len() as u8];
    body.extend_from_slice(name.as_bytes());
    body.extend_from_slice(&len.to_be_bytes());
    body.extend_from_slice(&[0; 6]);
    body.extend_from_slice(&[0x11; 16]);
    body
}

#[test]
fn listing_accepts_a_header_split_across_pushes() {
    let mut cursor = ListCursor::new(DeviceModel::H1e);
    let mut first = vec![0xff, 0xff];
    first.extend_from_slice(&2u32.to_be_bytes());
    first.extend_from_slice(&entry("a.hda", 4));
    let split = 8;
    cursor.push(&first[..split]).unwrap();
    cursor.push(&first[split..]).unwrap();
    cursor.push(&entry("b.hda", 8)).unwrap();
    assert_eq!(cursor.header_count(), Some(2));
    assert_eq!(cursor.files().len(), 2);
    assert_eq!(cursor.files()[1].bytes, 8);
    assert_eq!(cursor.tail_len(), 0);
}

#[test]
fn recording_new_rejects_a_path() {
    assert!(Recording::new("../note.hda", 4).is_err());
    assert_eq!(Recording::new("note.hda", 4).unwrap().bytes, 4);
}

#[test]
fn listing_rejects_a_name_length_over_32() {
    let mut cursor = ListCursor::new(DeviceModel::P1);
    let err = cursor.push(&[1, 0, 0, 33]).unwrap_err();
    assert!(matches!(err, Error::Malformed { .. }));
}
