// SPDX-License-Identifier: MIT
//! Hand-derived link vectors from `docs/link.md`. Do not regenerate them with the encoder under test.
use hopaganda_proto::{
    DeviceId, Error,
    link::{
        Features, FirmwareOffer, FrameOffer, FrameState, Hello, LINK_VERSION, MAX_CHUNK_BYTES, Power, PowerTimes,
        Reject, Request, Response, SettingsOffer, SettingsState, Start, Status, advertisement, decode_request,
        decode_response, encode_request, encode_response, parse_advertisement,
    },
};

fn hex(text: &str) -> Vec<u8> {
    text.split_whitespace()
        .map(|pair| u8::from_str_radix(pair, 16).unwrap())
        .collect()
}

const DISPLAY: DeviceId = DeviceId([0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff]);
const RELAY: DeviceId = DeviceId([0x00, 0x11, 0x22, 0x33, 0x44, 0x55]);

fn minimal() -> Hello<'static> {
    Hello {
        display: DISPLAY,
        model: "E1002",
        firmware: "0.1.0",
        build: None,
        width: 800,
        height: 480,
        format: 3,
        features: Features(0x0f),
        start: Start::Timer,
        battery_mv: None,
        power: None,
        relay_rssi_dbm: None,
        stored: None,
        applied: None,
        settings: None,
        address: None,
    }
}

/// Identity (ID, model, firmware, build), panel (800 = a0 06, 480 = e0 03, format 3), features, start (3, timer), then
/// battery, power, relay signal, stored and applied frame, each absent.
const MINIMAL: &str =
    "01 00 aa bb cc dd ee ff 05 45 31 30 30 32 05 30 2e 31 2e 30 00 a0 06 e0 03 03 0f 03 00 00 00 00 00";
/// Byte positions in [`MINIMAL`].
const FORMAT_AT: usize = 25;
const START_AT: usize = 27;
const BATTERY_AT: usize = 28;
const POWER_AT: usize = 29;
const RSSI_AT: usize = 30;
const STORED_AT: usize = 31;

fn full_bytes() -> Vec<u8> {
    let fingerprint = ["11"; 32].join(" ");
    hex(&format!(
        "01 00 aa bb cc dd ee ff 05 45 31 30 30 32 05 30 2e 31 2e 30 01 {} a0 06 e0 03 03 0f \
         04 01 f4 1c 01 01 01 c3 01 04 {fingerprint} 01 04 {fingerprint}",
        ["5a"; 32].join(" ")
    ))
}

/// In [`full_bytes`]: the power state after its flag, and the stored frame's revision.
const FULL_POWER_AT: usize = 64;
const FULL_REVISION_AT: usize = 68;

fn full() -> Hello<'static> {
    let state = FrameState {
        revision: 4,
        fingerprint: [0x11; 32],
    };
    Hello {
        build: Some([0x5a; 32]),
        start: Start::Button,
        battery_mv: Some(3700),
        power: Some(Power::Charging),
        relay_rssi_dbm: Some(-61),
        stored: Some(state),
        applied: Some(state),
        ..minimal()
    }
}

#[test]
fn hello_vectors_round_trip() {
    for (bytes, hello) in [(hex(MINIMAL), minimal()), (full_bytes(), full())] {
        assert_eq!(decode_request(&bytes), Ok(Request::Hello(hello)));
        assert_eq!(encode_request(&Request::Hello(hello)).unwrap(), bytes);
    }
    assert_eq!(full_bytes().len(), 135);
    // Each power state is one byte after the present flag: battery, charging, charged, external without charging.
    for (byte, power) in [
        (0, Power::Battery),
        (1, Power::Charging),
        (2, Power::Charged),
        (3, Power::External),
    ] {
        let mut bytes = full_bytes();
        bytes[FULL_POWER_AT] = byte;
        let hello = Hello {
            power: Some(power),
            ..full()
        };
        assert_eq!(decode_request(&bytes), Ok(Request::Hello(hello)));
        assert_eq!(encode_request(&Request::Hello(hello)).unwrap(), bytes);
    }
    let mut unknown = full_bytes();
    unknown[FULL_POWER_AT] = 4;
    assert_eq!(decode_request(&unknown), Err(Error::InvalidTag));
}

