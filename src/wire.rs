//! Schema-specific Postcard subset. All assigned enum indices fit a single
//! varint byte. Keep their wire values independent of Rust declaration order.
use alloc::{borrow::Cow, vec::Vec};

use crate::{
    Align, Announcement, Content, DeviceId, Error, Heartbeat, Information, Ink, MAX_PAIRS, MAX_RECORD_BYTES, Message,
    Operation, Report, ReportResult, Target, TextQr, VERSION, Wifi,
};

const CONTENT: u8 = 0;
const REPORT: u8 = 1;
const HEARTBEAT: u8 = 2;
const RELAY: u8 = 0;
const DISPLAY: u8 = 1;
const SET: u8 = 0;
const REMOVE: u8 = 1;
const BLANK: u8 = 2;
pub(crate) const PLAIN_TEXT: u16 = 1;
const ANNOUNCEMENT: u16 = 2;
const WIFI: u16 = 3;
const TEXT_QR: u16 = 4;
const INFORMATION: u16 = 5;
pub(crate) const TEMPLATE_REVISION: u16 = 1;
/// Wifi template revision 2 appends a heading, label and scan instruction colour and a heading alignment, each
/// optional.
const WIFI_STYLE: u16 = 2;

fn revision(value: u64) -> Result<u64, Error> {
    if value == 0 {
        Err(Error::ZeroRevision)
    } else {
        Ok(value)
    }
}

fn validate_report(report: &Report) -> Result<(), Error> {
    revision(report.revision)?;
    if let Target::Relay(id) = report.target {
        if id != report.relay {
            return Err(Error::TargetMismatch);
        }
        if report.result != ReportResult::Accepted {
            return Err(Error::InvalidReport);
        }
    }
    Ok(())
}

/// Calculate the exact application length without allocating.
pub fn encoded_len(message: &Message<'_>) -> Result<usize, Error> {
    let mut size = 0;
    write(message, |bytes| size += bytes.len())?;
    if size > MAX_RECORD_BYTES {
        Err(Error::TooLarge)
    } else {
        Ok(size)
    }
}

/// Encode one complete, unframed record.
pub fn encode(message: &Message<'_>) -> Result<Vec<u8>, Error> {
    let mut output = Vec::with_capacity(encoded_len(message)?);
    write(message, |bytes| output.extend_from_slice(bytes))?;
    Ok(output)
}

pub(crate) fn varint(mut value: u64, emit: &mut impl FnMut(&[u8])) {
    while value >= 128 {
        emit(&[value as u8 | 0x80]);
        value >>= 7;
    }
    emit(&[value as u8]);
}

fn string(text: &str, emit: &mut impl FnMut(&[u8])) {
    varint(text.len() as u64, emit);
    emit(text.as_bytes());
}

fn optional(text: &Option<Cow<'_, str>>, emit: &mut impl FnMut(&[u8])) {
    match text {
        Some(text) => {
            emit(&[1]);
            string(text, emit);
        }
        None => emit(&[0]),
    }
}

fn set(template: u16, emit: &mut impl FnMut(&[u8])) {
    set_revision(template, TEMPLATE_REVISION, emit);
}

fn set_revision(template: u16, revision: u16, emit: &mut impl FnMut(&[u8])) {
    emit(&[SET]);
    varint(template.into(), emit);
    varint(revision.into(), emit);
}

fn ink(ink: Option<Ink>, emit: &mut impl FnMut(&[u8])) {
    match ink {
        Some(ink) => emit(&[1, ink.index()]),
        None => emit(&[0]),
    }
}

fn align(align: Option<Align>, emit: &mut impl FnMut(&[u8])) {
    match align {
        Some(align) => emit(&[1, align.index()]),
        None => emit(&[0]),
    }
}

fn target(value: Target, emit: &mut impl FnMut(&[u8])) {
    let (tag, id) = match value {
        Target::Relay(id) => (RELAY, id),
        Target::Display(id) => (DISPLAY, id),
    };
    emit(&[tag]);
    emit(&id.0);
}

