// SPDX-License-Identifier: MIT
//! Display settings a relay hands its displays over the link, and the limits both sides check them with.
//!
//! A [`DisplaySettings`] is partial: a field left out means "not given". The relay sends one record per display: its
//! display defaults with the display's own name as hostname. On the display every field is either local or inherited
//! from that record; see `docs/link.md`.
//!
//! On the link the record is a run of fields, each a tag byte, a varint length and that many value bytes, in
//! ascending tag order. A decoder skips tags it does not know, so a relay may send fields an older display lacks.
use alloc::{string::String, vec::Vec};
use core::ops::RangeInclusive;

use crate::{
    Error,
    wire::{Reader, varint},
};

mod time_zone;
mod zones;
pub use time_zone::{valid_time_zone, zone_names, zone_rule, zones_script};
pub use zones::{TZDATA, ZONES};

pub const MAX_PROFILES: usize = 3;
pub const MAX_SSID_BYTES: usize = 32;
/// WPA2 Personal passphrases.
pub const PASSWORD_BYTES: RangeInclusive<usize> = 8..=63;
pub const MAX_HOSTNAME_BYTES: usize = 31;
/// Admin tokens as typed, printable ASCII.
pub const TOKEN_BYTES: RangeInclusive<usize> = 16..=128;
pub const SALT_BYTES: usize = 16;
/// PBKDF2 rounds for new token hashes: about 0.1 s on an ESP32-S3 without hardware SHA.
pub const TOKEN_ITERATIONS: u32 = 10_000;
/// Rounds a stored or received hash may ask for. More would let a record stall the device.
pub const ITERATIONS: RangeInclusive<u32> = 1000..=100_000;
pub const CHECKIN_S: RangeInclusive<u32> = 10..=86_400;
pub const MAX_JITTER_S: u32 = 3600;
pub const MAX_MIN_REDRAW_S: u32 = 7 * 86_400;
pub const MAX_REFRESH_HOUR: u8 = 23;
pub const MAINTENANCE_IDLE_S: RangeInclusive<u32> = 60..=86_400;
/// Largest encoded record, so that a `Settings` response fits one link message.
pub const MAX_SETTINGS_BYTES: usize = crate::link::MAX_LINK_BYTES - 5;

/// A maintenance Wi-Fi network.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "json", serde(default, deny_unknown_fields))]
pub struct Profile {
    pub ssid: String,
    pub password: String,
}

impl Profile {
    pub fn valid(&self) -> bool {
        !self.ssid.is_empty()
            && self.ssid.len() <= MAX_SSID_BYTES
            && !self.ssid.contains('\0')
            && PASSWORD_BYTES.contains(&self.password.len())
            && !self.password.contains('\0')
    }
}

/// Which check-in interval applies.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "json", serde(rename_all = "snake_case"))]
#[repr(u8)]
pub enum PowerMode {
    /// The USB interval while the charger reports external power, else the battery interval.
    #[default]
    Auto = 0,
    Battery = 1,
    Usb = 2,
}

/// An admin token as PBKDF2-HMAC-SHA256 with a random salt. Devices keep only this, never the token.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "json", serde(deny_unknown_fields))]
pub struct TokenHash {
    pub salt: [u8; SALT_BYTES],
    pub iterations: u32,
    pub hash: [u8; 32],
}

impl TokenHash {
    pub fn valid(&self) -> bool {
        ITERATIONS.contains(&self.iterations)
    }
}

/// Whether text may be an admin token: 16–128 printable ASCII characters.
pub fn valid_token(token: &str) -> bool {
    TOKEN_BYTES.contains(&token.len()) && token.bytes().all(|b| b.is_ascii_graphic())
}

/// Up to 31 ASCII letters, digits, hyphens, underscores and dots. Dots separate nonempty labels.
/// Empty means the device's own default name. A dot makes the name a domain name. Underscores are
/// outside DNS hostname syntax, and some DHCP servers ignore names containing them.
pub fn valid_hostname(name: &str) -> bool {
    name.len() <= MAX_HOSTNAME_BYTES
        && !name.starts_with('.')
        && !name.ends_with('.')
        && !name.contains("..")
        && name.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
}

