use hopaganda_proto::{
    Align, Announcement, Content, DeviceId, Error, Heartbeat, Information, Ink, MAX_PAIRS, MAX_RECORD_BYTES, Message,
    Operation, RADIO_TARGET_BYTES, Report, ReportResult, Target, TextQr, Wifi, decode, decode_content, encode,
    encoded_len,
};
use std::borrow::Cow;

const RELAY: DeviceId = DeviceId([0, 0x11, 0x22, 0x33, 0x44, 0x55]);
const DEFAULT: Target = Target::Relay(RELAY);
const SIGN: Target = Target::Display(DeviceId([0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff]));

fn content(target: Target, revision: u64, operation: Operation<'_>) -> Message<'_> {
    Message::Content(Content {
        target,
        revision,
        issued_at: None,
        operation,
    })
}

fn plaintext(text: &str) -> Message<'_> {
    content(DEFAULT, 1, Operation::PlainText(text.into()))
}

// Read the hand-derived hex directly so a documentation edit also runs against the codec.
fn vectors() -> Vec<Vec<u8>> {
    include_str!("../docs/protocol.md")
        .lines()
        .filter_map(|line| line.split_once("| `01 ").map(|(_, rest)| rest))
        .map(|rest| {
            let (tail, _) = rest.split_once('`').unwrap();
            std::iter::once(1)
                .chain(tail.split_whitespace().map(|b| u8::from_str_radix(b, 16).unwrap()))
                .collect()
        })
        .collect()
}

#[test]
fn published_bytes_and_values_in_both_directions() {
    let expected = [
        plaintext("Hi"),
        content(DEFAULT, 128, Operation::PlainText("Å".into())),
        content(DEFAULT, 2, Operation::RemoveOverride),
        content(SIGN, 3, Operation::Blank),
        Message::Report(Report {
            relay: RELAY,
            target: DEFAULT,
            revision: 1,
            result: ReportResult::Accepted,
        }),
        Message::Heartbeat(Heartbeat {
            relay: RELAY,
            uptime_seconds: 300,
            rssi_dbm: Some(-55),
            enrolled_count: 0,
        }),
        content(
            DEFAULT,
            4,
            Operation::Announcement(Announcement {
                title: "Hi".into(),
                body: "Yo".into(),
                footer: Some("!".into()),
            }),
        ),
        content(
            DEFAULT,
            5,
            Operation::Wifi(Wifi {
                ssid: "Guest".into(),
                passphrase: "password".into(),
                heading: None,
                network_label: None,
                password_label: Some("Key".into()),
                scan_instruction: None,
                show_logo: true,
                heading_color: None,
                label_color: None,
                scan_color: None,
                heading_align: None,
            }),
        ),
        content(
            DEFAULT,
            6,
            Operation::TextQr(TextQr {
                body: "Hi".into(),
                qr_text: "x".into(),
            }),
        ),
        content(
            DEFAULT,
            7,
            Operation::Information(Information {
                title: "Info".into(),
                pairs: vec![("A".into(), "1".into()), ("B".into(), "2".into())],
            }),
        ),
        content(
            DEFAULT,
            8,
            Operation::Wifi(Wifi {
                ssid: "Guest".into(),
                passphrase: "password".into(),
                heading: None,
                network_label: None,
                password_label: Some("Key".into()),
                scan_instruction: None,
                show_logo: true,
                heading_color: None,
                label_color: Some(Ink::Red),
                scan_color: Some(Ink::Blue),
                heading_align: None,
            }),
        ),
        content(
            DEFAULT,
            9,
            Operation::Wifi(Wifi {
                ssid: "Guest".into(),
                passphrase: "password".into(),
                heading: None,
                network_label: None,
                password_label: Some("Key".into()),
                scan_instruction: None,
                show_logo: true,
                heading_color: None,
                label_color: None,
                scan_color: None,
                heading_align: Some(Align::Right),
            }),
        ),
    ];
    let fixtures = vectors();
    assert_eq!(fixtures.len(), expected.len());
    for (bytes, value) in fixtures.iter().zip(expected) {
        let decoded = decode(bytes).unwrap();
        assert_eq!(decoded, value);
        assert_eq!(encoded_len(&value), Ok(bytes.len()));
        assert_eq!(encode(&value).unwrap(), *bytes);
        assert_eq!(encode(&decoded).unwrap(), *bytes);
    }
}

#[test]
fn reject_every_truncation_and_trailing_data() {
    for mut bytes in vectors() {
        for end in 0..bytes.len() {
            assert_eq!(decode(&bytes[..end]), Err(Error::Truncated));
        }
        bytes.push(0);
        assert_eq!(decode(&bytes), Err(Error::TrailingBytes));
    }
}

