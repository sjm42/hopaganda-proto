// SPDX-License-Identifier: MIT
//! Hand-derived settings vectors from `docs/link.md`. Do not regenerate them with the encoder under test.
#![cfg(feature = "hash")]
use hopaganda_proto::{
    Error,
    settings::{DisplaySettings, Field, MAX_SETTINGS_BYTES, PowerMode, Profile, TokenHash, fingerprint, pbkdf2},
};

fn hex(text: &str) -> Vec<u8> {
    text.split_whitespace()
        .map(|pair| u8::from_str_radix(pair, 16).unwrap())
        .collect()
}

fn token() -> TokenHash {
    TokenHash {
        salt: [0xaa; 16],
        iterations: 10_000,
        hash: [0xbb; 32],
    }
}

#[test]
fn records_round_trip() {
    let cases = [
        ("", DisplaySettings::default()),
        (
            // Hostname (1) "lobby", USB check-in (5) 300 = ac 02, status line (9) off.
            "01 05 6c 6f 62 62 79 05 02 ac 02 09 01 00",
            DisplaySettings {
                hostname: Some("lobby".into()),
                checkin_usb_s: Some(300),
                status_line: Some(false),
                ..Default::default()
            },
        ),
        (
            // Profiles (0): one, "Guest", "password1", 17 bytes in all. Then an empty list's single count byte.
            "00 11 01 05 47 75 65 73 74 09 70 61 73 73 77 6f 72 64 31",
            DisplaySettings {
                profiles: Some(vec![Profile {
                    ssid: "Guest".into(),
                    password: "password1".into(),
                }]),
                ..Default::default()
            },
        ),
        (
            "00 01 00",
            DisplaySettings {
                profiles: Some(vec![]),
                ..Default::default()
            },
        ),
        (
            // Admin token (2): salt, 10000 rounds = 90 4e, hash: 50 bytes.
            &format!("02 32 {} 90 4e {}", ["aa"; 16].join(" "), ["bb"; 32].join(" ")),
            DisplaySettings {
                admin_token: Some(token()),
                ..Default::default()
            },
        ),
        (
            // Power mode (3) battery, hour (8) 4, idle (10) 600 = d8 04, stay awake (11) on, sounds (12) off.
            "03 01 01 08 01 04 0a 02 d8 04 0b 01 01 0c 01 00",
            DisplaySettings {
                power_mode: Some(PowerMode::Battery),
                refresh_hour: Some(4),
                maintenance_idle_s: Some(600),
                stay_awake: Some(true),
                sounds: Some(false),
                ..Default::default()
            },
        ),
    ];
    for (text, settings) in cases {
        let bytes = hex(text);
        assert_eq!(DisplaySettings::decode(&bytes), Ok(settings.clone()), "{text}");
        assert_eq!(settings.encode().unwrap(), bytes, "{text}");
    }
}

#[test]
fn unknown_fields_are_skipped() {
    // Tag 13 and tag 200 are not assigned yet: a newer relay's fields.
    let bytes = hex("09 01 00 0d 02 ff ff c8 01 00");
    let decoded = DisplaySettings::decode(&bytes).unwrap();
    assert_eq!(decoded.status_line, Some(false));
    assert_eq!(decoded.fields(), Field::StatusLine.bit());
}

#[test]
fn malformed_records_are_rejected() {
    let decode = |text: &str| DisplaySettings::decode(&hex(text));
    // Tags ascend, without repeats.
    assert_eq!(decode("09 01 00 05 02 ac 02"), Err(Error::InvalidTag));
    assert_eq!(decode("09 01 00 09 01 01"), Err(Error::InvalidTag));
    // A value must fill its length exactly.
    assert_eq!(decode("09 02 00 00"), Err(Error::TrailingBytes));
    assert_eq!(decode("09 05 00"), Err(Error::Truncated));
    assert_eq!(decode("09 00"), Err(Error::Truncated));
    // Booleans are 0 or 1; power modes 0–2.
    assert_eq!(decode("09 01 02"), Err(Error::InvalidTag));
    assert_eq!(decode("03 01 03"), Err(Error::InvalidTag));
    // Values outside their limits: a 5 s check-in, hour 24, four profiles, 100 rounds.
    assert_eq!(decode("05 01 05"), Err(Error::InvalidSetting));
    assert_eq!(decode("08 01 18"), Err(Error::InvalidSetting));
    assert_eq!(decode("01 03 61 2e 62").unwrap().hostname.as_deref(), Some("a.b"));
    assert_eq!(decode("00 01 04"), Err(Error::InvalidSetting));
    let few_rounds = format!("02 31 {} 64 {}", ["aa"; 16].join(" "), ["bb"; 32].join(" "));
    assert_eq!(decode(&few_rounds), Err(Error::InvalidSetting));
    // A short password and a repeated network.
    assert_eq!(
        decode("00 0b 01 01 41 07 31 32 33 34 35 36 37"),
        Err(Error::InvalidSetting)
    );
    let twice = DisplaySettings {
        profiles: Some(vec![
            Profile {
                ssid: "A".into(),
                password: "password1".into(),
            };
            2
        ]),
        ..Default::default()
    };
    assert_eq!(twice.encode(), Err(Error::InvalidSetting));
    assert_eq!(
        DisplaySettings::decode(&vec![0; MAX_SETTINGS_BYTES + 1]),
        Err(Error::TooLarge)
    );
}