/// One setting, with its link tag as the discriminant. [`Field::bit`] marks it in a field mask.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Field {
    Profiles = 0,
    Hostname = 1,
    AdminToken = 2,
    PowerMode = 3,
    CheckinBatteryS = 4,
    CheckinUsbS = 5,
    CheckinJitterS = 6,
    MinRedrawS = 7,
    RefreshHour = 8,
    StatusLine = 9,
    MaintenanceIdleS = 10,
    StayAwake = 11,
    Sounds = 12,
}

impl Field {
    pub const ALL: [Field; 13] = [
        Field::Profiles,
        Field::Hostname,
        Field::AdminToken,
        Field::PowerMode,
        Field::CheckinBatteryS,
        Field::CheckinUsbS,
        Field::CheckinJitterS,
        Field::MinRedrawS,
        Field::RefreshHour,
        Field::StatusLine,
        Field::MaintenanceIdleS,
        Field::StayAwake,
        Field::Sounds,
    ];

    pub fn bit(self) -> u32 {
        1 << self as u8
    }

    /// The field's JSON name, as in [`DisplaySettings`].
    pub fn name(self) -> &'static str {
        match self {
            Field::Profiles => "profiles",
            Field::Hostname => "hostname",
            Field::AdminToken => "admin_token",
            Field::PowerMode => "power_mode",
            Field::CheckinBatteryS => "checkin_battery_s",
            Field::CheckinUsbS => "checkin_usb_s",
            Field::CheckinJitterS => "checkin_jitter_s",
            Field::MinRedrawS => "min_redraw_s",
            Field::RefreshHour => "refresh_hour",
            Field::StatusLine => "status_line",
            Field::MaintenanceIdleS => "maintenance_idle_s",
            Field::StayAwake => "stay_awake",
            Field::Sounds => "sounds",
        }
    }

    pub fn from_name(name: &str) -> Option<Field> {
        Field::ALL.into_iter().find(|f| f.name() == name)
    }
}

/// Display settings, every field optional. With the `json` feature a missing field reads as `None` and `None` is
/// left out.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "json", serde(default, deny_unknown_fields))]
pub struct DisplaySettings {
    #[cfg_attr(feature = "json", serde(skip_serializing_if = "Option::is_none"))]
    pub profiles: Option<Vec<Profile>>,
    #[cfg_attr(feature = "json", serde(skip_serializing_if = "Option::is_none"))]
    pub hostname: Option<String>,
    #[cfg_attr(feature = "json", serde(skip_serializing_if = "Option::is_none"))]
    pub admin_token: Option<TokenHash>,
    #[cfg_attr(feature = "json", serde(skip_serializing_if = "Option::is_none"))]
    pub power_mode: Option<PowerMode>,
    #[cfg_attr(feature = "json", serde(skip_serializing_if = "Option::is_none"))]
    pub checkin_battery_s: Option<u32>,
    #[cfg_attr(feature = "json", serde(skip_serializing_if = "Option::is_none"))]
    pub checkin_usb_s: Option<u32>,
    #[cfg_attr(feature = "json", serde(skip_serializing_if = "Option::is_none"))]
    pub checkin_jitter_s: Option<u32>,
    #[cfg_attr(feature = "json", serde(skip_serializing_if = "Option::is_none"))]
    pub min_redraw_s: Option<u32>,
    #[cfg_attr(feature = "json", serde(skip_serializing_if = "Option::is_none"))]
    pub refresh_hour: Option<u8>,
    #[cfg_attr(feature = "json", serde(skip_serializing_if = "Option::is_none"))]
    pub status_line: Option<bool>,
    #[cfg_attr(feature = "json", serde(skip_serializing_if = "Option::is_none"))]
    pub maintenance_idle_s: Option<u32>,
    #[cfg_attr(feature = "json", serde(skip_serializing_if = "Option::is_none"))]
    pub stay_awake: Option<bool>,
    #[cfg_attr(feature = "json", serde(skip_serializing_if = "Option::is_none"))]
    pub sounds: Option<bool>,
}

/// Calls the macro `$m` with each field's name and [`Field`] variant.
macro_rules! for_each_field {
    ($m:ident) => {
        $m!(profiles, Profiles);
        $m!(hostname, Hostname);
        $m!(admin_token, AdminToken);
        $m!(power_mode, PowerMode);
        $m!(checkin_battery_s, CheckinBatteryS);
        $m!(checkin_usb_s, CheckinUsbS);
        $m!(checkin_jitter_s, CheckinJitterS);
        $m!(min_redraw_s, MinRedrawS);
        $m!(refresh_hour, RefreshHour);
        $m!(status_line, StatusLine);
        $m!(maintenance_idle_s, MaintenanceIdleS);
        $m!(stay_awake, StayAwake);
        $m!(sounds, Sounds);
    };
}