#[test]
fn relay_signal_is_bounded() {
    // 127 is the controller's "unavailable"; +21 dBm is beyond any BLE receiver.
    let signal = |byte: u8| {
        let mut bytes = hex(MINIMAL);
        bytes.splice(RSSI_AT..=RSSI_AT, [1, byte]);
        bytes
    };
    for byte in [0x7f, 0x15] {
        assert_eq!(decode_request(&signal(byte)), Err(Error::InvalidTag));
    }
    let bytes = signal(0x81);
    let Ok(Request::Hello(hello)) = decode_request(&bytes) else {
        panic!("-127 dBm is valid")
    };
    assert_eq!(hello.relay_rssi_dbm, Some(-127));
    for dbm in [21, 127] {
        let hello = Hello {
            relay_rssi_dbm: Some(dbm),
            ..minimal()
        };
        assert_eq!(encode_request(&Request::Hello(hello)), Err(Error::InvalidTag));
    }
}

#[test]
fn response_vectors_round_trip() {
    let cases = [
        (
            "01 00 00 11 22 33 44 55 00 00",
            Response::Welcome {
                relay: RELAY,
                status: Status::Enrolled,
                utc_ms: None,
                utc_offset_min: None,
                settings: None,
            },
        ),
        (
            "01 00 00 11 22 33 44 55 01 01 fb e4 ca 91 af 33",
            Response::Welcome {
                relay: RELAY,
                status: Status::Known,
                utc_ms: Some(1_765_000_000_123),
                utc_offset_min: None,
                settings: None,
            },
        ),
        (
            // UTC+2 hours: 120 = 0x0078, little-endian.
            "01 00 00 11 22 33 44 55 01 01 fb e4 ca 91 af 33 01 78 00",
            Response::Welcome {
                relay: RELAY,
                status: Status::Known,
                utc_ms: Some(1_765_000_000_123),
                utc_offset_min: Some(120),
                settings: None,
            },
        ),
        (
            // UTC−5 hours with the relay clock unset: −300 = 0xfed4.
            "01 00 00 11 22 33 44 55 01 00 01 d4 fe",
            Response::Welcome {
                relay: RELAY,
                status: Status::Known,
                utc_ms: None,
                utc_offset_min: Some(-300),
                settings: None,
            },
        ),
        (
            "01 00 00 11 22 33 44 55 02 00",
            Response::Welcome {
                relay: RELAY,
                status: Status::Removed,
                utc_ms: None,
                utc_offset_min: None,
                settings: None,
            },
        ),
        ("01 01 02", Response::Rejected(Reject::Unknown)),
    ];
    for (text, response) in cases {
        let bytes = hex(text);
        assert_eq!(decode_response(&bytes), Ok(response));
        assert_eq!(encode_response(&response).unwrap(), bytes);
    }
}

#[test]
fn malformed_welcome_offsets_are_rejected() {
    let welcome = |tail: &str| {
        let bytes = hex(&format!("01 00 00 11 22 33 44 55 01 00 {tail}"));
        match decode_response(&bytes)? {
            Response::Welcome { utc_offset_min, .. } => Ok(utc_offset_min),
            other => panic!("not a Welcome: {other:?}"),
        }
    };
    // 1441 minutes = 0x05a1 is past 24 hours.
    assert_eq!(welcome("01 a1 05"), Err(Error::InvalidTag));
    assert_eq!(welcome("01 78"), Err(Error::Truncated));
    assert_eq!(welcome("02 78 00"), Err(Error::InvalidTag));
    // A trailing absent settings flag is valid; anything after it is not.
    assert_eq!(welcome("01 78 00 00"), Ok(Some(120)));
    assert_eq!(welcome("01 78 00 00 00"), Err(Error::TrailingBytes));
    // An explicit absent flag decodes like the shorter Welcome.
    assert_eq!(welcome("00"), Ok(None));
    let out_of_range = Response::Welcome {
        relay: RELAY,
        status: Status::Known,
        utc_ms: None,
        utc_offset_min: Some(1441),
        settings: None,
    };
    assert_eq!(encode_response(&out_of_range), Err(Error::InvalidTag));
}