#[test]
fn reject_invalid_headers_tags_and_values() {
    let fixtures = vectors();
    for (vector, offset, value, error) in [
        (0, 0, 2, Error::UnsupportedVersion),
        (0, 1, 3, Error::UnsupportedCategory),
        (0, 1, 255, Error::UnsupportedCategory),
        (0, 2, 2, Error::InvalidTag),
        (0, 9, 0, Error::ZeroRevision),
        (0, 10, 2, Error::InvalidTag),
        (0, 11, 3, Error::InvalidTag),
        (0, 12, 6, Error::UnsupportedTemplate),
        (0, 13, 2, Error::UnsupportedTemplate),
        (0, 14, 3, Error::Truncated),
        (0, 15, 0xff, Error::InvalidUtf8),
        (4, 2, 1, Error::TargetMismatch),
        (4, 15, 0, Error::ZeroRevision),
        (4, 16, 2, Error::InvalidReport),
        (4, 16, 6, Error::InvalidTag),
        (5, 10, 2, Error::InvalidTag),
    ] {
        let mut bytes = fixtures[vector].clone();
        bytes[offset] = value;
        assert_eq!(decode(&bytes), Err(error), "vector {vector}, offset {offset}");
    }
    assert_eq!(decode(&[2]), Err(Error::UnsupportedVersion));
    assert_eq!(encode(&content(DEFAULT, 0, Operation::Blank)), Err(Error::ZeroRevision));
}

#[test]
fn invalid_lengths_nonminimal_and_overflowing_varints() {
    let fixtures = vectors();
    let prefix = &fixtures[0][..9];
    for tail in [
        &[0x81, 0][..],
        &[0x80; 10],
        &[0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 2],
    ] {
        assert_eq!(decode(&[prefix, tail].concat()), Err(Error::InvalidVarint));
    }
    let overflow16 = [0x80, 0x80, 4];
    for prefix in [&fixtures[0][..12], &fixtures[5][..12]] {
        assert_eq!(decode(&[prefix, &overflow16].concat()), Err(Error::InvalidVarint));
    }
    assert_eq!(
        decode(&[&fixtures[0][..14], &[0x81, 0x20]].concat()),
        Err(Error::TooLarge)
    );
    assert_eq!(
        decode(&[&fixtures[0][..14], &[0x82, 0, b'H', b'i']].concat()),
        Err(Error::InvalidVarint)
    );
}

#[test]
fn size_is_in_bytes_and_includes_the_whole_record() {
    let text = "Å".repeat(2040);
    let mut bytes = encode(&plaintext(&text)).unwrap();
    assert_eq!(bytes.len(), MAX_RECORD_BYTES);
    assert!(bytes.len() > RADIO_TARGET_BYTES);
    assert_eq!(&bytes[14..16], &[0xf0, 0x1f]);
    let record = decode_content(&bytes, DEFAULT).unwrap();
    assert!(matches!(record.operation, Operation::PlainText(Cow::Borrowed(value)) if value == text));
    assert_eq!(encode(&plaintext(&(text + "!"))), Err(Error::TooLarge));
    bytes.push(0);
    assert_eq!(decode(&bytes), Err(Error::TooLarge));
}

#[test]
fn optional_fields_and_integer_boundaries() {
    let messages = [
        Message::Content(Content {
            target: SIGN,
            revision: u64::MAX,
            issued_at: Some(u64::MAX),
            operation: Operation::Blank,
        }),
        Message::Heartbeat(Heartbeat {
            relay: RELAY,
            uptime_seconds: u64::MAX,
            rssi_dbm: None,
            enrolled_count: u16::MAX,
        }),
        Message::Heartbeat(Heartbeat {
            relay: RELAY,
            uptime_seconds: 0,
            rssi_dbm: Some(-128),
            enrolled_count: 128,
        }),
    ];
    for message in messages {
        assert_eq!(decode(&encode(&message).unwrap()).unwrap(), message);
    }
    let stamp = Message::Content(Content {
        target: DEFAULT,
        revision: 7,
        issued_at: Some(128),
        operation: Operation::Blank,
    });
    assert_eq!(&encode(&stamp).unwrap()[9..], &[7, 1, 0x80, 1, 2]);
}

