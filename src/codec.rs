//! Payload parsers for the commands this crate sends.

use crate::error::{Error, Result};
use crate::ids::DeviceModel;
use crate::ids::command;
use crate::types::{
    Battery, Card, Charge, DeleteOutcome, DeviceClock, Identity, Recording, Settings, WallTime,
};

fn malformed(command: u16) -> Error {
    Error::Malformed { command }
}

fn byte_at(body: &[u8], index: usize, command: u16) -> Result<u8> {
    body.get(index).copied().ok_or_else(|| malformed(command))
}

fn slice_at(body: &[u8], start: usize, end: usize, command: u16) -> Result<&[u8]> {
    body.get(start..end).ok_or_else(|| malformed(command))
}

fn be_u32_at(body: &[u8], index: usize, command: u16) -> Result<u32> {
    let bytes = slice_at(body, index, index + 4, command)?;
    let array: [u8; 4] = bytes.try_into().map_err(|_| malformed(command))?;
    Ok(u32::from_be_bytes(array))
}

pub(crate) fn parse_identity(model: DeviceModel, body: &[u8]) -> Result<Identity> {
    if !(17..=20).contains(&body.len()) {
        return Err(malformed(command::GET_DEVICE_INFO));
    }
    if model == DeviceModel::H1e
        && body
            .get(17..)
            .is_some_and(|tail| tail.iter().any(|byte| *byte != 0))
    {
        return Err(malformed(command::GET_DEVICE_INFO));
    }
    let serial_end = if model == DeviceModel::H1e {
        17
    } else {
        body.len()
    };
    let serial = c_string(slice_at(body, 4, serial_end, command::GET_DEVICE_INFO)?)
        .map_err(|_| malformed(command::GET_DEVICE_INFO))?;
    if serial.is_empty() {
        return Err(malformed(command::GET_DEVICE_INFO));
    }
    let version_number = be_u32_at(body, 0, command::GET_DEVICE_INFO)?;
    Ok(Identity {
        model,
        version_number,
        version: format!(
            "{}.{}.{}",
            byte_at(body, 1, command::GET_DEVICE_INFO)?,
            byte_at(body, 2, command::GET_DEVICE_INFO)?,
            byte_at(body, 3, command::GET_DEVICE_INFO)?
        ),
        serial,
    })
}

pub(crate) fn parse_clock(body: &[u8]) -> Result<DeviceClock> {
    if body.len() != 7 || body.iter().any(|byte| !bcd_byte(*byte)) {
        return Err(Error::Malformed {
            command: command::GET_DEVICE_TIME,
        });
    }
    if body.iter().all(|byte| *byte == 0) {
        return Ok(DeviceClock::Unknown);
    }
    let digits: String = body.iter().map(|byte| format!("{byte:02x}")).collect();
    let year: u16 = digits
        .get(0..4)
        .ok_or_else(malformed_time)?
        .parse()
        .map_err(|_| malformed_time())?;
    let month: u8 = digits
        .get(4..6)
        .ok_or_else(malformed_time)?
        .parse()
        .map_err(|_| malformed_time())?;
    let day: u8 = digits
        .get(6..8)
        .ok_or_else(malformed_time)?
        .parse()
        .map_err(|_| malformed_time())?;
    let hour: u8 = digits
        .get(8..10)
        .ok_or_else(malformed_time)?
        .parse()
        .map_err(|_| malformed_time())?;
    let minute: u8 = digits
        .get(10..12)
        .ok_or_else(malformed_time)?
        .parse()
        .map_err(|_| malformed_time())?;
    let second: u8 = digits
        .get(12..14)
        .ok_or_else(malformed_time)?
        .parse()
        .map_err(|_| malformed_time())?;
    Ok(DeviceClock::Set(WallTime::new(
        year, month, day, hour, minute, second,
    )?))
}

pub(crate) fn encode_clock(time: WallTime) -> [u8; 7] {
    let text = format!(
        "{:04}{:02}{:02}{:02}{:02}{:02}",
        time.year(),
        time.month(),
        time.day(),
        time.hour(),
        time.minute(),
        time.second()
    );
    let bytes = text.as_bytes();
    let mut out = [0u8; 7];
    for (slot, pair) in out.iter_mut().zip(bytes.as_chunks::<2>().0) {
        let high = pair.first().copied().unwrap_or(b'0').saturating_sub(b'0');
        let low = pair.get(1).copied().unwrap_or(b'0').saturating_sub(b'0');
        *slot = (high << 4) | low;
    }
    out
}

