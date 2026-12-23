// SPDX-License-Identifier: MIT
//! BLE link between a display and its relay, version 1 (development draft).
//!
//! The relay is the GATT server. A display connects, encrypts with its bond and runs exchanges on one characteristic:
//! it writes a [`Request`] and then reads the [`Response`] to that request. Messages use the same Postcard subset as
//! application records but are versioned separately and never travel beyond the BLE link. See `docs/link.md`.
use alloc::vec::Vec;

use crate::{
    DeviceId, Error,
    wire::{Reader, varint},
};

pub const LINK_VERSION: u8 = 1;
/// Largest request or response, which is the largest ATT attribute value.
pub const MAX_LINK_BYTES: usize = 512;
/// Primary service, advertised by every relay as 128-bit service data.
pub const SERVICE_UUID: &str = "735b73de-276c-480c-b034-1d5372caf219";
/// The exchange characteristic: write a request, then read its response. Requires an authenticated, encrypted link.
pub const EXCHANGE_UUID: &str = "9709b08c-00b3-4fb4-b79b-8535f8e50f85";
/// Service data flag: the relay currently accepts one new display.
pub const ADVERTISE_ENROLLING: u8 = 0x01;
pub const MAX_MODEL_BYTES: usize = 16;
pub const MAX_FIRMWARE_BYTES: usize = 32;
/// Largest frame data in one [`Response::Chunk`], so the whole response stays within [`MAX_LINK_BYTES`].
pub const MAX_CHUNK_BYTES: usize = 480;
/// Largest compressed frame stream a relay may offer.
pub const MAX_STREAM_BYTES: u32 = 256 * 1024;
/// Seconds a display keeps a firmware transfer going without a new chunk, reconnecting after a dropped link or waiting
/// while the relay answers busy. Then it gives the update up until a later check-in.
pub const FIRMWARE_RESUME_S: u64 = 60;
/// Seconds a relay keeps a display's firmware turn after its last offer or chunk. Longer than [`FIRMWARE_RESUME_S`], so
/// a display that resumes finds its turn still held.
pub const FIRMWARE_TURN_S: u64 = 90;
const _: () = assert!(FIRMWARE_TURN_S > FIRMWARE_RESUME_S);

const HELLO: u8 = 0;
const SYNC: u8 = 1;
const FETCH: u8 = 2;
const STORED: u8 = 3;
const FIRMWARE: u8 = 4;
const FIRMWARE_FETCH: u8 = 5;
const SETTINGS: u8 = 6;
const POWER_TIMES: u8 = 7;
const WELCOME: u8 = 0;
const REJECTED: u8 = 1;
const OFFER: u8 = 2;
const CURRENT: u8 = 3;
const CHUNK: u8 = 4;
const ACK: u8 = 5;
const FIRMWARE_OFFER: u8 = 6;
const FIRMWARE_BUILD_OFFER: u8 = 7;
const SETTINGS_RECORD: u8 = 8;

/// Service data that a relay advertises under [`SERVICE_UUID`]: link version, then flags.
pub fn advertisement(enrolling: bool) -> [u8; 2] {
    [LINK_VERSION, if enrolling { ADVERTISE_ENROLLING } else { 0 }]
}

