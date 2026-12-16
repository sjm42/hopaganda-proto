#![cfg(feature = "json")]

use hopaganda_proto::{Content, DeviceId, Error, Message, Operation, Target, encode, json};

fn example() -> &'static str {
    include_str!("../docs/protocol.md")
        .split("```json")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap()
}

#[test]
fn published_full_record_matches_the_first_binary_vector() {
    let message = json::decode(example().as_bytes()).unwrap();
    assert_eq!(
        encode(&message).unwrap(),
        b"\x01\0\0\0\x11\x22\x33\x44\x55\x01\0\0\x01\x01\x02Hi"
    );
    let output = json::encode(&message).unwrap();
    assert_eq!(json::decode(output.as_bytes()), Ok(message));
}

#[test]
fn controls_and_escaped_utf8_round_trip() {
    for operation in [
        Operation::Blank,
        Operation::RemoveOverride,
        Operation::PlainText("[a]\nÅ😃\"".into()),
    ] {
        let message = Message::Content(Content {
            target: Target::Display(DeviceId([0xab; 6])),
            revision: u64::MAX,
            issued_at: Some(0),
            operation,
        });
        let value = json::encode(&message).unwrap();
        assert_eq!(json::decode(value.as_bytes()), Ok(message));
    }
}

#[test]
fn reject_ambiguous_or_partial_records() {
    for bad in [
        example().replace("001122334455", "0011223344AA"),
        example().replace(r#""revision": 1"#, r#""revision": 0"#),
        example().replace(r#""version": 1"#, r#""version": 2"#),
        example().replace(r#""version": 1"#, r#""version": 1, "version": 1"#),
        example().replace("content", "report"),
        example().replace("set", "blank"),
        example().replace("template_id", "unknown"),
        example().replace(r#""template_revision": 1"#, r#""template_revision": 2"#),
        example().replace(r#"{"text": "Hi"}"#, r#"["Hi"]"#),
        example().replace(r#"{"text": "Hi"}"#, r#"{"text": "Hi","other":null}"#),
        example().replace(r#"{"relay":"#, r#"{"display":"001122334455","relay":"#),
        format!("{}x", example()),
        r#"{"template_id":1,"template_revision":1,"values":{"text": "Hi"}}"#.to_owned(),
    ] {
        assert!(json::decode(bad.as_bytes()).is_err(), "{bad}");
    }
}

#[test]
fn enforce_transport_and_unescaped_binary_limits() {
    assert_eq!(
        json::decode(&vec![b' '; json::MAX_JSON_BYTES + 1]),
        Err(Error::TooLarge)
    );
    let large = example().replace("Hi", &r"\n".repeat(4090));
    assert_eq!(json::decode(large.as_bytes()), Err(Error::TooLarge));
    let compact = example().replace("Hi", &r"\u00c5".repeat(2040));
    assert!(json::decode(compact.as_bytes()).is_ok());
}

#[test]
fn check_escaped_size_without_rejecting_literals_or_surrogate_pairs() {
    let escaped = example().replace("Hi", &r"\ud83d\ude03".repeat(1020));
    let decoded = json::decode(escaped.as_bytes()).unwrap();
    assert_eq!(encode(&decoded).unwrap().len(), 4096);
    let invalid = example().replace("Hi", r"\ud83d");
    assert_eq!(json::decode(invalid.as_bytes()), Err(Error::InvalidJson));
    let too_large = example().replace("Hi", &r"\n".repeat(4097));
    assert_eq!(json::decode(too_large.as_bytes()), Err(Error::TooLarge));
    let output = Message::Content(Content {
        target: Target::Relay(DeviceId([1; 6])),
        revision: 1,
        issued_at: None,
        operation: Operation::PlainText("\0".repeat(3000).into()),
    });
    assert_eq!(json::encode(&output), Err(Error::TooLarge));
}