pub(crate) fn parse_file_count(body: &[u8]) -> Result<u32> {
    let bytes: [u8; 4] = body.try_into().map_err(|_| Error::Malformed {
        command: command::GET_FILE_COUNT,
    })?;
    Ok(u32::from_be_bytes(bytes))
}

pub(crate) fn parse_ack(command_id: u16, body: &[u8]) -> Result<()> {
    if body.len() != 1 || body.first() != Some(&0) {
        return Err(Error::Malformed {
            command: command_id,
        });
    }
    Ok(())
}

pub(crate) fn parse_delete(body: &[u8]) -> Result<DeleteOutcome> {
    match body {
        [0] => Ok(DeleteOutcome::Deleted),
        [1] => Ok(DeleteOutcome::Missing),
        _ => Err(Error::Malformed {
            command: command::DELETE_FILE,
        }),
    }
}

pub(crate) fn parse_settings(body: &[u8]) -> Result<Settings> {
    // A P1 can return a fifth word. The first four words keep the same offsets.
    if !matches!(body.len(), 8 | 12 | 16 | 20) {
        return Err(Error::Malformed {
            command: command::GET_SETTINGS,
        });
    }
    Ok(Settings {
        auto_record: byte_at(body, 3, command::GET_SETTINGS)? == 1,
        auto_play: byte_at(body, 7, command::GET_SETTINGS)? == 1,
        notification: (body.len() >= 12)
            .then(|| byte_at(body, 11, command::GET_SETTINGS).ok() == Some(1)),
        bluetooth_tone: (body.len() >= 16)
            .then(|| byte_at(body, 15, command::GET_SETTINGS).ok() != Some(1)),
    })
}

pub(crate) fn encode_auto_record(enabled: bool) -> [u8; 8] {
    [0, 0, 0, if enabled { 1 } else { 2 }, 0, 0, 0, 0]
}

pub(crate) fn parse_card(body: &[u8]) -> Result<Card> {
    if !(12..=28).contains(&body.len()) {
        return Err(Error::Malformed {
            command: command::GET_CARD_INFO,
        });
    }
    let free_mib = be_u32_at(body, 0, command::GET_CARD_INFO)?;
    let capacity_mib = be_u32_at(body, 4, command::GET_CARD_INFO)?;
    let status_raw = be_u32_at(body, 8, command::GET_CARD_INFO)?;
    if free_mib > capacity_mib {
        return Err(Error::Malformed {
            command: command::GET_CARD_INFO,
        });
    }
    Ok(Card {
        free_mib,
        capacity_mib,
        status_raw,
    })
}

pub(crate) fn parse_battery(body: &[u8]) -> Result<Battery> {
    if body.len() != 2 && body.len() != 6 {
        return Err(Error::Malformed {
            command: command::GET_BATTERY_STATUS,
        });
    }
    let state = match byte_at(body, 0, command::GET_BATTERY_STATUS)? {
        0 => Charge::Idle,
        1 => Charge::Charging,
        2 => Charge::Full,
        other => Charge::Other(other),
    };
    let voltage_raw = if body.len() == 6 {
        Some(be_u32_at(body, 2, command::GET_BATTERY_STATUS)?)
    } else {
        None
    };
    Ok(Battery {
        state,
        level: byte_at(body, 1, command::GET_BATTERY_STATUS)?,
        voltage_raw,
    })
}

pub(crate) fn parse_recording_name(body: &[u8]) -> Result<Option<String>> {
    if body.is_empty() {
        return Ok(None);
    }
    let name = c_string(body).map_err(|_| Error::Malformed {
        command: command::GET_RECORDING_FILE,
    })?;
    if !is_device_filename(&name, DeviceModel::Unknown) {
        return Err(Error::Malformed {
            command: command::GET_RECORDING_FILE,
        });
    }
    Ok(Some(name))
}

/// Incremental catalog parser. Feed each command-4 body in order.
pub(crate) struct ListCursor {
    model: DeviceModel,
    files: Vec<Recording>,
    header_count: Option<u32>,
    header_done: bool,
    tail: Vec<u8>,
}

impl ListCursor {
    pub(crate) fn new(model: DeviceModel) -> Self {
        Self {
            model,
            files: Vec::new(),
            header_count: None,
            header_done: false,
            tail: Vec::new(),
        }
    }

    pub(crate) fn files(&self) -> &[Recording] {
        &self.files
    }

    pub(crate) fn header_count(&self) -> Option<u32> {
        self.header_count
    }

    pub(crate) fn tail_len(&self) -> usize {
        self.tail.len()
    }