/// Whether advertised service data comes from a compatible relay and, if so, whether it is enrolling.
pub fn parse_advertisement(data: &[u8]) -> Option<bool> {
    match data {
        [LINK_VERSION, flags, ..] => Some(flags & ADVERTISE_ENROLLING != 0),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Request<'a> {
    /// First request of every connection.
    Hello(Hello<'a>),
    /// After `Welcome { Known }`: which frame should the display hold?
    Sync,
    /// Frame data of the offered revision, from a byte offset in its compressed stream.
    Fetch { revision: u64, offset: u32 },
    /// The display verified and durably stored this frame, or adopted the revision for identical pixels.
    Stored(FrameState),
    /// After `Welcome { Known }`: is there display firmware on offer? Answered with `Firmware` or `Current`.
    Firmware,
    /// Bytes of the offered firmware package, named by its SHA-256, from a byte offset. Answered with `Chunk`.
    FirmwareFetch { digest: [u8; 32], offset: u32 },
    /// After a `Welcome` that names settings the display does not hold: send them. Answered with `Settings`.
    Settings,
    /// After `Welcome { Known }`: when this display's power last changed. Answered with `Ack`. A relay that does not
    /// know the request refuses it, which changes nothing.
    PowerTimes(PowerTimes),
}

/// When a display's power last changed, in UTC seconds by its own clock. A time is absent when it is unknown, such as
/// after a change the display did not see or while its clock was not set.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PowerTimes {
    /// Since when it runs on battery. Absent on external power.
    pub battery_since: Option<u64>,
    /// When the battery was first full after external power last came. Kept on battery power.
    pub full: Option<u64>,
}

/// A display's identity, capabilities and state, sent at every check-in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Hello<'a> {
    pub display: DeviceId,
    pub model: &'a str,
    pub firmware: &'a str,
    /// The ELF SHA-256 in the running image's application descriptor: a new value for every build, whatever its
    /// version.
    pub build: Option<[u8; 32]>,
    pub width: u16,
    pub height: u16,
    /// Canonical pixel format ID from the frame contract, 1–3.
    pub format: u8,
    pub features: Features,
    pub start: Start,
    pub battery_mv: Option<u16>,
    /// Where the display's power comes from and whether its battery charges, when the display can tell.
    pub power: Option<Power>,
    /// How strongly the display receives the relay on this link, in dBm (−127 to +20), so the relay sees both ends.
    pub relay_rssi_dbm: Option<i8>,
    /// The verified frame the display holds.
    pub stored: Option<FrameState>,
    /// The frame physically on the panel, after a completed refresh.
    pub applied: Option<FrameState>,
    /// Settings from the relay the display holds, and which fields it overrides locally. Sent by displays that
    /// announce [`Features::SETTINGS`]; encoded only when present, after `applied`.
    pub settings: Option<SettingsState>,
    /// The display's IPv4 address while it serves its maintenance page on station Wi-Fi, so the relay can link to it.
    /// Encoded only when present, after `settings`, which is then written even when absent.
    pub address: Option<[u8; 4]>,
}

/// The display's side of relay settings, reported in `Hello`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SettingsState {
    /// The fingerprint of the relay record the display holds, if any.
    pub fingerprint: Option<[u8; 32]>,
    /// Fields set locally on the display, as a mask of [`crate::settings::Field::bit`].
    pub local: u32,
}

/// The relay's settings for a display, named in `Welcome`, and its settings flags. Values 1 and 2 are one-time
/// requests. Value 4 declares managed settings at every check-in. Other bits are refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SettingsOffer {
    /// The SHA-256 of the encoded record this display should hold.
    pub fingerprint: [u8; 32],
    /// The operator asked this display to drop its local values and inherit every field.
    pub reset_local: bool,
    /// The operator asked this display to enter maintenance after this check-in instead of sleeping.
    pub maintenance: bool,
    /// The relay manages the display's settings. Drop and lock all local values while this flag is set.
    pub managed: bool,
}

const RESET_LOCAL: u8 = 1;
const ENTER_MAINTENANCE: u8 = 2;
/// `Welcome` settings flag for displays with [`Features::MANAGED`]: drop and lock local settings.
pub const WELCOME_MANAGED: u8 = 4;

/// A display's power source and charging state, as its charger reports it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Power {
    /// No external power: running on the battery.
    Battery = 0,
    /// External power, charging the battery.
    Charging = 1,
    /// External power, battery full.
    Charged = 2,
    /// External power without charging: no battery, a charger fault or a temperature limit.
    External = 3,
}

impl Power {
    /// External power is present.
    pub fn external(self) -> bool {
        self != Power::Battery
    }
}

/// Received signal strengths a BLE controller reports; 127 means unavailable.
pub const RSSI_DBM: core::ops::RangeInclusive<i8> = -127..=20;

/// Valid UTC offsets in minutes: POSIX time zones reach 24 hours either way, real ones −12 to +14 hours.
pub const UTC_OFFSET_MIN: core::ops::RangeInclusive<i16> = -1440..=1440;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Features(pub u32);

impl Features {
    pub const BATTERY: u32 = 1;
    pub const BUTTONS: u32 = 2;
    pub const BUZZER: u32 = 4;
    pub const LED: u32 = 8;
    pub const PARTIAL_REFRESH: u32 = 16;
    /// Accepts the relay's UTC offset in `Welcome`. The relay sends it to no other display: older decoders reject
    /// the extra bytes.
    pub const LOCAL_TIME: u32 = 32;
    /// Takes settings from the relay: `Welcome` may name them, and the display may ask with `Settings`. The relay
    /// names them to no other display.
    pub const SETTINGS: u32 = 64;
    /// The display honours the managed settings flag ([`WELCOME_MANAGED`]). Announced together with [`Self::SETTINGS`].
    pub const MANAGED: u32 = 128;