#[test]
fn malformed_hellos_are_rejected() {
    let good = hex(MINIMAL);
    // Every field is required: every shorter prefix fails.
    for end in 0..good.len() {
        assert!(decode_request(&good[..end]).is_err(), "prefix {end}");
    }
    // Explicit absent settings and address read like the shorter Hello; anything after them is trailing.
    let mut absent = good.clone();
    absent.push(0);
    assert!(decode_request(&absent).is_ok());
    absent.push(0);
    assert_eq!(decode_request(&absent), Ok(Request::Hello(minimal())));
    let mut trailing = absent.clone();
    trailing.push(0);
    assert_eq!(decode_request(&trailing), Err(Error::TrailingBytes));

    let with = |index: usize, value: u8| {
        let mut bytes = good.clone();
        bytes[index] = value;
        decode_request(&bytes).map(|_| ())
    };
    assert_eq!(with(0, 2), Err(Error::UnsupportedVersion));
    // Tag 9 is unassigned. Tag 1 is Sync, which carries no fields.
    assert_eq!(with(1, 9), Err(Error::InvalidTag));
    assert_eq!(with(1, 1), Err(Error::TrailingBytes));
    // Invalid UTF-8 in the model.
    assert_eq!(with(9, 0xff), Err(Error::InvalidUtf8));
    // Format 4 does not exist.
    assert_eq!(with(FORMAT_AT, 4), Err(Error::InvalidTag));
    // Start reason 6 does not exist; option tag 2 is invalid in every option.
    assert_eq!(with(START_AT, 6), Err(Error::InvalidTag));
    for at in [20, BATTERY_AT, POWER_AT, RSSI_AT, STORED_AT, STORED_AT + 1] {
        assert_eq!(with(at, 2), Err(Error::InvalidTag), "option at {at}");
    }

    // A zero frame revision is invalid in both directions.
    let mut zero = full_bytes();
    zero[FULL_REVISION_AT] = 0;
    assert_eq!(decode_request(&zero), Err(Error::ZeroRevision));
    let mut hello = full();
    hello.stored = Some(FrameState {
        revision: 0,
        fingerprint: [0; 32],
    });
    assert_eq!(encode_request(&Request::Hello(hello)), Err(Error::ZeroRevision));
}

#[test]
fn limits_apply_before_use() {
    let long_model = "M".repeat(17);
    let hello = Hello {
        model: &long_model,
        ..minimal()
    };
    assert_eq!(encode_request(&Request::Hello(hello)), Err(Error::TooLarge));
    // A declared model length beyond the limit fails without reading on.
    let mut bytes = hex(MINIMAL);
    bytes[8] = 17;
    assert_eq!(decode_request(&bytes), Err(Error::TooLarge));
    assert_eq!(decode_request(&vec![LINK_VERSION; 513]), Err(Error::TooLarge));
    // Zero dimensions are refused.
    let hello = Hello { width: 0, ..minimal() };
    assert_eq!(encode_request(&Request::Hello(hello)), Err(Error::InvalidTag));
}

#[test]
fn malformed_responses_are_rejected() {
    assert_eq!(
        decode_response(&hex("01 00 00 11 22 33 44 55 03")),
        Err(Error::InvalidTag)
    );
    assert_eq!(decode_response(&hex("01 01 05")), Err(Error::InvalidTag));
    assert_eq!(decode_response(&hex("01 09")), Err(Error::InvalidTag));
    assert_eq!(decode_response(&hex("01 02")), Err(Error::Truncated));
    assert_eq!(decode_response(&hex("01 01 02 00")), Err(Error::TrailingBytes));
    assert_eq!(decode_response(&hex("01 00 00 11")), Err(Error::Truncated));
}