#[test]
fn only_external_displays_have_delivery_progress() {
    for (code, result) in [
        ReportResult::Accepted,
        ReportResult::Transferred,
        ReportResult::Applied,
        ReportResult::Rejected,
        ReportResult::PendingTemplate,
        ReportResult::RenderFailed,
    ]
    .into_iter()
    .enumerate()
    {
        let mut report = Report {
            relay: RELAY,
            target: SIGN,
            revision: 7,
            result,
        };
        let bytes = encode(&Message::Report(report)).unwrap();
        assert_eq!(bytes[16], code as u8);
        assert_eq!(decode(&bytes), Ok(Message::Report(report)));
        report.target = DEFAULT;
        if code != 0 {
            assert_eq!(encode(&Message::Report(report)), Err(Error::InvalidReport));
        }
    }
}

#[test]
fn canonical_ids_and_topic_binding() {
    assert_eq!(RELAY.to_string(), "001122334455");
    assert_eq!("001122334455".parse(), Ok(RELAY));
    for id in [
        "00112233445",
        "aabbccddeeff0",
        "AABBCCDDEEFF",
        "aabbccddeezz",
        "å1122334455",
    ] {
        assert_eq!(id.parse::<DeviceId>(), Err(Error::InvalidId));
    }
    let fixtures = vectors();
    for target in [SIGN, Target::Display(RELAY), Target::Relay(DeviceId([0; 6]))] {
        assert_eq!(decode_content(&fixtures[0], target), Err(Error::TargetMismatch));
    }
    assert_eq!(decode_content(&fixtures[4], DEFAULT), Err(Error::UnsupportedCategory));
}

#[test]
fn debug_output_omits_display_text() {
    assert!(!format!("{:?}", plaintext("fictional-guest-pass")).contains("fictional-guest-pass"));
}

#[test]
fn every_accepted_single_byte_mutation_is_canonical() {
    for mut bytes in vectors() {
        for offset in 0..bytes.len() {
            let original = bytes[offset];
            for replacement in 0..=u8::MAX {
                bytes[offset] = replacement;
                if let Ok(value) = decode(&bytes) {
                    assert_eq!(encode(&value).unwrap(), bytes);
                }
            }
            bytes[offset] = original;
        }
    }
}

#[test]
fn wifi_colours_need_revision_2_and_valid_inks() {
    let fixtures = vectors();
    let coloured = fixtures[10].clone();
    // The template revision byte, then the three colour options and the alignment option at the end.
    let at = coloured.len() - 6;
    assert_eq!(&coloured[13..14], &[2]);
    // An ink index past green, a bad option byte, and revision 2 without any colour or alignment are refused.
    let mut bad = coloured.clone();
    bad[at + 2] = 5;
    assert_eq!(decode(&bad), Err(Error::InvalidTag));
    let mut bad = coloured.clone();
    bad[at] = 2;
    assert_eq!(decode(&bad), Err(Error::InvalidTag));
    let mut plain = coloured[..at].to_vec();
    plain.extend([0, 0, 0, 0]);
    assert_eq!(decode(&plain), Err(Error::UnsupportedTemplate));
    // An alignment past right is refused.
    let mut aligned = fixtures[11].clone();
    *aligned.last_mut().unwrap() = 3;
    assert_eq!(decode(&aligned), Err(Error::InvalidTag));
    // The revision 1 record with style bytes appended has trailing data.
    let mut appended = fixtures[7].clone();
    appended.extend([0, 1, 1, 1, 3, 0]);
    assert_eq!(decode(&appended), Err(Error::TrailingBytes));
    // Other templates stay at revision 1.
    let mut text = fixtures[0].clone();
    text[13] = 2;
    assert_eq!(decode(&text), Err(Error::UnsupportedTemplate));
}

#[test]
fn template_fields_are_checked() {
    let fixtures = vectors();
    // Wifi show_logo must be 0 or 1; an Information count above the limit is rejected before reading pairs.
    let mut wifi = fixtures[7].clone();
    *wifi.last_mut().unwrap() = 2;
    assert_eq!(decode(&wifi), Err(Error::InvalidTag));
    let mut info = fixtures[9].clone();
    info[19] = MAX_PAIRS as u8 + 1;
    assert_eq!(decode(&info), Err(Error::TooLarge));
    let many = Information {
        title: "".into(),
        pairs: vec![("".into(), "".into()); MAX_PAIRS + 1],
    };
    assert_eq!(
        encode(&content(DEFAULT, 1, Operation::Information(many))),
        Err(Error::TooLarge)
    );
    // Unassigned template and revision.
    let mut text = fixtures[0].clone();
    text[13] = 2;
    assert_eq!(decode(&text), Err(Error::UnsupportedTemplate));
}

#[test]
fn owned_operations_keep_every_field() {
    for bytes in vectors() {
        if let Ok(Message::Content(c)) = decode(&bytes) {
            assert_eq!(c.operation.clone().into_owned(), c.operation);
        }
    }
}