    pub fn has(self, feature: u32) -> bool {
        self.0 & feature != 0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FrameState {
    pub revision: u64,
    pub fingerprint: [u8; 32],
}

/// Why the display is awake.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Start {
    PowerUp = 0,
    Reset = 1,
    Abnormal = 2,
    Timer = 3,
    Button = 4,
    /// Checking in from maintenance, by schedule or on request.
    Maintenance = 5,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Response<'a> {
    Welcome {
        relay: DeviceId,
        status: Status,
        /// The relay's calendar time in milliseconds since the Unix epoch, when its clock is set. A display without
        /// network time may adopt it from its bound relay.
        utc_ms: Option<u64>,
        /// The relay's local time zone offset from UTC in minutes, at this moment and daylight saving included, for
        /// displays that announce [`Features::LOCAL_TIME`]. Encoded only when set or followed by settings; see
        /// [`UTC_OFFSET_MIN`].
        utc_offset_min: Option<i16>,
        /// The relay's settings for this display, for displays that announce [`Features::SETTINGS`]. Encoded only
        /// when present.
        settings: Option<SettingsOffer>,
    },
    Rejected(Reject),
    /// Answer to `Sync`: hold this frame. Identical pixels need no transfer, only `Stored`.
    Offer(FrameOffer),
    /// Answer to `Sync`: keep the frame you have.
    Current,
    /// Answer to `Fetch`: up to [`MAX_CHUNK_BYTES`] of the stream, at least one byte.
    Chunk {
        offset: u32,
        data: &'a [u8],
    },
    /// Answer to `Stored`.
    Ack,
    /// Answer to `Firmware`: a firmware package for this display's model. The display decides whether to take it.
    Firmware(FirmwareOffer<'a>),
    /// Answer to `Settings`: the encoded record of [`crate::settings::DisplaySettings`], at most
    /// [`crate::settings::MAX_SETTINGS_BYTES`].
    Settings(&'a [u8]),
}

/// A display firmware package the relay holds: the version inside, the package length and its SHA-256. The package
/// format is in [`crate::firmware`].
///
/// Without a build this encodes as tag 6, which every display reads. With one it encodes as tag 7, which the relay
/// sends only to displays that report their own build in `Hello`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FirmwareOffer<'a> {
    pub version: &'a str,
    pub bytes: u32,
    pub digest: [u8; 32],
    /// The ELF SHA-256 of the image inside, as in [`Hello::build`].
    pub build: Option<[u8; 32]>,
    /// Development: take this package whenever the running build differs, even if its version is not newer. Needs a
    /// build.
    pub force: bool,
}

/// A frame the relay wants the display to hold: the frame contract's parameters and its zlib stream length.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FrameOffer {
    pub revision: u64,
    pub fingerprint: [u8; 32],
    pub format: u8,
    pub width: u16,
    pub height: u16,
    pub bytes: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Status {
    /// The relay recorded this display during its enrollment window, just now.
    Enrolled = 0,
    /// An existing association.
    Known = 1,
    /// The operator removed this display. It forgets the relay and its bond.
    Removed = 2,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Reject {
    Malformed = 0,
    Unsupported = 1,
    /// Encrypted, but with no association: a display the relay no longer knows.
    Unknown = 2,
    Busy = 3,
    /// The requested revision is no longer on offer. Sync again at the next check-in.
    Stale = 4,
}

fn text(value: &str, limit: usize, emit: &mut impl FnMut(&[u8])) -> Result<(), Error> {
    if value.len() > limit {
        return Err(Error::TooLarge);
    }
    varint(value.len() as u64, emit);
    emit(value.as_bytes());
    Ok(())
}

fn frame(value: Option<FrameState>, emit: &mut impl FnMut(&[u8])) -> Result<(), Error> {
    match value {
        None => emit(&[0]),
        Some(state) => {
            if state.revision == 0 {
                return Err(Error::ZeroRevision);
            }
            emit(&[1]);
            varint(state.revision, emit);
            emit(&state.fingerprint);
        }
    }
    Ok(())
}

fn frame_state(state: FrameState, emit: &mut impl FnMut(&[u8])) -> Result<(), Error> {
    if state.revision == 0 {
        return Err(Error::ZeroRevision);
    }
    varint(state.revision, emit);
    emit(&state.fingerprint);
    Ok(())
}

fn finish(output: Vec<u8>) -> Result<Vec<u8>, Error> {
    if output.len() > MAX_LINK_BYTES {
        return Err(Error::TooLarge);
    }
    Ok(output)
}

pub fn encode_request(request: &Request<'_>) -> Result<Vec<u8>, Error> {
    let mut output = Vec::new();
    let emit = &mut |bytes: &[u8]| output.extend_from_slice(bytes);
    emit(&[LINK_VERSION]);
    match request {
        Request::Hello(hello) => {
            if !(1..=3).contains(&hello.format) || hello.width == 0 || hello.height == 0 {
                return Err(Error::InvalidTag);
            }
            emit(&[HELLO]);
            emit(&hello.display.0);
            text(hello.model, MAX_MODEL_BYTES, emit)?;
            text(hello.firmware, MAX_FIRMWARE_BYTES, emit)?;
            match hello.build {
                None => emit(&[0]),
                Some(build) => {
                    emit(&[1]);
                    emit(&build);
                }
            }
            varint(hello.width.into(), emit);
            varint(hello.height.into(), emit);
            emit(&[hello.format]);
            varint(hello.features.0.into(), emit);
            emit(&[hello.start as u8]);
            match hello.battery_mv {
                None => emit(&[0]),
                Some(mv) => {
                    emit(&[1]);
                    varint(mv.into(), emit);
                }
            }
            match hello.power {
                None => emit(&[0]),
                Some(power) => emit(&[1, power as u8]),
            }
            match hello.relay_rssi_dbm {
                None => emit(&[0]),
                Some(dbm) if RSSI_DBM.contains(&dbm) => emit(&[1, dbm as u8]),
                Some(_) => return Err(Error::InvalidTag),
            }
            frame(hello.stored, emit)?;
            frame(hello.applied, emit)?;
            // Left out when absent, so a Hello without them is byte for byte what older relays read.
            match hello.settings {
                Some(state) => {
                    emit(&[1]);
                    match state.fingerprint {
                        None => emit(&[0]),
                        Some(fingerprint) => {
                            emit(&[1]);
                            emit(&fingerprint);
                        }
                    }
                    varint(state.local.into(), emit);
                }
                None if hello.address.is_some() => emit(&[0]),
                None => {}
            }
            if let Some(address) = hello.address {
                emit(&[1]);
                emit(&address);
            }
        }
        Request::Sync => emit(&[SYNC]),
        Request::Fetch { revision, offset } => {
            if *revision == 0 {
                return Err(Error::ZeroRevision);
            }
            emit(&[FETCH]);
            varint(*revision, emit);
            varint((*offset).into(), emit);
        }
        Request::Stored(state) => {
            emit(&[STORED]);
            frame_state(*state, emit)?;
        }
        Request::Firmware => emit(&[FIRMWARE]),
        Request::FirmwareFetch { digest, offset } => {
            emit(&[FIRMWARE_FETCH]);
            emit(digest);
            varint((*offset).into(), emit);
        }
        Request::Settings => emit(&[SETTINGS]),
        Request::PowerTimes(times) => {
            emit(&[POWER_TIMES]);
            for time in [times.battery_since, times.full] {
                match time {
                    None => emit(&[0]),
                    Some(utc) => {
                        emit(&[1]);
                        varint(utc, emit);
                    }
                }
            }
        }
    }
    finish(output)
}

pub fn encode_response(response: &Response<'_>) -> Result<Vec<u8>, Error> {
    let mut output = Vec::with_capacity(16);
    let emit = &mut |bytes: &[u8]| output.extend_from_slice(bytes);
    emit(&[LINK_VERSION]);
    match response {
        Response::Welcome {
            relay,
            status,
            utc_ms,
            utc_offset_min,
            settings,
        } => {
            emit(&[WELCOME]);
            emit(&relay.0);
            emit(&[*status as u8]);
            match utc_ms {
                None => emit(&[0]),
                Some(ms) => {
                    emit(&[1]);
                    varint(*ms, emit);
                }
            }
            // Left out when unset and nothing follows, so a Welcome without it is byte for byte what older displays
            // read.
            match utc_offset_min {
                None if settings.is_some() => emit(&[0]),
                None => {}
                Some(minutes) if UTC_OFFSET_MIN.contains(minutes) => {
                    emit(&[1]);
                    emit(&minutes.to_le_bytes());
                }
                Some(_) => return Err(Error::InvalidTag),
            }
            if let Some(offer) = settings {
                emit(&[1]);
                emit(&offer.fingerprint);
                let flags = if offer.reset_local { RESET_LOCAL } else { 0 }
                    | if offer.maintenance { ENTER_MAINTENANCE } else { 0 }
                    | if offer.managed { WELCOME_MANAGED } else { 0 };
                emit(&[flags]);
            }
        }
        Response::Rejected(reason) => emit(&[REJECTED, *reason as u8]),
        Response::Offer(offer) => {
            if !valid_offer(offer) {
                return Err(Error::InvalidTag);
            }
            emit(&[OFFER]);
            frame_state(
                FrameState {
                    revision: offer.revision,
                    fingerprint: offer.fingerprint,
                },
                emit,
            )?;
            emit(&[offer.format]);
            varint(offer.width.into(), emit);
            varint(offer.height.into(), emit);
            varint(offer.bytes.into(), emit);
        }
        Response::Current => emit(&[CURRENT]),
        Response::Chunk { offset, data } => {
            if data.is_empty() || data.len() > MAX_CHUNK_BYTES {
                return Err(Error::TooLarge);
            }
            emit(&[CHUNK]);
            varint((*offset).into(), emit);
            varint(data.len() as u64, emit);
            emit(data);
        }
        Response::Ack => emit(&[ACK]),
        Response::Firmware(offer) => {
            if !valid_firmware(offer) {
                return Err(Error::InvalidTag);
            }
            emit(&[if offer.build.is_some() {
                FIRMWARE_BUILD_OFFER
            } else {
                FIRMWARE_OFFER
            }]);
            text(offer.version, MAX_FIRMWARE_BYTES, emit)?;
            varint(offer.bytes.into(), emit);
            emit(&offer.digest);
            if let Some(build) = offer.build {
                emit(&build);
                emit(&[offer.force as u8]);
            }
        }
        Response::Settings(record) => {
            if record.len() > crate::settings::MAX_SETTINGS_BYTES {
                return Err(Error::TooLarge);
            }
            emit(&[SETTINGS_RECORD]);
            varint(record.len() as u64, emit);
            emit(record);
        }
    }
    finish(output)
}

fn valid_firmware(offer: &FirmwareOffer<'_>) -> bool {
    !offer.version.is_empty()
        && offer.version.len() <= MAX_FIRMWARE_BYTES
        && offer.bytes != 0
        && offer.bytes <= crate::firmware::MAX_PACKAGE_BYTES
        && (offer.build.is_some() || !offer.force)
}

fn valid_offer(offer: &FrameOffer) -> bool {
    (1..=3).contains(&offer.format)
        && offer.width != 0
        && offer.height != 0
        && offer.bytes != 0
        && offer.bytes <= MAX_STREAM_BYTES
}

impl<'a> Reader<'a> {
    fn version(&mut self, bytes: &[u8]) -> Result<(), Error> {
        if bytes.len() > MAX_LINK_BYTES {
            return Err(Error::TooLarge);
        }
        if self.byte()? != LINK_VERSION {
            return Err(Error::UnsupportedVersion);
        }
        Ok(())
    }

    pub(crate) fn text(&mut self, limit: usize) -> Result<&'a str, Error> {
        let length = self.varint()?;
        if length > limit as u64 {
            return Err(Error::TooLarge);
        }
        let (bytes, rest) = self.0.split_at_checked(length as usize).ok_or(Error::Truncated)?;
        self.0 = rest;
        str::from_utf8(bytes).map_err(|_| Error::InvalidUtf8)
    }

    fn frame(&mut self) -> Result<Option<FrameState>, Error> {
        if !self.present()? {
            return Ok(None);
        }
        self.frame_state().map(Some)
    }

    fn u32(&mut self) -> Result<u32, Error> {
        self.varint()?.try_into().map_err(|_| Error::InvalidVarint)
    }

    fn frame_state(&mut self) -> Result<FrameState, Error> {
        let revision = self.varint()?;
        if revision == 0 {
            return Err(Error::ZeroRevision);
        }
        let (fingerprint, rest) = self.0.split_first_chunk().ok_or(Error::Truncated)?;
        self.0 = rest;
        Ok(FrameState {
            revision,
            fingerprint: *fingerprint,
        })
    }

    fn end(&self) -> Result<(), Error> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(Error::TrailingBytes)
        }
    }
}