#[test]
fn advertisement_flags() {
    assert_eq!(advertisement(true), [1, 1]);
    assert_eq!(advertisement(false), [1, 0]);
    assert_eq!(parse_advertisement(&[1, 1]), Some(true));
    assert_eq!(parse_advertisement(&[1, 0]), Some(false));
    assert_eq!(parse_advertisement(&[2, 1]), None);
    assert_eq!(parse_advertisement(&[]), None);
}

fn repeat(byte: &str) -> String {
    [byte; 32].join(" ")
}

#[test]
fn transfer_request_vectors_round_trip() {
    let stored = format!("01 03 04 {}", repeat("11"));
    let cases = [
        ("01 01".to_string(), Request::Sync),
        (
            "01 02 04 e0 03".to_string(),
            Request::Fetch {
                revision: 4,
                offset: 480,
            },
        ),
        (
            stored,
            Request::Stored(FrameState {
                revision: 4,
                fingerprint: [0x11; 32],
            }),
        ),
    ];
    for (text, request) in cases {
        let bytes = hex(&text);
        assert_eq!(decode_request(&bytes), Ok(request));
        assert_eq!(encode_request(&request).unwrap(), bytes);
    }
}

#[test]
fn transfer_response_vectors_round_trip() {
    let offer = FrameOffer {
        revision: 4,
        fingerprint: [0x22; 32],
        format: 3,
        width: 800,
        height: 480,
        bytes: 30_000,
    };
    let data = [0xde, 0xad, 0xbe, 0xef];
    let cases = [
        (
            format!("01 02 04 {} 03 a0 06 e0 03 b0 ea 01", repeat("22")),
            Response::Offer(offer),
        ),
        ("01 03".to_string(), Response::Current),
        (
            "01 04 e0 03 04 de ad be ef".to_string(),
            Response::Chunk {
                offset: 480,
                data: &data,
            },
        ),
        ("01 05".to_string(), Response::Ack),
        ("01 01 04".to_string(), Response::Rejected(Reject::Stale)),
    ];
    for (text, response) in cases {
        let bytes = hex(&text);
        assert_eq!(decode_response(&bytes), Ok(response));
        assert_eq!(encode_response(&response).unwrap(), bytes);
    }
}

#[test]
fn transfer_limits() {
    // A full chunk fits the link limit; one byte more, or an empty chunk, is refused.
    let full = vec![0x5a; MAX_CHUNK_BYTES];
    let bytes = encode_response(&Response::Chunk {
        offset: u32::MAX,
        data: &full,
    })
    .unwrap();
    assert!(bytes.len() <= 512);
    let over = vec![0; MAX_CHUNK_BYTES + 1];
    assert_eq!(
        encode_response(&Response::Chunk { offset: 0, data: &over }),
        Err(Error::TooLarge)
    );
    assert_eq!(
        encode_response(&Response::Chunk { offset: 0, data: &[] }),
        Err(Error::TooLarge)
    );
    assert_eq!(decode_response(&hex("01 04 00 00")), Err(Error::TooLarge));
    // A chunk shorter than its declared length is truncated.
    assert_eq!(decode_response(&hex("01 04 00 04 de ad")), Err(Error::Truncated));
    // Offers need a stream within the limit and valid frame parameters.
    let offer = FrameOffer {
        revision: 1,
        fingerprint: [0; 32],
        format: 3,
        width: 800,
        height: 480,
        bytes: 256 * 1024 + 1,
    };
    assert_eq!(encode_response(&Response::Offer(offer)), Err(Error::InvalidTag));
    assert_eq!(
        encode_response(&Response::Offer(FrameOffer { bytes: 0, ..offer })),
        Err(Error::InvalidTag)
    );
    assert_eq!(
        encode_response(&Response::Offer(FrameOffer {
            revision: 0,
            bytes: 1,
            ..offer
        })),
        Err(Error::ZeroRevision)
    );
    assert_eq!(
        encode_request(&Request::Fetch { revision: 0, offset: 0 }),
        Err(Error::ZeroRevision)
    );
    assert_eq!(decode_request(&hex("01 02 00 00")), Err(Error::ZeroRevision));
    // An offset beyond u32 is refused.
    assert_eq!(
        decode_request(&hex("01 02 01 80 80 80 80 10")),
        Err(Error::InvalidVarint)
    );
}

