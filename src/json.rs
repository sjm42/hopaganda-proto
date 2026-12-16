//! Optional full-record JSON for content. REST authoring requests and standalone
//! telemetry have separate schemas. Errors deliberately omit input values.
use alloc::{
    borrow::Cow,
    string::{String, ToString},
};
use serde::{Deserialize, Deserializer, Serialize};

use crate::{
    Content, Error, MAX_RECORD_BYTES, Message, Operation, Target, VERSION, encoded_len,
    wire::{PLAIN_TEXT, TEMPLATE_REVISION},
};

pub const MAX_JSON_BYTES: usize = 16 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum JsonTarget {
    Relay(String),
    Display(String),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Values<'a> {
    #[serde(borrow)]
    text: Cow<'a, str>,
}

// Template fields may be absent on controls but must never be null.
fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(de: D) -> Result<Option<T>, D::Error> {
    T::deserialize(de).map(Some)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record<'a> {
    version: u8,
    category: Cow<'a, str>,
    target: JsonTarget,
    revision: u64,
    issued_at: Option<u64>,
    operation: Cow<'a, str>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    template_id: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    template_revision: Option<u16>,
    #[serde(
        borrow,
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    values: Option<Values<'a>>,
}

// Serde can deserialize a struct from a positional array. This schema has no
// arrays. Bound string scratch space here before Serde unescapes any values.
// Leave syntax, UTF-8 and surrogate-pair validation to serde_json.
fn check_input(bytes: &[u8]) -> Result<(), Error> {
    if bytes.len() > MAX_JSON_BYTES {
        return Err(Error::TooLarge);
    }
    let mut input = bytes.iter().copied();
    while let Some(byte) = input.next() {
        match byte {
            b'[' => return Err(Error::InvalidJson),
            b'"' => {}
            _ => continue,
        }
        let mut length = 0;
        loop {
            length += match input.next().ok_or(Error::InvalidJson)? {
                b'"' => break,
                b'\\' if input.next().ok_or(Error::InvalidJson)? == b'u' => {
                    let mut code = 0;
                    for _ in 0..4 {
                        let digit = char::from(input.next().ok_or(Error::InvalidJson)?);
                        code = code * 16 + digit.to_digit(16).ok_or(Error::InvalidJson)?;
                    }
                    // Each half of a valid surrogate pair contributes two of four bytes.
                    char::from_u32(code).map_or(2, char::len_utf8)
                }
                _ => 1,
            };
            if length > MAX_RECORD_BYTES {
                return Err(Error::TooLarge);
            }
        }
    }
    Ok(())
}

/// Decode a full content record. Check the transport cap before parsing and the
/// complete binary size after unescaping. Unescaped text can borrow the input.
pub fn decode(bytes: &[u8]) -> Result<Message<'_>, Error> {
    check_input(bytes)?;
    let record: Record<'_> = serde_json::from_slice(bytes).map_err(|_| Error::InvalidJson)?;
    if record.version != VERSION {
        return Err(Error::UnsupportedVersion);
    }
    if record.category != "content" {
        return Err(Error::UnsupportedCategory);
    }
    let target = match record.target {
        JsonTarget::Relay(id) => Target::Relay(id.parse()?),
        JsonTarget::Display(id) => Target::Display(id.parse()?),
    };
    let operation = match (
        record.operation.as_ref(),
        record.template_id,
        record.template_revision,
        record.values,
    ) {
        ("set", Some(PLAIN_TEXT), Some(TEMPLATE_REVISION), Some(values)) => Operation::PlainText(values.text),
        ("set", Some(_), Some(_), Some(_)) => return Err(Error::UnsupportedTemplate),
        ("remove_override", None, None, None) => Operation::RemoveOverride,
        ("blank", None, None, None) => Operation::Blank,
        _ => return Err(Error::InvalidJson),
    };
    let message = Message::Content(Content {
        target,
        revision: record.revision,
        issued_at: record.issued_at,
        operation,
    });
    encoded_len(&message)?;
    Ok(message)
}

/// Serialize a validated content record. Reject reports and heartbeats.
pub fn encode(message: &Message<'_>) -> Result<String, Error> {
    let Message::Content(content) = message else {
        return Err(Error::UnsupportedCategory);
    };
    encoded_len(message)?;
    let target = match content.target {
        Target::Relay(id) => JsonTarget::Relay(id.to_string()),
        Target::Display(id) => JsonTarget::Display(id.to_string()),
    };
    let (operation, values) = match &content.operation {
        Operation::PlainText(text) => (
            "set",
            Some(Values {
                text: Cow::Borrowed(text),
            }),
        ),
        Operation::RemoveOverride => ("remove_override", None),
        Operation::Blank => ("blank", None),
    };
    let record = Record {
        version: VERSION,
        category: "content".into(),
        target,
        revision: content.revision,
        issued_at: content.issued_at,
        operation: operation.into(),
        template_id: values.as_ref().map(|_| PLAIN_TEXT),
        template_revision: values.as_ref().map(|_| TEMPLATE_REVISION),
        values,
    };
    let output = serde_json::to_string(&record).map_err(|_| Error::InvalidJson)?;
    if output.len() > MAX_JSON_BYTES {
        Err(Error::TooLarge)
    } else {
        Ok(output)
    }
}