fn write(message: &Message<'_>, mut emit: impl FnMut(&[u8])) -> Result<(), Error> {
    match message {
        Message::Content(content) => {
            emit(&[VERSION, CONTENT]);
            target(content.target, &mut emit);
            varint(revision(content.revision)?, &mut emit);
            emit(&[u8::from(content.issued_at.is_some())]);
            if let Some(time) = content.issued_at {
                varint(time, &mut emit);
            }
            match &content.operation {
                Operation::PlainText(text) => {
                    set(PLAIN_TEXT, &mut emit);
                    string(text, &mut emit);
                }
                Operation::RemoveOverride => emit(&[REMOVE]),
                Operation::Blank => emit(&[BLANK]),
                Operation::Announcement(a) => {
                    set(ANNOUNCEMENT, &mut emit);
                    string(&a.title, &mut emit);
                    string(&a.body, &mut emit);
                    optional(&a.footer, &mut emit);
                }
                Operation::Wifi(w) => {
                    let revision = w.revision();
                    set_revision(WIFI, revision, &mut emit);
                    string(&w.ssid, &mut emit);
                    string(&w.passphrase, &mut emit);
                    optional(&w.heading, &mut emit);
                    optional(&w.network_label, &mut emit);
                    optional(&w.password_label, &mut emit);
                    optional(&w.scan_instruction, &mut emit);
                    emit(&[u8::from(w.show_logo)]);
                    if revision == WIFI_STYLE {
                        ink(w.heading_color, &mut emit);
                        ink(w.label_color, &mut emit);
                        ink(w.scan_color, &mut emit);
                        align(w.heading_align, &mut emit);
                    }
                }
                Operation::TextQr(t) => {
                    set(TEXT_QR, &mut emit);
                    string(&t.body, &mut emit);
                    string(&t.qr_text, &mut emit);
                }
                Operation::Information(i) => {
                    if i.pairs.len() > MAX_PAIRS {
                        return Err(Error::TooLarge);
                    }
                    set(INFORMATION, &mut emit);
                    string(&i.title, &mut emit);
                    varint(i.pairs.len() as u64, &mut emit);
                    for (label, value) in &i.pairs {
                        string(label, &mut emit);
                        string(value, &mut emit);
                    }
                }
            }
        }
        Message::Report(report) => {
            validate_report(report)?;
            emit(&[VERSION, REPORT]);
            emit(&report.relay.0);
            target(report.target, &mut emit);
            varint(report.revision, &mut emit);
            emit(&[report.result as u8]);
        }
        Message::Heartbeat(heartbeat) => {
            emit(&[VERSION, HEARTBEAT]);
            emit(&heartbeat.relay.0);
            varint(heartbeat.uptime_seconds, &mut emit);
            match heartbeat.rssi_dbm {
                Some(dbm) => emit(&[1, dbm as u8]),
                None => emit(&[0]),
            }
            varint(heartbeat.enrolled_count.into(), &mut emit);
        }
    }
    Ok(())
}

/// Decode a single bounded record, rejecting trailing bytes. PlainText borrows the input.
pub fn decode(bytes: &[u8]) -> Result<Message<'_>, Error> {
    if bytes.len() > MAX_RECORD_BYTES {
        return Err(Error::TooLarge);
    }
    let mut input = Reader(bytes);
    if input.byte()? != VERSION {
        return Err(Error::UnsupportedVersion);
    }
    let message = match input.byte()? {
        CONTENT => Message::Content(Content {
            target: input.target()?,
            revision: revision(input.varint()?)?,
            issued_at: if input.present()? { Some(input.varint()?) } else { None },
            operation: input.operation()?,
        }),
        REPORT => {
            let report = Report {
                relay: input.id()?,
                target: input.target()?,
                revision: input.varint()?,
                result: match input.byte()? {
                    0 => ReportResult::Accepted,
                    1 => ReportResult::Transferred,
                    2 => ReportResult::Applied,
                    3 => ReportResult::Rejected,
                    4 => ReportResult::PendingTemplate,
                    5 => ReportResult::RenderFailed,
                    _ => return Err(Error::InvalidTag),
                },
            };
            validate_report(&report)?;
            Message::Report(report)
        }
        HEARTBEAT => Message::Heartbeat(Heartbeat {
            relay: input.id()?,
            uptime_seconds: input.varint()?,
            rssi_dbm: if input.present()? {
                Some(input.byte()? as i8)
            } else {
                None
            },
            enrolled_count: input.u16()?,
        }),
        _ => return Err(Error::UnsupportedCategory),
    };
    if !input.0.is_empty() {
        return Err(Error::TrailingBytes);
    }
    Ok(message)
}

/// Validate both the category and the target derived from the route.
/// Callers still need to authenticate the sender and check assignment.
pub fn decode_content(bytes: &[u8], expected: Target) -> Result<Content<'_>, Error> {
    match decode(bytes)? {
        Message::Content(content) if content.target == expected => Ok(content),
        Message::Content(_) => Err(Error::TargetMismatch),
        _ => Err(Error::UnsupportedCategory),
    }
}

pub(crate) struct Reader<'a>(pub(crate) &'a [u8]);

impl<'a> Reader<'a> {
    pub(crate) fn byte(&mut self) -> Result<u8, Error> {
        let (&first, rest) = self.0.split_first().ok_or(Error::Truncated)?;
        self.0 = rest;
        Ok(first)
    }