impl DisplaySettings {
    /// The display firmware's own defaults: every field but the hostname and the admin token, which default to the
    /// display's name and to none.
    pub fn defaults() -> Self {
        Self {
            profiles: Some(Vec::new()),
            hostname: None,
            admin_token: None,
            power_mode: Some(PowerMode::Auto),
            checkin_battery_s: Some(1800),
            checkin_usb_s: Some(60),
            checkin_jitter_s: Some(120),
            min_redraw_s: Some(1800),
            refresh_hour: Some(3),
            status_line: Some(true),
            maintenance_idle_s: Some(900),
            stay_awake: Some(false),
            sounds: Some(true),
        }
    }

    /// The fields given, as a mask of [`Field::bit`].
    pub fn fields(&self) -> u32 {
        let mut mask = 0;
        macro_rules! one {
            ($name:ident, $variant:ident) => {
                if self.$name.is_some() {
                    mask |= Field::$variant.bit();
                }
            };
        }
        for_each_field!(one);
        mask
    }

    pub fn has(&self, field: Field) -> bool {
        self.fields() & field.bit() != 0
    }

    /// Whether both give the same value for `field`, or both leave it out.
    pub fn same(&self, other: &Self, field: Field) -> bool {
        macro_rules! one {
            ($name:ident, $variant:ident) => {
                if field == Field::$variant {
                    return self.$name == other.$name;
                }
            };
        }
        for_each_field!(one);
        true
    }

    /// Leave `field` out.
    pub fn clear(&mut self, field: Field) {
        macro_rules! one {
            ($name:ident, $variant:ident) => {
                if field == Field::$variant {
                    self.$name = None;
                }
            };
        }
        for_each_field!(one);
    }

    /// Take `field` from `other`, given or not.
    pub fn copy(&mut self, other: &Self, field: Field) {
        macro_rules! one {
            ($name:ident, $variant:ident) => {
                if field == Field::$variant {
                    self.$name.clone_from(&other.$name);
                }
            };
        }
        for_each_field!(one);
    }

    /// Each field from `self` when given, else from `other`.
    pub fn or(&self, other: &Self) -> Self {
        let mut out = self.clone();
        macro_rules! one {
            ($name:ident, $variant:ident) => {
                if out.$name.is_none() {
                    out.$name.clone_from(&other.$name);
                }
            };
        }
        for_each_field!(one);
        out
    }

    /// Fill absent fields with the device defaults. Explicit values, including an empty Wi-Fi list, stay as given.
    pub fn completed(&self) -> Self {
        self.or(&Self::defaults())
    }

    /// Complete the defaults and encode the exact BLE record, enforcing the link size and field limits.
    pub fn encode_completed(&self) -> Result<Vec<u8>, Error> {
        self.completed().encode()
    }

    /// Check every given field against its limits.
    pub fn validate(&self) -> Result<(), Error> {
        let profiles_ok = self.profiles.as_ref().is_none_or(|profiles| {
            profiles.len() <= MAX_PROFILES
                && profiles.iter().all(Profile::valid)
                && profiles
                    .iter()
                    .enumerate()
                    .all(|(i, p)| profiles[..i].iter().all(|other| other.ssid != p.ssid))
        });
        let ok = profiles_ok
            && self.hostname.as_deref().is_none_or(valid_hostname)
            && self.admin_token.as_ref().is_none_or(TokenHash::valid)
            && self.checkin_battery_s.is_none_or(|s| CHECKIN_S.contains(&s))
            && self.checkin_usb_s.is_none_or(|s| CHECKIN_S.contains(&s))
            && self.checkin_jitter_s.is_none_or(|s| s <= MAX_JITTER_S)
            && self.min_redraw_s.is_none_or(|s| s <= MAX_MIN_REDRAW_S)
            && self.refresh_hour.is_none_or(|h| h <= MAX_REFRESH_HOUR)
            && self.maintenance_idle_s.is_none_or(|s| MAINTENANCE_IDLE_S.contains(&s));
        if ok { Ok(()) } else { Err(Error::InvalidSetting) }
    }

