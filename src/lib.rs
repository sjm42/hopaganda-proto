//! Hopaganda v1 application records. Framing, authentication, authorization and
//! durable storage belong to the transport and authority.
//!
//! Decoding borrows the input. Encoding allocates only after checking the complete size.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use alloc::{borrow::Cow, vec::Vec};
use core::{fmt, str::FromStr};

pub mod firmware;
#[cfg(feature = "json")]
pub mod json;
pub mod link;
pub mod state;
mod wire;

pub use wire::{decode, decode_content, encode, encoded_len};

pub const VERSION: u8 = 1;
pub const MAX_RECORD_BYTES: usize = 4096;
pub const RADIO_TARGET_BYTES: usize = 128;
/// Most label and value pairs in one Information record.
pub const MAX_PAIRS: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    TooLarge,
    Truncated,
    TrailingBytes,
    UnsupportedVersion,
    UnsupportedCategory,
    UnsupportedTemplate,
    InvalidVarint,
    InvalidTag,
    InvalidId,
    InvalidUtf8,
    ZeroRevision,
    TargetMismatch,
    InvalidReport,
    RevisionConflict,
    #[cfg(feature = "json")]
    InvalidJson,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl core::error::Error for Error {}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct DeviceId(pub [u8; 6]);

impl fmt::Display for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}

impl FromStr for DeviceId {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        if s.len() != 12 || !s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(Error::InvalidId);
        }
        let mut bytes = [0; 6];
        for (byte, pair) in bytes.iter_mut().zip(s.as_bytes().as_chunks::<2>().0) {
            let digits = str::from_utf8(pair).map_err(|_| Error::InvalidId)?;
            *byte = u8::from_str_radix(digits, 16).map_err(|_| Error::InvalidId)?;
        }
        Ok(Self(bytes))
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Target {
    Relay(DeviceId),
    Display(DeviceId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Message<'a> {
    Content(Content<'a>),
    Report(Report),
    Heartbeat(Heartbeat),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Content<'a> {
    pub target: Target,
    pub revision: u64,
    pub issued_at: Option<u64>,
    pub operation: Operation<'a>,
}

/// A content operation. With the `json` feature it serializes as the relay stores it: `{"set": text}`, `"blank"`,
/// `"remove_override"` or `{"announcement": {...}}` and so on, template fields by name.
#[derive(Clone, Eq, PartialEq)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "json", serde(rename_all = "snake_case"))]
pub enum Operation<'a> {
    /// Template 1.
    #[cfg_attr(feature = "json", serde(rename = "set"))]
    PlainText(Cow<'a, str>),
    RemoveOverride,
    Blank,
    /// Template 2.
    Announcement(Announcement<'a>),
    /// Template 3.
    Wifi(Wifi<'a>),
    /// Template 4.
    TextQr(TextQr<'a>),
    /// Template 5.
    Information(Information<'a>),
}

/// Template 2: literal title and footer, markup body.
#[derive(Clone, Eq, PartialEq)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "json", serde(deny_unknown_fields))]
pub struct Announcement<'a> {
    pub title: Cow<'a, str>,
    pub body: Cow<'a, str>,
    #[cfg_attr(feature = "json", serde(default, skip_serializing_if = "Option::is_none"))]
    pub footer: Option<Cow<'a, str>>,
}

/// Template 3: guest network credentials. Absent labels select the template defaults.
#[derive(Clone, Eq, PartialEq)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "json", serde(deny_unknown_fields))]
pub struct Wifi<'a> {
    pub ssid: Cow<'a, str>,
    pub passphrase: Cow<'a, str>,
    #[cfg_attr(feature = "json", serde(default, skip_serializing_if = "Option::is_none"))]
    pub heading: Option<Cow<'a, str>>,
    #[cfg_attr(feature = "json", serde(default, skip_serializing_if = "Option::is_none"))]
    pub network_label: Option<Cow<'a, str>>,
    #[cfg_attr(feature = "json", serde(default, skip_serializing_if = "Option::is_none"))]
    pub password_label: Option<Cow<'a, str>>,
    #[cfg_attr(feature = "json", serde(default, skip_serializing_if = "Option::is_none"))]
    pub scan_instruction: Option<Cow<'a, str>>,
    pub show_logo: bool,
}

/// Template 4: markup body and literal QR text.
#[derive(Clone, Eq, PartialEq)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "json", serde(deny_unknown_fields))]
pub struct TextQr<'a> {
    pub body: Cow<'a, str>,
    pub qr_text: Cow<'a, str>,
}

/// Template 5: literal title and up to [`MAX_PAIRS`] label and value pairs.
#[derive(Clone, Eq, PartialEq)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "json", serde(deny_unknown_fields))]
pub struct Information<'a> {
    pub title: Cow<'a, str>,
    pub pairs: Vec<(Cow<'a, str>, Cow<'a, str>)>,
}

fn owned(text: Cow<'_, str>) -> Cow<'static, str> {
    Cow::Owned(text.into_owned())
}

impl Operation<'_> {
    /// Template ID and revision of a `Set`, `None` for the controls.
    pub fn template(&self) -> Option<(u16, u16)> {
        let id = match self {
            Self::PlainText(_) => 1,
            Self::Announcement(_) => 2,
            Self::Wifi(_) => 3,
            Self::TextQr(_) => 4,
            Self::Information(_) => 5,
            Self::RemoveOverride | Self::Blank => return None,
        };
        Some((id, 1))
    }

    /// Detach from the input buffer, for durable state.
    pub fn into_owned(self) -> Operation<'static> {
        match self {
            Self::PlainText(text) => Operation::PlainText(owned(text)),
            Self::RemoveOverride => Operation::RemoveOverride,
            Self::Blank => Operation::Blank,
            Self::Announcement(a) => Operation::Announcement(Announcement {
                title: owned(a.title),
                body: owned(a.body),
                footer: a.footer.map(owned),
            }),
            Self::Wifi(w) => Operation::Wifi(Wifi {
                ssid: owned(w.ssid),
                passphrase: owned(w.passphrase),
                heading: w.heading.map(owned),
                network_label: w.network_label.map(owned),
                password_label: w.password_label.map(owned),
                scan_instruction: w.scan_instruction.map(owned),
                show_logo: w.show_logo,
            }),
            Self::TextQr(t) => Operation::TextQr(TextQr {
                body: owned(t.body),
                qr_text: owned(t.qr_text),
            }),
            Self::Information(i) => Operation::Information(Information {
                title: owned(i.title),
                pairs: i.pairs.into_iter().map(|(l, v)| (owned(l), owned(v))).collect(),
            }),
        }
    }
}

// Content can carry guest credentials: never print values.
impl fmt::Debug for Operation<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PlainText(text) => write!(f, "PlainText({} bytes)", text.len()),
            Self::RemoveOverride => f.write_str("RemoveOverride"),
            Self::Blank => f.write_str("Blank"),
            Self::Announcement(_) => f.write_str("Announcement"),
            Self::Wifi(_) => f.write_str("Wifi"),
            Self::TextQr(_) => f.write_str("TextQr"),
            Self::Information(i) => write!(f, "Information({} pairs)", i.pairs.len()),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Report {
    pub relay: DeviceId,
    pub target: Target,
    pub revision: u64,
    pub result: ReportResult,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum ReportResult {
    Accepted = 0,
    Transferred = 1,
    Applied = 2,
    Rejected = 3,
    PendingTemplate = 4,
    RenderFailed = 5,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Heartbeat {
    pub relay: DeviceId,
    pub uptime_seconds: u64,
    pub rssi_dbm: Option<i8>,
    pub enrolled_count: u16,
}