#[test]
fn completed_display_settings_keep_explicit_values_and_enforce_link_limits() {
    let record = DisplaySettings {
        hostname: Some("fixture_sign.example".into()),
        checkin_usb_s: Some(30),
        status_line: Some(false),
        ..Default::default()
    };
    let bytes = record.encode_completed().unwrap();
    assert!(bytes.len() <= MAX_SETTINGS_BYTES);
    let complete = DisplaySettings::decode(&bytes).unwrap();
    assert_eq!(complete, record.completed());
    assert_eq!(complete.hostname.as_deref(), Some("fixture_sign.example"));
    assert_eq!(complete.checkin_usb_s, Some(30));
    assert_eq!(
        complete.checkin_battery_s,
        DisplaySettings::defaults().checkin_battery_s
    );
    assert_eq!(complete.status_line, Some(false));
    assert_eq!(
        DisplaySettings {
            checkin_usb_s: Some(0),
            ..record
        }
        .encode_completed(),
        Err(Error::InvalidSetting)
    );
}

#[test]
fn hostname_labels_round_trip_within_the_byte_limit() {
    use hopaganda_proto::settings::{MAX_HOSTNAME_BYTES, valid_hostname};

    let longest = "x".repeat(MAX_HOSTNAME_BYTES);
    for name in ["", "East_2.sign-4", "A", longest.as_str()] {
        assert!(valid_hostname(name), "{name:?}");
        let settings = DisplaySettings {
            hostname: Some(name.into()),
            ..Default::default()
        };
        assert_eq!(DisplaySettings::decode(&settings.encode().unwrap()).unwrap(), settings);
    }
    let long = "x".repeat(MAX_HOSTNAME_BYTES + 1);
    for name in [
        ".lobby",
        "lobby.",
        "a..b",
        ".",
        "a/b",
        "a:b",
        "a b",
        "a\0b",
        "é",
        long.as_str(),
    ] {
        assert!(!valid_hostname(name), "{name:?}");
        let settings = DisplaySettings {
            hostname: Some(name.into()),
            ..Default::default()
        };
        assert_eq!(settings.encode(), Err(Error::InvalidSetting));
    }
}

#[test]
fn the_largest_record_fits_a_link_message() {
    let profile = |n: u8| Profile {
        ssid: format!("{n}").repeat(32),
        password: "p".repeat(63),
    };
    let largest = DisplaySettings {
        profiles: Some(vec![profile(1), profile(2), profile(3)]),
        hostname: Some("h".repeat(31)),
        admin_token: Some(token()),
        power_mode: Some(PowerMode::Usb),
        checkin_battery_s: Some(86_400),
        checkin_usb_s: Some(86_400),
        checkin_jitter_s: Some(3600),
        min_redraw_s: Some(604_800),
        refresh_hour: Some(23),
        status_line: Some(true),
        maintenance_idle_s: Some(86_400),
        stay_awake: Some(true),
        sounds: Some(true),
    };
    let bytes = largest.encode().unwrap();
    assert!(bytes.len() <= MAX_SETTINGS_BYTES, "{} bytes", bytes.len());
    assert_eq!(DisplaySettings::decode(&bytes), Ok(largest));
}

#[test]
fn layers_combine_field_by_field() {
    let defaults = DisplaySettings::defaults();
    assert_eq!(
        defaults.fields(),
        0x1fff & !(Field::Hostname.bit() | Field::AdminToken.bit())
    );
    let local = DisplaySettings {
        sounds: Some(false),
        ..Default::default()
    };
    let merged = local.or(&defaults);
    assert_eq!(merged.sounds, Some(false));
    assert_eq!(merged.checkin_battery_s, Some(1800));
    assert!(!local.same(&defaults, Field::Sounds));
    assert!(merged.same(&defaults, Field::RefreshHour));
    let mut copy = DisplaySettings::default();
    copy.copy(&merged, Field::Sounds);
    assert_eq!(copy.fields(), Field::Sounds.bit());
    copy.clear(Field::Sounds);
    assert_eq!(copy, DisplaySettings::default());
    for field in Field::ALL {
        assert_eq!(Field::from_name(field.name()), Some(field));
    }
}

#[test]
fn pbkdf2_matches_independent_vectors() {
    // Python's hashlib.pbkdf2_hmac("sha256", ...), 32-byte output.
    let cases: [(&[u8], &[u8], u32, &str); 3] = [
        (
            b"password",
            b"salt",
            1,
            "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b",
        ),
        (
            b"password",
            b"salt",
            4096,
            "c5e478d59288c841aa530db6845c4c8d962893a001ce4e11a4963873aa98134a",
        ),
        // A key longer than the 64-byte block is hashed first.
        (
            &[b'x'; 100],
            b"salt",
            2,
            "d43a18cd77bafc1a4b0c6025dbbf29c7e6d67acce6ad02a736d4a3003b6a3c26",
        ),
    ];
    for (password, salt, iterations, expected) in cases {
        let out: String = pbkdf2(password, salt, iterations)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(out, expected);
    }
}

#[test]
fn token_hashes_verify() {
    let hash = TokenHash::new("correct-horse-battery", [0xaa; 16]);
    assert_eq!(hash.iterations, 10_000);
    let expected =
        hex("30 28 89 b9 e5 96 9b b6 e4 b9 8d 55 58 b6 ac 6b d9 50 52 55 bb 9e a5 08 06 ab f9 a7 45 0e f4 09");
    assert_eq!(hash.hash.as_slice(), expected.as_slice());
    assert!(hash.verify("correct-horse-battery"));
    assert!(!hash.verify("correct-horse-batterz"));
    assert!(!hash.verify(""));
    assert_eq!(fingerprint(b"").len(), 32);
}