    /// The link encoding. Refuses invalid values and records over [`MAX_SETTINGS_BYTES`].
    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        self.validate()?;
        let mut out = Vec::new();
        let mut value = Vec::new();
        for field in Field::ALL {
            value.clear();
            let emit = &mut |bytes: &[u8]| value.extend_from_slice(bytes);
            let given = match field {
                Field::Profiles => self.profiles.as_ref().map(|profiles| {
                    varint(profiles.len() as u64, emit);
                    for p in profiles {
                        text(&p.ssid, emit);
                        text(&p.password, emit);
                    }
                }),
                Field::Hostname => self.hostname.as_ref().map(|h| emit(h.as_bytes())),
                Field::AdminToken => self.admin_token.map(|t| {
                    emit(&t.salt);
                    varint(t.iterations.into(), emit);
                    emit(&t.hash);
                }),
                Field::PowerMode => self.power_mode.map(|m| emit(&[m as u8])),
                Field::CheckinBatteryS => self.checkin_battery_s.map(|s| varint(s.into(), emit)),
                Field::CheckinUsbS => self.checkin_usb_s.map(|s| varint(s.into(), emit)),
                Field::CheckinJitterS => self.checkin_jitter_s.map(|s| varint(s.into(), emit)),
                Field::MinRedrawS => self.min_redraw_s.map(|s| varint(s.into(), emit)),
                Field::RefreshHour => self.refresh_hour.map(|h| emit(&[h])),
                Field::StatusLine => self.status_line.map(|b| emit(&[b as u8])),
                Field::MaintenanceIdleS => self.maintenance_idle_s.map(|s| varint(s.into(), emit)),
                Field::StayAwake => self.stay_awake.map(|b| emit(&[b as u8])),
                Field::Sounds => self.sounds.map(|b| emit(&[b as u8])),
            };
            if given.is_some() {
                out.push(field as u8);
                varint(value.len() as u64, &mut |bytes: &[u8]| out.extend_from_slice(bytes));
                out.extend_from_slice(&value);
            }
        }
        if out.len() > MAX_SETTINGS_BYTES {
            return Err(Error::TooLarge);
        }
        Ok(out)
    }

    /// Read a link encoding. Unknown tags are skipped; tags must ascend, and every known value must be valid.
    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_SETTINGS_BYTES {
            return Err(Error::TooLarge);
        }
        let mut r = Reader(bytes);
        let mut out = Self::default();
        let mut last: Option<u8> = None;
        while !r.0.is_empty() {
            let tag = r.byte()?;
            if last.is_some_and(|l| tag <= l) {
                return Err(Error::InvalidTag);
            }
            last = Some(tag);
            let length = r.varint()?;
            let (value, rest) = r.0.split_at_checked(length as usize).ok_or(Error::Truncated)?;
            r.0 = rest;
            let Some(&field) = Field::ALL.get(tag as usize) else {
                continue;
            };
            let mut v = Reader(value);
            let flag = |v: &mut Reader<'_>| match v.byte()? {
                0 => Ok(false),
                1 => Ok(true),
                _ => Err(Error::InvalidTag),
            };
            let number =
                |v: &mut Reader<'_>| -> Result<u32, Error> { v.varint()?.try_into().map_err(|_| Error::InvalidVarint) };
            match field {
                Field::Profiles => {
                    let count = v.varint()?;
                    if count > MAX_PROFILES as u64 {
                        return Err(Error::InvalidSetting);
                    }
                    let mut profiles = Vec::new();
                    for _ in 0..count {
                        let ssid = v.text(MAX_SSID_BYTES)?.into();
                        let password = v.text(*PASSWORD_BYTES.end())?.into();
                        profiles.push(Profile { ssid, password });
                    }
                    out.profiles = Some(profiles);
                }
                Field::Hostname => {
                    let name = str::from_utf8(core::mem::take(&mut v.0)).map_err(|_| Error::InvalidUtf8)?;
                    out.hostname = Some(name.into());
                }
                Field::AdminToken => {
                    let (salt, rest) = v.0.split_first_chunk().ok_or(Error::Truncated)?;
                    v.0 = rest;
                    let iterations = number(&mut v)?;
                    let (hash, rest) = v.0.split_first_chunk().ok_or(Error::Truncated)?;
                    v.0 = rest;
                    out.admin_token = Some(TokenHash {
                        salt: *salt,
                        iterations,
                        hash: *hash,
                    });
                }
                Field::PowerMode => {
                    out.power_mode = Some(match v.byte()? {
                        0 => PowerMode::Auto,
                        1 => PowerMode::Battery,
                        2 => PowerMode::Usb,
                        _ => return Err(Error::InvalidTag),
                    })
                }
                Field::CheckinBatteryS => out.checkin_battery_s = Some(number(&mut v)?),
                Field::CheckinUsbS => out.checkin_usb_s = Some(number(&mut v)?),
                Field::CheckinJitterS => out.checkin_jitter_s = Some(number(&mut v)?),
                Field::MinRedrawS => out.min_redraw_s = Some(number(&mut v)?),
                Field::RefreshHour => out.refresh_hour = Some(v.byte()?),
                Field::StatusLine => out.status_line = Some(flag(&mut v)?),
                Field::MaintenanceIdleS => out.maintenance_idle_s = Some(number(&mut v)?),
                Field::StayAwake => out.stay_awake = Some(flag(&mut v)?),
                Field::Sounds => out.sounds = Some(flag(&mut v)?),
            }
            if !v.0.is_empty() {
                return Err(Error::TrailingBytes);
            }
        }
        out.validate()?;
        Ok(out)
    }
}