pub fn decode_request(bytes: &[u8]) -> Result<Request<'_>, Error> {
    let mut r = Reader(bytes);
    r.version(bytes)?;
    let request = match r.byte()? {
        HELLO => Request::Hello(r.hello()?),
        SYNC => Request::Sync,
        FETCH => {
            let revision = r.varint()?;
            if revision == 0 {
                return Err(Error::ZeroRevision);
            }
            Request::Fetch {
                revision,
                offset: r.u32()?,
            }
        }
        STORED => Request::Stored(r.frame_state()?),
        FIRMWARE => Request::Firmware,
        SETTINGS => Request::Settings,
        POWER_TIMES => {
            let mut time = || Ok(if r.present()? { Some(r.varint()?) } else { None });
            Request::PowerTimes(PowerTimes {
                battery_since: time()?,
                full: time()?,
            })
        }
        FIRMWARE_FETCH => {
            let (digest, rest) = r.0.split_first_chunk().ok_or(Error::Truncated)?;
            r.0 = rest;
            Request::FirmwareFetch {
                digest: *digest,
                offset: r.u32()?,
            }
        }
        _ => return Err(Error::InvalidTag),
    };
    r.end()?;
    Ok(request)
}

impl<'a> Reader<'a> {
    fn hello(&mut self) -> Result<Hello<'a>, Error> {
        let r = self;
        let display = r.id()?;
        let model = r.text(MAX_MODEL_BYTES)?;
        let firmware = r.text(MAX_FIRMWARE_BYTES)?;
        let build = if r.present()? {
            let (build, rest) = r.0.split_first_chunk().ok_or(Error::Truncated)?;
            r.0 = rest;
            Some(*build)
        } else {
            None
        };
        let (width, height) = (r.u16()?, r.u16()?);
        let format = r.byte()?;
        if !(1..=3).contains(&format) || width == 0 || height == 0 {
            return Err(Error::InvalidTag);
        }
        let features = Features(r.varint()?.try_into().map_err(|_| Error::InvalidVarint)?);
        let start = match r.byte()? {
            0 => Start::PowerUp,
            1 => Start::Reset,
            2 => Start::Abnormal,
            3 => Start::Timer,
            4 => Start::Button,
            5 => Start::Maintenance,
            _ => return Err(Error::InvalidTag),
        };
        let battery_mv = if r.present()? { Some(r.u16()?) } else { None };
        let power = if r.present()? {
            Some(match r.byte()? {
                0 => Power::Battery,
                1 => Power::Charging,
                2 => Power::Charged,
                3 => Power::External,
                _ => return Err(Error::InvalidTag),
            })
        } else {
            None
        };
        let relay_rssi_dbm = if r.present()? {
            let dbm = r.byte()? as i8;
            if !RSSI_DBM.contains(&dbm) {
                return Err(Error::InvalidTag);
            }
            Some(dbm)
        } else {
            None
        };
        let stored = r.frame()?;
        let applied = r.frame()?;
        // A display before relay settings ends here.
        let settings = if !r.0.is_empty() && r.present()? {
            let fingerprint = if r.present()? {
                let (fingerprint, rest) = r.0.split_first_chunk().ok_or(Error::Truncated)?;
                r.0 = rest;
                Some(*fingerprint)
            } else {
                None
            };
            let local = r.varint()?.try_into().map_err(|_| Error::InvalidVarint)?;
            Some(SettingsState { fingerprint, local })
        } else {
            None
        };
        // A display before maintenance addresses ends here.
        let address = if !r.0.is_empty() && r.present()? {
            let (address, rest) = r.0.split_first_chunk().ok_or(Error::Truncated)?;
            r.0 = rest;
            Some(*address)
        } else {
            None
        };
        Ok(Hello {
            display,
            model,
            firmware,
            build,
            width,
            height,
            format,
            features,
            start,
            battery_mv,
            power,
            relay_rssi_dbm,
            stored,
            applied,
            settings,
            address,
        })
    }
}