#[test]
fn firmware_vectors_round_trip() {
    let requests = [
        ("01 04".to_string(), Request::Firmware),
        (
            format!("01 05 {} e0 03", repeat("11")),
            Request::FirmwareFetch {
                digest: [0x11; 32],
                offset: 480,
            },
        ),
    ];
    for (text, request) in requests {
        let bytes = hex(&text);
        assert_eq!(decode_request(&bytes), Ok(request));
        assert_eq!(encode_request(&request).unwrap(), bytes);
    }
    // Version "0.2.1", 1,299,226 bytes (varint 9a a6 4f), digest of 0xaa.
    let offer = FirmwareOffer {
        version: "0.2.1",
        bytes: 1_299_226,
        digest: [0xaa; 32],
        build: None,
        force: false,
    };
    let bytes = hex(&format!("01 06 05 30 2e 32 2e 31 9a a6 4f {}", repeat("aa")));
    assert_eq!(decode_response(&bytes), Ok(Response::Firmware(offer)));
    assert_eq!(encode_response(&Response::Firmware(offer)).unwrap(), bytes);
    // With a build it is tag 7: the same fields, then the build and the force flag.
    for (force, flag) in [(false, "00"), (true, "01")] {
        let offer = FirmwareOffer {
            build: Some([0x5a; 32]),
            force,
            ..offer
        };
        let bytes = hex(&format!(
            "01 07 05 30 2e 32 2e 31 9a a6 4f {} {} {flag}",
            repeat("aa"),
            repeat("5a")
        ));
        assert_eq!(decode_response(&bytes), Ok(Response::Firmware(offer)));
        assert_eq!(encode_response(&Response::Firmware(offer)).unwrap(), bytes);
    }
}

#[test]
fn firmware_limits() {
    use hopaganda_proto::firmware::MAX_PACKAGE_BYTES;
    assert_eq!(MAX_PACKAGE_BYTES, 5 * 1024 * 1024 - 4096);
    let offer = |version, bytes| FirmwareOffer {
        version,
        bytes,
        digest: [0; 32],
        build: None,
        force: false,
    };
    // Forcing needs a build to compare with.
    let forced = FirmwareOffer {
        force: true,
        ..offer("0.2.1", 1)
    };
    assert_eq!(encode_response(&Response::Firmware(forced)), Err(Error::InvalidTag));
    let flag = |byte: &str| hex(&format!("01 07 01 31 01 {} {} {byte}", repeat("aa"), repeat("5a")));
    assert!(decode_response(&flag("01")).is_ok());
    assert_eq!(decode_response(&flag("02")), Err(Error::InvalidTag));
    let short = hex(&format!("01 07 01 31 01 {} {}", repeat("aa"), repeat("5a")));
    assert_eq!(decode_response(&short), Err(Error::Truncated));
    for bad in [offer("", 1), offer("0.2.1", 0), offer("0.2.1", MAX_PACKAGE_BYTES + 1)] {
        assert_eq!(encode_response(&Response::Firmware(bad)), Err(Error::InvalidTag));
    }
    assert!(encode_response(&Response::Firmware(offer("0.2.1", MAX_PACKAGE_BYTES))).is_ok());
    // An empty version, a zero length and a missing digest byte are refused on decode too.
    assert_eq!(
        decode_response(&hex(&format!("01 06 00 01 {}", repeat("aa")))),
        Err(Error::InvalidTag)
    );
    assert_eq!(
        decode_response(&hex(&format!("01 06 01 31 00 {}", repeat("aa")))),
        Err(Error::InvalidTag)
    );
    let short = hex(&format!("01 06 01 31 01 {}", repeat("aa")));
    assert_eq!(decode_response(&short[..short.len() - 1]), Err(Error::Truncated));
    assert_eq!(decode_request(&hex("01 05 11 11")), Err(Error::Truncated));
}