    pub(crate) fn push(&mut self, chunk: &[u8]) -> Result<()> {
        let mut work = Vec::with_capacity(self.tail.len() + chunk.len());
        work.extend_from_slice(&self.tail);
        work.extend_from_slice(chunk);
        let mut pos = 0usize;
        if !self.header_done {
            if work.len() < 2 {
                self.tail = work;
                return Ok(());
            }
            if work.first() == Some(&0xff) && work.get(1) == Some(&0xff) {
                if work.len() < 6 {
                    self.tail = work;
                    return Ok(());
                }
                self.header_count = Some(be_u32_at(&work, 2, command::GET_FILE_LIST)?);
                pos = 6;
            }
            self.header_done = true;
        }
        while pos + 4 <= work.len() {
            let name_len = u32::from_be_bytes([
                0,
                byte_at(&work, pos + 1, command::GET_FILE_LIST)?,
                byte_at(&work, pos + 2, command::GET_FILE_LIST)?,
                byte_at(&work, pos + 3, command::GET_FILE_LIST)?,
            ]) as usize;
            if !(1..=32).contains(&name_len) {
                return Err(Error::Malformed {
                    command: command::GET_FILE_LIST,
                });
            }
            let entry_len = 4 + name_len + 4 + 6 + 16;
            if pos + entry_len > work.len() {
                break;
            }
            let version = byte_at(&work, pos, command::GET_FILE_LIST)?;
            let name = recording_name(
                slice_at(&work, pos + 4, pos + 4 + name_len, command::GET_FILE_LIST)?,
                self.model,
            )?;
            let length_at = pos + 4 + name_len;
            let bytes = be_u32_at(&work, length_at, command::GET_FILE_LIST)?;
            let sig_at = length_at + 10;
            let mut signature = [0u8; 16];
            signature.copy_from_slice(slice_at(
                &work,
                sig_at,
                sig_at + 16,
                command::GET_FILE_LIST,
            )?);
            if self.files.iter().any(|file| file.name == name) {
                return Err(Error::Malformed {
                    command: command::GET_FILE_LIST,
                });
            }
            self.files.push(Recording {
                name,
                bytes,
                version,
                signature,
            });
            pos += entry_len;
        }
        self.tail = match work.get(pos..) {
            Some(tail) => tail.to_vec(),
            None => Vec::new(),
        };
        Ok(())
    }
}

impl Recording {
    /// Build a recording handle from a file name and a length.
    ///
    /// The catalog fields `version` and `signature` stay zero.
    /// [`crate::Device::list_recordings`] fills them from the recorder.
    pub fn new(name: impl Into<String>, bytes: u32) -> Result<Self> {
        let name = name.into();
        if !is_device_filename(&name, DeviceModel::Unknown) {
            return Err(Error::InvalidFileName);
        }
        if bytes > crate::ids::MAX_RECORDING_LEN {
            return Err(Error::InvalidLength {
                length: u64::from(bytes),
            });
        }
        Ok(Self {
            name,
            bytes,
            version: 0,
            signature: [0; 16],
        })
    }
}

pub(crate) fn is_device_filename(name: &str, model: DeviceModel) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > model.max_filename_len() {
        return false;
    }
    if name.trim().is_empty() || name == "." || name == ".." {
        return false;
    }
    bytes.iter().all(|byte| {
        (0x20..=0x7e).contains(byte) && *byte != b'\\' && *byte != b'/' && *byte != b':'
    })
}

fn recording_name(bytes: &[u8], model: DeviceModel) -> Result<String> {
    let name = c_string(bytes).map_err(|_| Error::Malformed {
        command: command::GET_FILE_LIST,
    })?;
    if !is_device_filename(&name, model) {
        return Err(Error::Malformed {
            command: command::GET_FILE_LIST,
        });
    }
    Ok(name)
}

fn c_string(bytes: &[u8]) -> std::result::Result<String, ()> {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    if bytes
        .get(end..)
        .is_some_and(|tail| tail.iter().any(|byte| *byte != 0))
    {
        return Err(());
    }
    let text = bytes.get(..end).ok_or(())?;
    if !text.is_ascii() {
        return Err(());
    }
    Ok(text.iter().map(|byte| char::from(*byte)).collect())
}

fn bcd_byte(byte: u8) -> bool {
    let high = byte >> 4;
    let low = byte & 0x0f;
    high <= 9 && low <= 9
}

fn malformed_time() -> Error {
    Error::Malformed {
        command: command::GET_DEVICE_TIME,
    }
}

#[cfg(test)]
#[path = "codec_tests.rs"]
mod tests;
