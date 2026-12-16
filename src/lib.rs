//! Hopaganda v1 application records. Framing, authentication, authorization and
//! durable storage belong to the transport and authority.
//!
//! Decoding borrows the input. Encoding allocates only after checking the complete size.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use alloc::borrow::Cow;
use core::{fmt, str::FromStr};

#[cfg(feature = "json")]
pub mod json;
pub mod state;
mod wire;

pub use wire::{decode, decode_content, encode, encoded_len};

pub const VERSION: u8 = 1;
pub const MAX_RECORD_BYTES: usize = 4096;
pub const RADIO_TARGET_BYTES: usize = 128;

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

#[derive(Clone, Eq, PartialEq)]
pub enum Operation<'a> {
    PlainText(Cow<'a, str>),
    RemoveOverride,
    Blank,
}

// Even plain text can contain guest credentials.
impl fmt::Debug for Operation<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PlainText(text) => write!(f, "PlainText({} bytes)", text.len()),
            Self::RemoveOverride => f.write_str("RemoveOverride"),
            Self::Blank => f.write_str("Blank"),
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