#[test]
fn maintenance_start() {
    let mut bytes = hex(MINIMAL);
    // 05 is a maintenance check-in, 06 is unassigned.
    let at = START_AT;
    bytes[at] = 5;
    let Ok(Request::Hello(hello)) = decode_request(&bytes) else {
        panic!("maintenance Hello")
    };
    assert_eq!(hello.start, Start::Maintenance);
    assert_eq!(encode_request(&Request::Hello(hello)).unwrap(), bytes);
    bytes[at] = 6;
    assert_eq!(decode_request(&bytes), Err(Error::InvalidTag));
}

#[test]
fn settings_messages_round_trip() {
    // MINIMAL, then settings present (01), no fingerprint (00), local fields 0 and 11: 0x801 = 81 10.
    let state = Hello {
        settings: Some(SettingsState {
            fingerprint: None,
            local: 0x801,
        }),
        ..minimal()
    };
    let bytes = hex(&format!("{MINIMAL} 01 00 81 10"));
    assert_eq!(decode_request(&bytes), Ok(Request::Hello(state)));
    assert_eq!(encode_request(&Request::Hello(state)).unwrap(), bytes);
    let held = Hello {
        settings: Some(SettingsState {
            fingerprint: Some([0x22; 32]),
            local: 0,
        }),
        ..minimal()
    };
    let bytes = hex(&format!("{MINIMAL} 01 01 {} 00", ["22"; 32].join(" ")));
    assert_eq!(decode_request(&bytes), Ok(Request::Hello(held)));
    assert_eq!(encode_request(&Request::Hello(held)).unwrap(), bytes);

    // In maintenance at 192.0.2.17: no settings (00), then the address (01 c0 00 02 11).
    let serving = Hello {
        start: Start::Maintenance,
        address: Some([192, 0, 2, 17]),
        ..minimal()
    };
    let mut bytes = hex(&format!("{MINIMAL} 00 01 c0 00 02 11"));
    bytes[START_AT] = 5;
    assert_eq!(decode_request(&bytes), Ok(Request::Hello(serving)));
    assert_eq!(encode_request(&Request::Hello(serving)).unwrap(), bytes);
    assert_eq!(decode_request(&bytes[..bytes.len() - 1]), Err(Error::Truncated));
    // After settings.
    let both = Hello {
        address: Some([192, 0, 2, 17]),
        ..state
    };
    let bytes = hex(&format!("{MINIMAL} 01 00 81 10 01 c0 00 02 11"));
    assert_eq!(decode_request(&bytes), Ok(Request::Hello(both)));
    assert_eq!(encode_request(&Request::Hello(both)).unwrap(), bytes);

    // Known, clock unset (00), no offset but settings follow (00), settings (01), fingerprint, reset local (01).
    let welcome = Response::Welcome {
        relay: RELAY,
        status: Status::Known,
        utc_ms: None,
        utc_offset_min: None,
        settings: Some(SettingsOffer {
            fingerprint: [0x33; 32],
            reset_local: true,
            maintenance: false,
            managed: false,
        }),
    };
    let bytes = hex(&format!(
        "01 00 00 11 22 33 44 55 01 00 00 01 {} 01",
        ["33"; 32].join(" ")
    ));
    assert_eq!(decode_response(&bytes), Ok(welcome));
    assert_eq!(encode_response(&welcome).unwrap(), bytes);
    // Flags 03: drop local values and enter maintenance. Unknown bits are refused.
    let both = Response::Welcome {
        relay: RELAY,
        status: Status::Known,
        utc_ms: None,
        utc_offset_min: None,
        settings: Some(SettingsOffer {
            fingerprint: [0x33; 32],
            reset_local: true,
            maintenance: true,
            managed: false,
        }),
    };
    let mut flagged = bytes.clone();
    *flagged.last_mut().unwrap() = 3;
    assert_eq!(decode_response(&flagged), Ok(both));
    assert_eq!(encode_response(&both).unwrap(), flagged);
    let mut bad = bytes.clone();
    *bad.last_mut().unwrap() = 0x0d;
    assert_eq!(decode_response(&bad), Err(Error::InvalidTag));
    assert_eq!(decode_response(&bytes[..bytes.len() - 1]), Err(Error::Truncated));

    assert_eq!(encode_request(&Request::Settings).unwrap(), hex("01 06"));
    assert_eq!(decode_request(&hex("01 06")), Ok(Request::Settings));
    assert_eq!(decode_request(&hex("01 06 00")), Err(Error::TrailingBytes));

    let times = |battery_since, full| Request::PowerTimes(PowerTimes { battery_since, full });
    for (request, bytes) in [
        (
            times(Some(1796063820), Some(1796038800)),
            "01 07 01 cc 84 b7 d8 06 01 90 c1 b5 d8 06",
        ),
        (times(None, Some(1796038800)), "01 07 00 01 90 c1 b5 d8 06"),
        (times(None, None), "01 07 00 00"),
    ] {
        assert_eq!(encode_request(&request).unwrap(), hex(bytes));
        assert_eq!(decode_request(&hex(bytes)), Ok(request));
    }
    assert_eq!(decode_request(&hex("01 07 00")), Err(Error::Truncated));
    assert_eq!(decode_request(&hex("01 07 00 00 00")), Err(Error::TrailingBytes));

    let record = hex("09 01 00");
    let response = Response::Settings(&record);
    assert_eq!(encode_response(&response).unwrap(), hex("01 08 03 09 01 00"));
    assert_eq!(decode_response(&hex("01 08 03 09 01 00")), Ok(response));
    assert_eq!(decode_response(&hex("01 08 04 09 01 00")), Err(Error::Truncated));
    // 508 bytes is past the record limit.
    assert_eq!(decode_response(&hex("01 08 fc 03")), Err(Error::TooLarge));
    assert_eq!(encode_response(&Response::Settings(&[0; 508])), Err(Error::TooLarge));
    assert!(encode_response(&Response::Settings(&[0; 507])).is_ok());
}

