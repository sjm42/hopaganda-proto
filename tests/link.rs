// SPDX-License-Identifier: MIT
//! Hand-derived link vectors from `docs/link.md`. Do not regenerate them with the encoder under test.
use hopaganda_proto::{
    DeviceId, Error,
    link::{
        Features, FirmwareOffer, FrameOffer, FrameState, Hello, LINK_VERSION, MAX_CHUNK_BYTES, Reject, Request,
        Response, Start, Status, advertisement, decode_request, decode_response, encode_request, encode_response,
        parse_advertisement,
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
        width: 800,
        height: 480,
        format: 3,
        features: Features(0x0f),
        stored: None,
        applied: None,
        battery_mv: None,
        start: Start::Timer,
        relay_rssi_dbm: None,
        build: None,
    }
}

const MINIMAL: &str = "01 00 aa bb cc dd ee ff 05 45 31 30 30 32 05 30 2e 31 2e 30 a0 06 e0 03 03 0f 00 00 00 03 00 00";
/// The same greeting from a display before the build field: one byte shorter.
const WITHOUT_BUILD: &str =
    "01 00 aa bb cc dd ee ff 05 45 31 30 30 32 05 30 2e 31 2e 30 a0 06 e0 03 03 0f 00 00 00 03 00";

fn full_bytes() -> Vec<u8> {
    let fingerprint = ["11"; 32].join(" ");
    hex(&format!(
        "01 00 aa bb cc dd ee ff 05 45 31 30 30 32 05 30 2e 31 2e 30 a0 06 e0 03 03 0f \
         01 04 {fingerprint} 01 04 {fingerprint} 01 f4 1c 04 01 c3 01 {}",
        ["5a"; 32].join(" ")
    ))
}

fn full() -> Hello<'static> {
    let state = FrameState {
        revision: 4,
        fingerprint: [0x11; 32],
    };
    Hello {
        stored: Some(state),
        applied: Some(state),
        battery_mv: Some(3700),
        start: Start::Button,
        relay_rssi_dbm: Some(-61),
        build: Some([0x5a; 32]),
        ..minimal()
    }
}

#[test]
fn hello_vectors_round_trip() {
    for (bytes, hello) in [(hex(MINIMAL), minimal()), (full_bytes(), full())] {
        assert_eq!(decode_request(&bytes), Ok(Request::Hello(hello)));
        assert_eq!(encode_request(&Request::Hello(hello)).unwrap(), bytes);
    }
    // Displays before the build field are still understood.
    assert_eq!(decode_request(&hex(WITHOUT_BUILD)), Ok(Request::Hello(minimal())));
    // A present build must be whole.
    let mut cut = full_bytes();
    cut.pop();
    assert_eq!(decode_request(&cut), Err(Error::Truncated));
    let mut odd = hex(MINIMAL);
    *odd.last_mut().unwrap() = 2;
    assert_eq!(decode_request(&odd), Err(Error::InvalidTag));
}

#[test]
fn relay_signal_is_bounded() {
    // 127 is the controller's "unavailable"; +21 dBm is beyond any BLE receiver.
    for byte in ["7f", "15"] {
        let mut bytes = hex(WITHOUT_BUILD);
        bytes.pop();
        bytes.extend(hex(&format!("01 {byte}")));
        assert_eq!(decode_request(&bytes), Err(Error::InvalidTag));
    }
    let mut bytes = hex(WITHOUT_BUILD);
    bytes.pop();
    bytes.extend(hex("01 81"));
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
            },
        ),
        (
            "01 00 00 11 22 33 44 55 01 01 fb e4 ca 91 af 33",
            Response::Welcome {
                relay: RELAY,
                status: Status::Known,
                utc_ms: Some(1_765_000_000_123),
            },
        ),
        (
            "01 00 00 11 22 33 44 55 02 00",
            Response::Welcome {
                relay: RELAY,
                status: Status::Removed,
                utc_ms: None,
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
fn malformed_hellos_are_rejected() {
    let good = hex(MINIMAL);
    // Every prefix shorter than the greeting without a build is truncated.
    for end in 0..good.len() - 1 {
        assert!(decode_request(&good[..end]).is_err(), "prefix {end}");
    }
    let mut trailing = good.clone();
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
    assert_eq!(with(24, 4), Err(Error::InvalidTag));
    // Start reason 6 does not exist; option tag 2 is invalid.
    assert_eq!(with(29, 6), Err(Error::InvalidTag));
    assert_eq!(with(31, 2), Err(Error::InvalidTag));
    assert_eq!(with(26, 2), Err(Error::InvalidTag));

    // A zero frame revision is invalid in both directions.
    let mut zero = full_bytes();
    zero[27] = 0;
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
    assert_eq!(decode_response(&hex("01 08")), Err(Error::InvalidTag));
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
    for bad in [offer("", 1), offer("0.2.1", 0), offer("0.2.1", 8 * 1024 * 1024 + 1)] {
        assert_eq!(encode_response(&Response::Firmware(bad)), Err(Error::InvalidTag));
    }
    assert!(encode_response(&Response::Firmware(offer("0.2.1", 8 * 1024 * 1024))).is_ok());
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
    // The start byte is the third to last; 05 is a maintenance check-in, 06 is unassigned.
    let at = bytes.len() - 3;
    bytes[at] = 5;
    let Ok(Request::Hello(hello)) = decode_request(&bytes) else {
        panic!("maintenance Hello")
    };
    assert_eq!(hello.start, Start::Maintenance);
    assert_eq!(encode_request(&Request::Hello(hello)).unwrap(), bytes);
    bytes[at] = 6;
    assert_eq!(decode_request(&bytes), Err(Error::InvalidTag));
}
