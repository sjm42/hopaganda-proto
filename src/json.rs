//! Optional full-record JSON for content. REST authoring requests and standalone
//! telemetry have separate schemas. Errors deliberately omit input values.
use alloc::{
    borrow::Cow,
    string::{String, ToString},
};
use core::fmt;

use serde::{
    Deserialize, Deserializer, Serialize,
    de::{MapAccess, SeqAccess, Visitor},
};
use serde_json::{Map, Number, Value};

use crate::{Content, Error, MAX_PAIRS, MAX_RECORD_BYTES, Message, Operation, Target, VERSION, encoded_len};

pub const MAX_JSON_BYTES: usize = 16 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum JsonTarget {
    Relay(String),
    Display(String),
}

/// A JSON value that rejects duplicate object keys at any depth, as typed records do. Use it for template `values`.
#[derive(Clone, Debug, PartialEq)]
pub struct Strict(pub Value);

impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        de.deserialize_any(StrictVisitor).map(Strict)
    }
}

struct StrictVisitor;

impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON without duplicate keys")
    }
    fn visit_bool<E>(self, v: bool) -> Result<Value, E> {
        Ok(Value::Bool(v))
    }
    fn visit_i64<E>(self, v: i64) -> Result<Value, E> {
        Ok(Value::Number(v.into()))
    }
    fn visit_u64<E>(self, v: u64) -> Result<Value, E> {
        Ok(Value::Number(v.into()))
    }
    fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<Value, E> {
        Number::from_f64(v)
            .map(Value::Number)
            .ok_or_else(|| E::custom("number"))
    }
    fn visit_str<E>(self, v: &str) -> Result<Value, E> {
        Ok(Value::String(v.into()))
    }
    fn visit_string<E>(self, v: String) -> Result<Value, E> {
        Ok(Value::String(v))
    }
    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_none<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut items = alloc::vec::Vec::new();
        while let Some(Strict(item)) = seq.next_element()? {
            items.push(item);
        }
        Ok(Value::Array(items))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut object = Map::new();
        while let Some((key, Strict(value))) = map.next_entry::<String, Strict>()? {
            if object.insert(key, value).is_some() {
                return Err(serde::de::Error::custom("duplicate key"));
            }
        }
        Ok(Value::Object(object))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Text<'a> {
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
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "strict")]
    values: Option<Value>,
}

fn strict<'de, D: Deserializer<'de>>(de: D) -> Result<Option<Value>, D::Error> {
    Strict::deserialize(de).map(|s| Some(s.0))
}

/// The `values` object of template `template_id`, as REST and MQTT editors submit it. Serde could read a struct
/// from a positional array, so `values` must be an object.
pub fn operation(template_id: u16, template_revision: u16, values: Value) -> Result<Operation<'static>, Error> {
    let revision_known = template_revision == 1 || (template_id == 3 && template_revision == 2);
    if !revision_known || !(1..=5).contains(&template_id) {
        return Err(Error::UnsupportedTemplate);
    }
    if !values.is_object() {
        return Err(Error::InvalidJson);
    }
    let invalid = |_| Error::InvalidJson;
    let operation = match template_id {
        1 => Operation::PlainText(serde_json::from_value::<Text<'static>>(values).map_err(invalid)?.text),
        2 => Operation::Announcement(serde_json::from_value(values).map_err(invalid)?),
        3 => Operation::Wifi(serde_json::from_value(values).map_err(invalid)?),
        4 => Operation::TextQr(serde_json::from_value(values).map_err(invalid)?),
        _ => Operation::Information(serde_json::from_value(values).map_err(invalid)?),
    };
    if let Operation::Information(i) = &operation
        && i.pairs.len() > MAX_PAIRS
    {
        return Err(Error::TooLarge);
    }
    // Colours and alignment need revision 2, which a revision 1 reader would refuse rather than draw wrong.
    if let Operation::Wifi(w) = &operation
        && template_revision < w.revision()
    {
        return Err(Error::UnsupportedTemplate);
    }
    Ok(operation)
}

/// Template ID, revision and `values` object of a `Set`. `None` for the controls.
pub fn values(operation: &Operation<'_>) -> Result<Option<(u16, u16, Value)>, Error> {
    let Some((id, revision)) = operation.template() else {
        return Ok(None);
    };
    let value = match operation {
        Operation::PlainText(text) => serde_json::to_value(Text {
            text: Cow::Borrowed(text),
        }),
        Operation::Announcement(a) => serde_json::to_value(a),
        Operation::Wifi(w) => serde_json::to_value(w),
        Operation::TextQr(t) => serde_json::to_value(t),
        Operation::Information(i) => serde_json::to_value(i),
        Operation::RemoveOverride | Operation::Blank => return Ok(None),
    };
    Ok(Some((id, revision, value.map_err(|_| Error::InvalidJson)?)))
}

// Bound string scratch space and the number of arrays (Information pairs) before Serde allocates or unescapes
// anything. The record itself must be an object. Leave syntax, UTF-8 and surrogate pairs to serde_json.
fn check_input(bytes: &[u8]) -> Result<(), Error> {
    if bytes.len() > MAX_JSON_BYTES {
        return Err(Error::TooLarge);
    }
    if bytes.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
        return Err(Error::InvalidJson);
    }
    let mut arrays = 0;
    let mut input = bytes.iter().copied();
    while let Some(byte) = input.next() {
        match byte {
            b'[' => {
                arrays += 1;
                if arrays > MAX_PAIRS + 1 {
                    return Err(Error::TooLarge);
                }
                continue;
            }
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
        ("set", Some(id), Some(revision), Some(values)) => operation(id, revision, values)?,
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
    let template = values(&content.operation)?;
    let operation = match (&content.operation, &template) {
        (_, Some(_)) => "set",
        (Operation::RemoveOverride, None) => "remove_override",
        _ => "blank",
    };
    let record = Record {
        version: VERSION,
        category: "content".into(),
        target,
        revision: content.revision,
        issued_at: content.issued_at,
        operation: operation.into(),
        template_id: template.as_ref().map(|t| t.0),
        template_revision: template.as_ref().map(|t| t.1),
        values: template.map(|t| t.2),
    };
    let output = serde_json::to_string(&record).map_err(|_| Error::InvalidJson)?;
    if output.len() > MAX_JSON_BYTES {
        Err(Error::TooLarge)
    } else {
        Ok(output)
    }
}