pub fn decode_response(bytes: &[u8]) -> Result<Response<'_>, Error> {
    let mut r = Reader(bytes);
    r.version(bytes)?;
    let response = match r.byte()? {
        WELCOME => {
            let relay = r.id()?;
            let status = match r.byte()? {
                0 => Status::Enrolled,
                1 => Status::Known,
                2 => Status::Removed,
                _ => return Err(Error::InvalidTag),
            };
            let utc_ms = if r.present()? { Some(r.varint()?) } else { None };
            // A relay before the offset field, or one without a time zone, ends here.
            let utc_offset_min = if !r.0.is_empty() && r.present()? {
                let (bytes, rest) = r.0.split_first_chunk().ok_or(Error::Truncated)?;
                r.0 = rest;
                let minutes = i16::from_le_bytes(*bytes);
                if !UTC_OFFSET_MIN.contains(&minutes) {
                    return Err(Error::InvalidTag);
                }
                Some(minutes)
            } else {
                None
            };
            // A relay before settings, or a display it has none for, ends here.
            let settings = if !r.0.is_empty() && r.present()? {
                let (fingerprint, rest) = r.0.split_first_chunk().ok_or(Error::Truncated)?;
                r.0 = rest;
                let flags = r.byte()?;
                if flags & !(RESET_LOCAL | ENTER_MAINTENANCE | WELCOME_MANAGED) != 0 {
                    return Err(Error::InvalidTag);
                }
                Some(SettingsOffer {
                    fingerprint: *fingerprint,
                    reset_local: flags & RESET_LOCAL != 0,
                    maintenance: flags & ENTER_MAINTENANCE != 0,
                    managed: flags & WELCOME_MANAGED != 0,
                })
            } else {
                None
            };
            Response::Welcome {
                relay,
                status,
                utc_ms,
                utc_offset_min,
                settings,
            }
        }
        REJECTED => Response::Rejected(match r.byte()? {
            0 => Reject::Malformed,
            1 => Reject::Unsupported,
            2 => Reject::Unknown,
            3 => Reject::Busy,
            4 => Reject::Stale,
            _ => return Err(Error::InvalidTag),
        }),
        OFFER => {
            let state = r.frame_state()?;
            let offer = FrameOffer {
                revision: state.revision,
                fingerprint: state.fingerprint,
                format: r.byte()?,
                width: r.u16()?,
                height: r.u16()?,
                bytes: r.u32()?,
            };
            if !valid_offer(&offer) {
                return Err(Error::InvalidTag);
            }
            Response::Offer(offer)
        }
        CURRENT => Response::Current,
        CHUNK => {
            let offset = r.u32()?;
            let length = r.varint()?;
            if length == 0 || length > MAX_CHUNK_BYTES as u64 {
                return Err(Error::TooLarge);
            }
            let (data, rest) = r.0.split_at_checked(length as usize).ok_or(Error::Truncated)?;
            r.0 = rest;
            Response::Chunk { offset, data }
        }
        ACK => Response::Ack,
        tag @ (FIRMWARE_OFFER | FIRMWARE_BUILD_OFFER) => {
            let version = r.text(MAX_FIRMWARE_BYTES)?;
            let bytes = r.u32()?;
            let (digest, rest) = r.0.split_first_chunk().ok_or(Error::Truncated)?;
            r.0 = rest;
            let (mut build, mut force) = (None, false);
            if tag == FIRMWARE_BUILD_OFFER {
                let (hash, rest) = r.0.split_first_chunk().ok_or(Error::Truncated)?;
                r.0 = rest;
                build = Some(*hash);
                force = match r.byte()? {
                    0 => false,
                    1 => true,
                    _ => return Err(Error::InvalidTag),
                };
            }
            let offer = FirmwareOffer {
                version,
                bytes,
                digest: *digest,
                build,
                force,
            };
            if !valid_firmware(&offer) {
                return Err(Error::InvalidTag);
            }
            Response::Firmware(offer)
        }
        SETTINGS_RECORD => {
            let length = r.varint()?;
            if length > crate::settings::MAX_SETTINGS_BYTES as u64 {
                return Err(Error::TooLarge);
            }
            let (record, rest) = r.0.split_at_checked(length as usize).ok_or(Error::Truncated)?;
            r.0 = rest;
            Response::Settings(record)
        }
        _ => return Err(Error::InvalidTag),
    };
    r.end()?;
    Ok(response)
}
