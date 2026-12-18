#![cfg(feature = "json")]

use hopaganda_proto::{Content, DeviceId, Error, Ink, Message, Operation, Target, encode, json};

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

fn template_record(id: u16, values: &str) -> String {
    format!(
        r#"{{"version":1,"category":"content","target":{{"relay":"001122334455"}},"revision":9,"issued_at":null,
        "operation":"set","template_id":{id},"template_revision":1,"values":{values}}}"#
    )
}

#[test]
fn template_values_round_trip_through_json_and_wire() {
    for (id, values) in [
        (2, r#"{"title":"Hi","body":"Yo","footer":"!"}"#),
        (2, r#"{"title":"Hi","body":"Yo"}"#),
        (
            3,
            r#"{"ssid":"Guest","passphrase":"password","password_label":"Key","show_logo":true}"#,
        ),
        (4, r#"{"body":"Hi","qr_text":"x"}"#),
        (5, r#"{"title":"Info","pairs":[["A","1"],["B","2"]]}"#),
    ] {
        let record = template_record(id, values);
        let message = json::decode(record.as_bytes()).unwrap();
        let Message::Content(content) = &message else { panic!() };
        assert_eq!(content.operation.template(), Some((id, 1)));
        let wire = encode(&message).unwrap();
        assert_eq!(hopaganda_proto::decode(&wire).unwrap(), message);
        assert_eq!(
            json::decode(json::encode(&message).unwrap().as_bytes()),
            Ok(message.clone())
        );
        // The editor helpers see the same values.
        let (tid, revision, object) = json::values(&content.operation).unwrap().unwrap();
        assert_eq!(
            json::operation(tid, revision, object),
            Ok(content.operation.clone().into_owned())
        );
    }
}

#[test]
fn wifi_colours_use_template_revision_2() {
    let values = r#"{"ssid":"Guest","passphrase":"password","show_logo":true,"label_color":"red","scan_color":"blue"}"#;
    let record = template_record(3, values).replace(r#""template_revision":1"#, r#""template_revision":2"#);
    let message = json::decode(record.as_bytes()).unwrap();
    let Message::Content(content) = &message else { panic!() };
    let Operation::Wifi(wifi) = &content.operation else {
        panic!()
    };
    assert_eq!(
        (wifi.heading_color, wifi.label_color, wifi.scan_color),
        (None, Some(Ink::Red), Some(Ink::Blue))
    );
    assert_eq!(content.operation.template(), Some((3, 2)));
    assert_eq!(hopaganda_proto::decode(&encode(&message).unwrap()).unwrap(), message);
    assert_eq!(
        json::decode(json::encode(&message).unwrap().as_bytes()),
        Ok(message.clone())
    );
    // Colours under revision 1, an unknown ink, or revision 2 of another template are refused.
    assert_eq!(
        json::decode(template_record(3, values).as_bytes()),
        Err(Error::UnsupportedTemplate)
    );
    let pink = record.replace(r#""blue""#, r#""pink""#);
    assert_eq!(json::decode(pink.as_bytes()), Err(Error::InvalidJson));
    // An alignment alone needs revision 2 as well; it is spelled left, center or right.
    let aligned = r#"{"ssid":"Guest","passphrase":"password","show_logo":true,"heading_align":"center"}"#;
    assert_eq!(
        json::decode(template_record(3, aligned).as_bytes()),
        Err(Error::UnsupportedTemplate)
    );
    let record = template_record(3, aligned).replace(r#""template_revision":1"#, r#""template_revision":2"#);
    let Ok(Message::Content(content)) = json::decode(record.as_bytes()) else {
        panic!("aligned Wifi")
    };
    let Operation::Wifi(wifi) = &content.operation else {
        panic!()
    };
    assert_eq!(wifi.heading_align, Some(hopaganda_proto::Align::Center));
    let middle = record.replace(r#""center""#, r#""middle""#);
    assert_eq!(json::decode(middle.as_bytes()), Err(Error::InvalidJson));
    let announcement = template_record(2, r#"{"title":"Hi","body":"Yo"}"#)
        .replace(r#""template_revision":1"#, r#""template_revision":2"#);
    assert_eq!(json::decode(announcement.as_bytes()), Err(Error::UnsupportedTemplate));
}

#[test]
fn template_values_are_strict() {
    for (id, values, error) in [
        (2, r#"["Hi","Yo",null]"#, Error::InvalidJson),
        (2, r#"{"title":"Hi"}"#, Error::InvalidJson),
        (2, r#"{"title":"Hi","body":"Yo","extra":1}"#, Error::InvalidJson),
        (2, r#"{"title":"Hi","body":"Yo","body":"No"}"#, Error::InvalidJson),
        (
            5,
            r#"{"title":"Info","pairs":[["A","1"]],"pairs":[]}"#,
            Error::InvalidJson,
        ),
        (
            3,
            r#"{"ssid":"Guest","passphrase":"p","show_logo":"yes"}"#,
            Error::InvalidJson,
        ),
        (5, r#"{"title":"Info","pairs":[["A"]]}"#, Error::InvalidJson),
        (6, r#"{"text":"Hi"}"#, Error::UnsupportedTemplate),
    ] {
        assert_eq!(
            json::decode(template_record(id, values).as_bytes()),
            Err(error),
            "{values}"
        );
    }
    let pairs = vec![r#"["a","b"]"#; 65].join(",");
    let record = template_record(5, &format!(r#"{{"title":"Info","pairs":[{pairs}]}}"#));
    assert_eq!(json::decode(record.as_bytes()), Err(Error::TooLarge));
    assert_eq!(json::decode(b"[1]"), Err(Error::InvalidJson));
}