fn text(value: &str, emit: &mut impl FnMut(&[u8])) {
    varint(value.len() as u64, emit);
    emit(value.as_bytes());
}

#[cfg(feature = "hash")]
mod hash {
    use super::*;
    use sha2::{Digest, Sha256};

    /// The SHA-256 that names an encoded record in `Welcome` and `Hello`.
    pub fn fingerprint(encoded: &[u8]) -> [u8; 32] {
        Sha256::digest(encoded).into()
    }

    /// HMAC-SHA256 with the key's inner and outer pads absorbed once.
    struct Hmac {
        inner: Sha256,
        outer: Sha256,
    }

    impl Hmac {
        fn new(key: &[u8]) -> Self {
            let mut block = [0u8; 64];
            if key.len() > 64 {
                block[..32].copy_from_slice(&Sha256::digest(key));
            } else {
                block[..key.len()].copy_from_slice(key);
            }
            let pad = |byte: u8| {
                let mut hasher = Sha256::new();
                hasher.update(block.map(|b| b ^ byte));
                hasher
            };
            Self {
                inner: pad(0x36),
                outer: pad(0x5c),
            }
        }

        fn mac(&self, parts: &[&[u8]]) -> [u8; 32] {
            let mut inner = self.inner.clone();
            for part in parts {
                inner.update(part);
            }
            let mut outer = self.outer.clone();
            outer.update(inner.finalize());
            outer.finalize().into()
        }
    }

    /// PBKDF2-HMAC-SHA256 with one 32-byte output block.
    pub fn pbkdf2(password: &[u8], salt: &[u8], iterations: u32) -> [u8; 32] {
        let hmac = Hmac::new(password);
        let mut u = hmac.mac(&[salt, &1u32.to_be_bytes()]);
        let mut out = u;
        for _ in 1..iterations {
            u = hmac.mac(&[&u]);
            for (o, b) in out.iter_mut().zip(u) {
                *o ^= b;
            }
        }
        out
    }

    impl TokenHash {
        /// Hash a token with a fresh random salt.
        pub fn new(token: &str, salt: [u8; SALT_BYTES]) -> Self {
            Self {
                salt,
                iterations: TOKEN_ITERATIONS,
                hash: pbkdf2(token.as_bytes(), &salt, TOKEN_ITERATIONS),
            }
        }

        /// Whether `token` is the one hashed, in time independent of where they differ.
        pub fn verify(&self, token: &str) -> bool {
            if !self.valid() || token.is_empty() {
                return false;
            }
            let computed = pbkdf2(token.as_bytes(), &self.salt, self.iterations);
            computed.iter().zip(self.hash).fold(0, |diff, (a, b)| diff | (a ^ b)) == 0
        }
    }
}

#[cfg(feature = "hash")]
pub use hash::{fingerprint, pbkdf2};