    pub(crate) fn id(&mut self) -> Result<DeviceId, Error> {
        let (id, rest) = self.0.split_first_chunk().ok_or(Error::Truncated)?;
        self.0 = rest;
        Ok(DeviceId(*id))
    }

    fn target(&mut self) -> Result<Target, Error> {
        match self.byte()? {
            RELAY => Ok(Target::Relay(self.id()?)),
            DISPLAY => Ok(Target::Display(self.id()?)),
            _ => Err(Error::InvalidTag),
        }
    }

    pub(crate) fn present(&mut self) -> Result<bool, Error> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Error::InvalidTag),
        }
    }

    pub(crate) fn varint(&mut self) -> Result<u64, Error> {
        let mut value = 0;
        for shift in (0..64).step_by(7) {
            let byte = self.byte()?;
            // Only one value bit remains in the tenth byte.
            if shift == 63 && byte > 1 {
                return Err(Error::InvalidVarint);
            }
            value |= u64::from(byte & 0x7f) << shift;
            if byte < 128 {
                if shift != 0 && byte == 0 {
                    return Err(Error::InvalidVarint);
                }
                return Ok(value);
            }
        }
        Err(Error::InvalidVarint)
    }

    pub(crate) fn u16(&mut self) -> Result<u16, Error> {
        self.varint()?.try_into().map_err(|_| Error::InvalidVarint)
    }

    fn string(&mut self) -> Result<Cow<'a, str>, Error> {
        let length = self.varint()?;
        if length > MAX_RECORD_BYTES as u64 {
            return Err(Error::TooLarge);
        }
        let (bytes, rest) = self.0.split_at_checked(length as usize).ok_or(Error::Truncated)?;
        self.0 = rest;
        Ok(str::from_utf8(bytes).map_err(|_| Error::InvalidUtf8)?.into())
    }

    fn ink(&mut self) -> Result<Option<Ink>, Error> {
        if self.present()? {
            Ink::from_index(self.byte()?).map(Some).ok_or(Error::InvalidTag)
        } else {
            Ok(None)
        }
    }

    fn align(&mut self) -> Result<Option<Align>, Error> {
        if self.present()? {
            Align::from_index(self.byte()?).map(Some).ok_or(Error::InvalidTag)
        } else {
            Ok(None)
        }
    }

    fn optional(&mut self) -> Result<Option<Cow<'a, str>>, Error> {
        if self.present()? {
            Ok(Some(self.string()?))
        } else {
            Ok(None)
        }
    }

    fn operation(&mut self) -> Result<Operation<'a>, Error> {
        match self.byte()? {
            SET => {
                let (template, revision) = (self.u16()?, self.u16()?);
                if revision != TEMPLATE_REVISION && (template, revision) != (WIFI, WIFI_STYLE) {
                    return Err(Error::UnsupportedTemplate);
                }
                Ok(match template {
                    PLAIN_TEXT => Operation::PlainText(self.string()?),
                    ANNOUNCEMENT => Operation::Announcement(Announcement {
                        title: self.string()?,
                        body: self.string()?,
                        footer: self.optional()?,
                    }),
                    WIFI => {
                        let mut wifi = Wifi {
                            ssid: self.string()?,
                            passphrase: self.string()?,
                            heading: self.optional()?,
                            network_label: self.optional()?,
                            password_label: self.optional()?,
                            scan_instruction: self.optional()?,
                            show_logo: self.present()?,
                            heading_color: None,
                            label_color: None,
                            scan_color: None,
                            heading_align: None,
                        };
                        if revision == WIFI_STYLE {
                            wifi.heading_color = self.ink()?;
                            wifi.label_color = self.ink()?;
                            wifi.scan_color = self.ink()?;
                            wifi.heading_align = self.align()?;
                            // Canonical: without a colour or alignment the record is revision 1.
                            if wifi.revision() != WIFI_STYLE {
                                return Err(Error::UnsupportedTemplate);
                            }
                        }
                        Operation::Wifi(wifi)
                    }
                    TEXT_QR => Operation::TextQr(TextQr {
                        body: self.string()?,
                        qr_text: self.string()?,
                    }),
                    INFORMATION => {
                        let title = self.string()?;
                        let count = self.varint()?;
                        if count > MAX_PAIRS as u64 {
                            return Err(Error::TooLarge);
                        }
                        let mut pairs = Vec::with_capacity(count as usize);
                        for _ in 0..count {
                            pairs.push((self.string()?, self.string()?));
                        }
                        Operation::Information(Information { title, pairs })
                    }
                    _ => return Err(Error::UnsupportedTemplate),
                })
            }
            REMOVE => Ok(Operation::RemoveOverride),
            BLANK => Ok(Operation::Blank),
            _ => Err(Error::InvalidTag),
        }
    }
}