#[test]
fn managed_settings_vectors() {
    let advertised = Hello {
        features: Features(Features::SETTINGS | Features::MANAGED),
        settings: Some(SettingsState {
            fingerprint: None,
            local: 0,
        }),
        ..minimal()
    };
    // Feature mask 192 is the varint c0 01. Settings present, no record held, no local fields.
    let hello = hex(concat!(
        "01 00 aa bb cc dd ee ff 05 45 31 30 30 32 05 30 2e 31 2e 30 00 a0 06 e0 03 03 ",
        "c0 01 03 00 00 00 00 00 01 00 00"
    ));
    assert_eq!(decode_request(&hello), Ok(Request::Hello(advertised)));
    assert_eq!(encode_request(&Request::Hello(advertised)).unwrap(), hello);

    for (flags, reset_local, maintenance) in [("04", false, false), ("05", true, false), ("07", true, true)] {
        let bytes = hex(&format!(
            "01 00 00 11 22 33 44 55 01 00 00 01 {} {flags}",
            ["33"; 32].join(" ")
        ));
        let welcome = Response::Welcome {
            relay: RELAY,
            status: Status::Known,
            utc_ms: None,
            utc_offset_min: None,
            settings: Some(SettingsOffer {
                fingerprint: [0x33; 32],
                reset_local,
                maintenance,
                managed: true,
            }),
        };
        assert_eq!(decode_response(&bytes), Ok(welcome));
        assert_eq!(encode_response(&welcome).unwrap(), bytes);
    }
}
