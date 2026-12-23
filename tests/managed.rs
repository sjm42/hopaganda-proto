//! Managed-mode contract vectors. Every vector here also appears in docs/device-api.md or docs/mqtt.md, and must
//! decode, validate and re-encode to the same bytes. All IDs, names and secrets are fictional.
#![cfg(feature = "json")]

use hopaganda_proto::{
    Error,
    managed::{
        self, Availability, Command, CommandRefusal, CommandReport, CommandState, ConfigReported, Credentials,
        Decision, DisplayStatus, EnrollmentReply, EnrollmentRequest, ErrorReply, FEATURE_REMOTE_PAIRING, PairingCode,
        PairingMark, PairingReply, PairingRequest, RelayCommand, RelayConfig, RelayDisplays, RelayStatus,
        RemoteEnrollment, RemoteList, RemotePairing, RemoteReply, RemoteState, RevisionCheck, RevisionReply, Validate,
    },
    settings::Profile,
    state::{self, Decision as Stream},
};
use serde::{Serialize, de::DeserializeOwned};

const ENROLLMENT: &str = r#"{"relay":"0a1b2c3d4e5f","model":"Wio-LR2021","firmware":"1.3.0","capabilities":["managed-v1"],"code":"482915","session":"X2ZtdHuCiZCXnqWss7rByM_W3eTr8vkABw4VHCMqMTg","import":{"displays":[{"display":"1a2b3c4d5e6f","name":"lobby","model":"E1002","firmware":"1.2.0"}],"wifi":[{"ssid":"Example-Infra","password":"correct-horse-42"}],"time_zone":"EET-2EEST,M3.5.0/3,M10.5.0/4"}}"#;
const ENROLLMENT_REPLY: &str = r#"{"state":"pending","expires_ms":1797725700000}"#;
const CREDENTIALS: &str = r#"{"relay":"0a1b2c3d4e5f","device_token":"vsXM09rh6O_2_QQLEhkgJy41PENKUVhfZm10e4KJkJc","mqtt":{"uri":"mqtts://mqtt.example.net:8883","client_id":"0a1b2c3d4e5f","username":"0a1b2c3d4e5f","password":"-gEIDxYdJCsyOUBHTlVcY2pxeH-GjZSboqmwt77FzNM","root":"hopaganda/v1","ca":"-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n"}}"#;
const PAIRING: &str = r#"{"display":"1a2b3c4d5e70","model":"E1002","firmware":"1.2.0","name":"cafe"}"#;
const PAIRING_REQUESTED: &str =
    r#"{"display":"1a2b3c4d5e70","model":"E1002","firmware":"1.2.0","name":"cafe","request":17}"#;
const PAIRING_REPLY: &str = r#"{"state":"approved"}"#;
const REVISIONS: &str = r#"{"content":1797724700000,"settings":1797724800000,"displays":null}"#;
const REVISIONS_REPLY: &str = r#"{"state":"current","server_ms":1797724900000}"#;
const REMOTES: &str = r#"{"remotes":[{"relay":"0a1b2c3d4e60","pairing":"5c0f1e2d3b4a6978"}]}"#;
const REMOTES_REPLY: &str = r#"{"remotes":[{"relay":"0a1b2c3d4e60","state":"unknown"}]}"#;
const REMOTE_ENROLLMENT: &str = r#"{"link":{"relay":"0a1b2c3d4e60","pairing":"5c0f1e2d3b4a6978"},"details":{"model":"Wio-LR2021","firmware":"1.9.0","build":"6aaba3ab","import":{"displays":[{"display":"1a2b3c4d5e71","name":"pier","model":"E1002","firmware":"1.5.2"}],"wifi":[],"time_zone":"EET-2EEST,M3.5.0/3,M10.5.0/4","hostname":"relay-pier"}}}"#;
const REMOTE_PAIRING: &str =
    r#"{"relay":"0a1b2c3d4e60","pairing":{"display":"1a2b3c4d5e71","model":"E1002","firmware":"1.5.2","name":"pier"}}"#;
const ERROR: &str = r#"{"error":"enrollment_closed"}"#;

const CONFIG: &str = r#"{"v":1,"relay":"0a1b2c3d4e5f","revision":1797724800000,"issued_ms":1797724800000,"relay_settings":{"time_zone":"EET-2EEST,M3.5.0/3,M10.5.0/4","hostname":"relay-lobby","ntp":"ntp.example.net","oled_timeout_s":120,"heartbeat_s":60,"telemetry_s":300,"wifi":[{"ssid":"Example-Infra","password":"correct-horse-42"},{"ssid":"Example-Corp","password":"enterprise-pass","username":"relay-0a1b","identity":"anonymous","server_domain":"radius.example.net","ca":"-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n"}],"display_firmware":{"sha256":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08","bytes":1835008},"relay_firmware":{"sha256":"60303ae22b998861bce3b28f33eec1be758a213c86c93c076dbe9f558c11c752","bytes":3190880}},"display_defaults":{"power_mode":"auto","checkin_battery_s":3600,"checkin_usb_s":300,"checkin_jitter_s":120}}"#;
const DISPLAYS: &str = r#"{"v":1,"relay":"0a1b2c3d4e5f","revision":1797724860000,"issued_ms":1797724860000,"displays":[{"display":"1a2b3c4d5e6f","name":"lobby"},{"display":"1a2b3c4d5e70","name":""}]}"#;
const REPORTED: &str = r#"{"v":1,"relay":"0a1b2c3d4e5f","observed_ms":1797724805000,"settings":{"revision":1797724800000},"displays":{"revision":null,"refused":{"revision":1797724860000,"reason":"invalid"}},"wifi":"central","ssid":"Example-Infra"}"#;
const STATUS: &str = r#"{"v":1,"relay":"0a1b2c3d4e5f","observed_ms":1797724805000,"mode":"managed","model":"Wio-LR2021","firmware":"1.3.0","uptime_s":86400,"rssi_dbm":-61,"address":"192.0.2.10","content_revision":1797724700000,"displays":2,"display_firmware":{"sha256":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08","state":"ready"},"relay_firmware":{"sha256":"60303ae22b998861bce3b28f33eec1be758a213c86c93c076dbe9f558c11c752","state":"running"},"heap_free":61234,"heap_min":48100,"psram_free":7340032,"features":["remote-pairing"]}"#;
const DISPLAY_STATUS: &str = r#"{"v":1,"relay":"0a1b2c3d4e5f","display":"1a2b3c4d5e6f","observed_ms":1797724810000,"model":"E1002","firmware":"1.2.0","power":"battery","battery_mv":3987,"battery_since_ms":1796063820000,"full_ms":1796038800000,"rssi_dbm":-70,"settings":{"offered":"2c26b46b68ffc68ff99b453c1d30413413422d706483bfa0f98a5e886266e7ae","held":"2c26b46b68ffc68ff99b453c1d30413413422d706483bfa0f98a5e886266e7ae","local":0,"managed":true},"content":{"stored":1797724700000,"applied":1797724700000}}"#;

const COMMAND: &str = r#"{"v":1,"relay":"0a1b2c3d4e5f","request":17,"issued_ms":1797724900000,"expires_ms":1797724960000,"op":{"pair":{"code":"482915"}}}"#;
const CANCEL: &str = r#"{"v":1,"relay":"0a1b2c3d4e5f","request":17,"issued_ms":1797724920000,"expires_ms":1797724980000,"op":"cancel_pair"}"#;
const COMMAND_REPORT: &str = r#"{"v":1,"relay":"0a1b2c3d4e5f","request":17,"observed_ms":1797724930000,"state":"enrolled","failures":1,"display":"1a2b3c4d5e70"}"#;
const COMMAND_REFUSED: &str =
    r#"{"v":1,"relay":"0a1b2c3d4e5f","request":17,"observed_ms":1797724901000,"state":"refused","reason":"busy"}"#;

/// Decode, validate and re-encode to the same bytes.
fn round_trip<T: Serialize + DeserializeOwned + Validate>(vector: &str) -> T {
    let value: T = managed::decode(vector.as_bytes()).unwrap();
    assert_eq!(String::from_utf8(managed::encode(&value).unwrap()).unwrap(), vector);
    value
}

fn refused<T: DeserializeOwned + Validate>(json: &str) -> Error {
    managed::decode::<T>(json.as_bytes()).map(|_| ()).unwrap_err()
}

#[test]
fn device_api_vectors() {
    let request: EnrollmentRequest = round_trip(ENROLLMENT);
    assert_eq!(request.import.displays[0].name, "lobby");
    let reply: EnrollmentReply = round_trip(ENROLLMENT_REPLY);
    assert_eq!(reply.state, Decision::Pending);
    round_trip::<Credentials>(CREDENTIALS);
    round_trip::<PairingRequest>(PAIRING);
    assert_eq!(round_trip::<PairingRequest>(PAIRING_REQUESTED).request, Some(17));
    refused::<PairingRequest>(&PAIRING_REQUESTED.replace("17", "0"));
    assert_eq!(round_trip::<PairingReply>(PAIRING_REPLY).state, Decision::Approved);
    assert_eq!(round_trip::<RevisionCheck>(REVISIONS).displays, None);
    round_trip::<RevisionReply>(REVISIONS_REPLY);
    round_trip::<ErrorReply>(ERROR);
}

#[test]
fn remote_relay_vectors() {
    let list: RemoteList = round_trip(REMOTES);
    assert_eq!(
        list.remotes[0].pairing,
        PairingMark([0x5c, 0x0f, 0x1e, 0x2d, 0x3b, 0x4a, 0x69, 0x78])
    );
    round_trip::<RemoteList>(r#"{"remotes":[]}"#);
    assert_eq!(
        round_trip::<RemoteReply>(REMOTES_REPLY).remotes[0].state,
        RemoteState::Unknown
    );
    round_trip::<RemoteEnrollment>(REMOTE_ENROLLMENT);
    round_trip::<RemotePairing>(REMOTE_PAIRING);
    for bad in [
        "5c0f1e2d3b4a697",
        "5c0f1e2d3b4a69780",
        "5C0F1E2D3B4A6978",
        "+c0f1e2d3b4a6978",
    ] {
        assert_eq!(
            refused::<RemoteList>(&REMOTES.replace("5c0f1e2d3b4a6978", bad)),
            Error::InvalidJson
        );
    }
    let entry = &REMOTES[12..REMOTES.len() - 2];
    assert_eq!(
        refused::<RemoteList>(&format!(r#"{{"remotes":[{entry},{entry}]}}"#)),
        Error::InvalidSetting
    );
    // Wi-Fi profiles do not travel over LoRa.
    let wifi = r#""wifi":[{"ssid":"Example-Infra","password":"correct-horse-42"}]"#;
    assert_eq!(
        refused::<RemoteEnrollment>(&REMOTE_ENROLLMENT.replace(r#""wifi":[]"#, wifi)),
        Error::InvalidSetting
    );
}

#[test]
fn a_remote_relay_keeps_its_own_wifi() {
    let list = CONFIG.find(r#""wifi":["#).unwrap()..CONFIG.find(r#"],"display_firmware""#).unwrap() + 1;
    let own = CONFIG.replace(&CONFIG[list], r#""wifi":[],"wifi_local":true"#);
    assert!(round_trip::<RelayConfig>(&own).relay_settings.wifi_local);
    // Either central profiles or its own, never both.
    let both = CONFIG.replace(r#"],"display_firmware""#, r#"],"wifi_local":true,"display_firmware""#);
    assert_eq!(refused::<RelayConfig>(&both), Error::InvalidSetting);

    // Firmware comes over a network that is there during a visit. Displays learn it, the relay's own come first.
    let downloads = r#""wifi":[],"wifi_local":true,"downloads":{"token":"X2ZtdHuCiZCXnqWss7rByM_W3eTr8vkABw4VHCMqMTg","wifi":{"ssid":"Field phone","password":"correct-horse-42"}}"#;
    let visited = own.replace(r#""wifi":[],"wifi_local":true"#, downloads);
    let config: RelayConfig = round_trip(&visited);
    assert!(!format!("{config:?}").contains("correct-horse-42"));
    let ssids = |config: &RelayConfig| -> Vec<String> {
        let profiles = config.display_record("pier").profiles.unwrap();
        profiles.into_iter().map(|p| p.ssid).collect()
    };
    assert_eq!(ssids(&config), ["Field phone"]);
    let mut config = config;
    let mut wifi = managed::decode::<RelayConfig>(CONFIG.as_bytes())
        .unwrap()
        .relay_settings
        .wifi;
    wifi.retain(|p| p.ssid != "Field phone");
    config.relay_settings.wifi = wifi;
    let all = ssids(&config);
    assert!(all.len() == 1 || all.last().unwrap() == "Field phone");
    refused::<RelayConfig>(&visited.replace("correct-horse-42", "short"));
    // A relay with a broker session fetches with its device token.
    refused::<RelayConfig>(&visited.replace(r#""wifi_local":true,"#, ""));

    let link = r#","link":{"bridge":"0a1b2c3d4e5f","rssi_dbm":-97,"snr_quarters":-10,"interval_s":300}}"#;
    let status = format!("{}{link}", &STATUS[..STATUS.len() - 1]);
    assert_eq!(round_trip::<RelayStatus>(&status).link.map(|l| l.interval_s), Some(300));
    let both = status.replace(
        r#""snr_quarters":-10,"#,
        r#""snr_quarters":-10,"remote_rssi_dbm":-101,"remote_snr_quarters":-14,"#,
    );
    let link = round_trip::<RelayStatus>(&both).link.unwrap();
    assert_eq!(
        (link.remote_rssi_dbm, link.remote_snr_quarters),
        (Some(-101), Some(-14))
    );
}

#[test]
fn mqtt_vectors() {
    round_trip::<RelayConfig>(CONFIG);
    round_trip::<RelayDisplays>(DISPLAYS);
    round_trip::<ConfigReported>(REPORTED);
    let status: RelayStatus = round_trip(STATUS);
    assert_eq!(status.address, Some(core::net::Ipv4Addr::new(192, 0, 2, 10)));
    let older: RelayStatus = managed::decode(STATUS.replace(r#""address":"192.0.2.10","#, "").as_bytes()).unwrap();
    assert_eq!(older.address, None);
    refused::<RelayStatus>(&STATUS.replace("192.0.2.10", "192.0.2.300"));
    assert!(status.supports(FEATURE_REMOTE_PAIRING));
    let older: RelayStatus =
        managed::decode(STATUS.replace(r#","features":["remote-pairing"]"#, "").as_bytes()).unwrap();
    assert!(older.features.is_empty() && !older.supports(FEATURE_REMOTE_PAIRING));
    let status: DisplayStatus = round_trip(DISPLAY_STATUS);
    assert!(status.settings.adopted());
}

#[test]
fn debug_hides_secrets() {
    let request: EnrollmentRequest = managed::decode(ENROLLMENT.as_bytes()).unwrap();
    let text = format!("{request:?}");
    assert!(!text.contains("X2ZtdHu") && !text.contains("correct-horse"), "{text}");
    let credentials: Credentials = managed::decode(CREDENTIALS.as_bytes()).unwrap();
    let text = format!("{credentials:?}");
    assert!(!text.contains("vsXM09") && !text.contains("-gEIDx"), "{text}");
}

#[test]
fn enrollment_limits() {
    let without = ENROLLMENT.replace(r#"["managed-v1"]"#, "[]");
    assert_eq!(refused::<EnrollmentRequest>(&without), Error::InvalidSetting);
    let short_code = ENROLLMENT.replace("482915", "48291");
    assert_eq!(refused::<EnrollmentRequest>(&short_code), Error::InvalidSetting);
    let short_secret = ENROLLMENT.replace("X2ZtdHu", "X2ZtdH");
    assert_eq!(refused::<EnrollmentRequest>(&short_secret), Error::InvalidJson);
    let unknown = ENROLLMENT.replace(r#""code""#, r#""extra":1,"code""#);
    assert_eq!(refused::<EnrollmentRequest>(&unknown), Error::InvalidJson);
    let duplicate = ENROLLMENT.replace(r#""code":"482915""#, r#""code":"482915","code":"482915""#);
    assert_eq!(refused::<EnrollmentRequest>(&duplicate), Error::InvalidJson);
    let bad_id = ENROLLMENT.replace("0a1b2c3d4e5f", "0A1B2C3D4E5F");
    assert_eq!(refused::<EnrollmentRequest>(&bad_id), Error::InvalidJson);
    let big = format!("{}{}", ENROLLMENT, " ".repeat(managed::MAX_ENROLLMENT_BYTES));
    assert_eq!(refused::<EnrollmentRequest>(&big), Error::TooLarge);
}

#[test]
fn a_bridge_enrolls_with_its_remote_relays() {
    // Without any, the request is what an older Politburo knows.
    let alone: EnrollmentRequest = managed::decode(ENROLLMENT.as_bytes()).unwrap();
    assert!(
        !String::from_utf8(managed::encode(&alone).unwrap())
            .unwrap()
            .contains("remotes")
    );

    let with = |remotes: &str| ENROLLMENT.replacen('{', &format!(r#"{{"remotes":[{remotes}],"#), 1);
    let link = |relay: &str| format!(r#""link":{{"relay":"{relay}","pairing":"5c0f1e2d3b4a6978"}}"#);
    let details = |import: &str| format!(r#""details":{{"model":"Wio-LR2021","firmware":"2.0.0","import":{import}}}"#);
    let heard = format!("{{{},{}}}", link("0a1b2c3d4e60"), details(r#"{"hostname":"pier"}"#));
    let silent = format!("{{{}}}", link("0a1b2c3d4e61"));
    let request: EnrollmentRequest = managed::decode(with(&format!("{heard},{silent}")).as_bytes()).unwrap();
    assert_eq!(request.remotes[0].details.as_ref().unwrap().import.hostname, "pier");
    assert!(request.remotes[1].details.is_none());

    let wifi = details(r#"{"wifi":[{"ssid":"Fictional","password":"fictional-password"}]}"#);
    for wrong in [
        format!("{silent},{silent}"),
        format!("{{{}}}", link("0a1b2c3d4e5f")),
        format!("{{{},{wifi}}}", link("0a1b2c3d4e60")),
    ] {
        assert_eq!(
            refused::<EnrollmentRequest>(&with(&wrong)),
            Error::InvalidSetting,
            "{wrong}"
        );
    }
}

#[test]
fn credentials_name_their_relay() {
    let other = CREDENTIALS.replace(r#""client_id":"0a1b2c3d4e5f""#, r#""client_id":"0a1b2c3d4e60""#);
    assert_eq!(refused::<Credentials>(&other), Error::InvalidSetting);
    let plain = CREDENTIALS.replace("mqtts://", "mqtt://");
    assert_eq!(refused::<Credentials>(&plain), Error::InvalidSetting);
}

#[test]
fn display_records_inherit_personal_wifi() {
    let config: RelayConfig = managed::decode(CONFIG.as_bytes()).unwrap();
    let record = config.display_record("lobby");
    assert_eq!(
        record.profiles,
        Some(vec![Profile {
            ssid: "Example-Infra".into(),
            password: "correct-horse-42".into()
        }])
    );
    assert_eq!(record.hostname.as_deref(), Some("lobby"));
    assert_eq!(record.checkin_battery_s, Some(3600));
    assert!(record.encode().is_ok());
    assert_eq!(config.display_record("").hostname, None);
}

#[test]
fn import_and_policy_reject_values_the_relay_cannot_apply() {
    let helsinki = "EET-2EEST,M3.5.0/3,M10.5.0/4";
    for zone in [
        "",
        "UTC0",
        "<+0545>-5:45",
        "EST5EDT,J60/1,300/3",
        "AEST-10AEDT,M10.1.0,M4.1.0/3",
    ] {
        round_trip::<RelayConfig>(&CONFIG.replace(helsinki, zone));
        let enrollment: EnrollmentRequest = managed::decode(ENROLLMENT.replace(helsinki, zone).as_bytes()).unwrap();
        assert_eq!(enrollment.import.time_zone, zone);
    }
    for zone in [
        "Europe/Helsinki",
        "EET",
        "EST5EDT,M3.2.0",
        "EST5EDT,M13.2.0,M11.1.0",
        "UTC2:60",
    ] {
        assert_eq!(
            refused::<RelayConfig>(&CONFIG.replace(helsinki, zone)),
            Error::InvalidSetting
        );
        assert_eq!(
            refused::<EnrollmentRequest>(&ENROLLMENT.replace(helsinki, zone)),
            Error::InvalidSetting
        );
    }

    let ca_with_nul = CONFIG.replace(r"\nMIIB\n", r"\nMIIB\u0000\n");
    assert_eq!(refused::<RelayConfig>(&ca_with_nul), Error::InvalidSetting);
    let mut import = round_trip::<EnrollmentRequest>(ENROLLMENT);
    let config = round_trip::<RelayConfig>(CONFIG);
    let mut profile = config.relay_settings.wifi[1].clone();
    profile.ca.push('\0');
    import.import.wifi.push(profile);
    assert_eq!(managed::encode(&import), Err(Error::InvalidSetting));
}

#[test]
fn config_limits() {
    let with_profiles = CONFIG.replace(r#""display_defaults":{"#, r#""display_defaults":{"profiles":[],"#);
    assert_eq!(refused::<RelayConfig>(&with_profiles), Error::InvalidSetting);
    let with_name = CONFIG.replace(r#""display_defaults":{"#, r#""display_defaults":{"hostname":"x","#);
    assert_eq!(refused::<RelayConfig>(&with_name), Error::InvalidSetting);
    let zero = CONFIG.replace(r#""revision":1797724800000"#, r#""revision":0"#);
    assert_eq!(refused::<RelayConfig>(&zero), Error::ZeroRevision);
    let newer = CONFIG.replace(r#""v":1"#, r#""v":2"#);
    assert_eq!(refused::<RelayConfig>(&newer), Error::UnsupportedVersion);
    let no_wifi = CONFIG.replace(
        &CONFIG[CONFIG.find(r#""wifi":["#).unwrap()..CONFIG.find(r#"],"display_firmware""#).unwrap() + 1],
        r#""wifi":[]"#,
    );
    assert_eq!(refused::<RelayConfig>(&no_wifi), Error::InvalidSetting);
    let short_pass = CONFIG.replace("correct-horse-42", "short");
    assert_eq!(refused::<RelayConfig>(&short_pass), Error::InvalidSetting);
    let interval = CONFIG.replace(r#""heartbeat_s":60"#, r#""heartbeat_s":5"#);
    assert_eq!(refused::<RelayConfig>(&interval), Error::InvalidSetting);
    let expanded = CONFIG.replace("relay-lobby", "relay_1.lobby");
    assert_eq!(
        managed::decode::<RelayConfig>(expanded.as_bytes())
            .unwrap()
            .relay_settings
            .hostname,
        "relay_1.lobby"
    );
    for name in [".relay", "relay.", "relay..lobby", "relay/lobby"] {
        assert_eq!(
            refused::<RelayConfig>(&CONFIG.replace("relay-lobby", name)),
            Error::InvalidSetting
        );
    }
    let oled = CONFIG.replace(r#""oled_timeout_s":120"#, r#""oled_timeout_s":86401"#);
    assert_eq!(refused::<RelayConfig>(&oled), Error::InvalidSetting);
    let huge = CONFIG.replace(r#""bytes":1835008"#, r#""bytes":8388609"#);
    assert_eq!(refused::<RelayConfig>(&huge), Error::InvalidSetting);
    let slot = CONFIG.replace(r#""bytes":3190880"#, r#""bytes":6291457"#);
    assert_eq!(refused::<RelayConfig>(&slot), Error::InvalidSetting);
    let short = CONFIG.replace("b0f00a08", "b0f00a0");
    assert_eq!(refused::<RelayConfig>(&short), Error::InvalidJson);
}

#[test]
fn display_names_follow_the_shared_hostname_rule() {
    let name = "North_2.lobby";
    round_trip::<PairingRequest>(&PAIRING.replace("cafe", name));
    round_trip::<RelayDisplays>(&DISPLAYS.replace("lobby", name));
    let enrollment = round_trip::<EnrollmentRequest>(&ENROLLMENT.replace("lobby", name));
    assert_eq!(enrollment.import.displays[0].name, name);
    for bad in [".lobby", "lobby.", "north..lobby"] {
        assert_eq!(
            refused::<PairingRequest>(&PAIRING.replace("cafe", bad)),
            Error::InvalidSetting
        );
        assert_eq!(
            refused::<RelayDisplays>(&DISPLAYS.replace("lobby", bad)),
            Error::InvalidSetting
        );
        assert_eq!(
            refused::<EnrollmentRequest>(&ENROLLMENT.replace("lobby", bad)),
            Error::InvalidSetting
        );
    }
}

#[test]
fn display_list_limits() {
    let same_id = DISPLAYS.replace("1a2b3c4d5e70", "1a2b3c4d5e6f");
    assert_eq!(refused::<RelayDisplays>(&same_id), Error::InvalidSetting);
    let same_name = DISPLAYS.replace(r#""name":"""#, r#""name":"LOBBY""#);
    assert_eq!(refused::<RelayDisplays>(&same_name), Error::InvalidSetting);
    let bad_name = DISPLAYS.replace(r#""name":"lobby""#, r#""name":"lobby 1""#);
    assert_eq!(refused::<RelayDisplays>(&bad_name), Error::InvalidSetting);
}

#[test]
fn adoption_needs_managed_empty_mask_and_match() {
    let status: DisplayStatus = managed::decode(DISPLAY_STATUS.as_bytes()).unwrap();
    let mut s = status.settings;
    assert!(s.adopted());
    s.local = 1 << 4;
    assert!(!s.adopted());
    s.local = 0;
    s.managed = false;
    assert!(!s.adopted());
    s.managed = true;
    s.held = None;
    assert!(!s.adopted());
    let upper = DISPLAY_STATUS.replace("2c26b46b", "2C26B46B");
    assert_eq!(refused::<DisplayStatus>(&upper), Error::InvalidJson);
}

#[test]
fn availability_is_bare_ascii() {
    for (state, hex) in [
        (Availability::Online, "6f6e6c696e65"),
        (Availability::Offline, "6f66666c696e65"),
    ] {
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        assert_eq!(state.as_bytes(), bytes.as_slice());
        assert_eq!(Availability::decode(&bytes), Ok(state));
    }
    for bad in [
        &b""[..],
        b"Online",
        b"online\n",
        b" offline",
        b"\"online\"",
        b"1",
        b"offline\0",
    ] {
        assert_eq!(Availability::decode(bad), Err(Error::InvalidReport), "{bad:?}");
    }
}

#[test]
fn revisions() {
    assert_eq!(state::next_revision(1_797_724_800_000, 0), 1_797_724_800_000);
    assert_eq!(
        state::next_revision(1_797_724_800_000, 1_797_724_900_000),
        1_797_724_900_001
    );
    assert_eq!(state::next_revision(5, u64::MAX), u64::MAX);
    assert_eq!(state::stream(None, 7, false), Ok(Stream::Replace));
    assert_eq!(state::stream(Some(7), 8, false), Ok(Stream::Replace));
    assert_eq!(state::stream(Some(7), 6, false), Ok(Stream::Ignore));
    assert_eq!(state::stream(Some(7), 7, true), Ok(Stream::Unchanged));
    assert_eq!(state::stream(Some(7), 7, false), Err(Error::RevisionConflict));
    assert_eq!(state::stream(Some(7), 0, true), Err(Error::ZeroRevision));
}

#[test]
fn command_vectors() {
    let command: RelayCommand = round_trip(COMMAND);
    assert_eq!(
        command.op,
        Command::Pair {
            code: PairingCode::new("482915").unwrap()
        }
    );
    assert_eq!(round_trip::<RelayCommand>(CANCEL).op, Command::CancelPair);
    let report: CommandReport = round_trip(COMMAND_REPORT);
    assert_eq!((report.state, report.failures), (CommandState::Enrolled, 1));
    assert_eq!(
        round_trip::<CommandReport>(COMMAND_REFUSED).reason,
        Some(CommandRefusal::Busy)
    );
}

#[test]
fn commands_are_checked() {
    for code in ["48291", "4829150", "48291a", " 482915"] {
        assert_eq!(
            refused::<RelayCommand>(&COMMAND.replace("482915", code)),
            Error::InvalidSetting,
            "{code}"
        );
        assert!(PairingCode::new(code).is_err());
    }
    refused::<RelayCommand>(&COMMAND.replace(r#""request":17"#, r#""request":0"#));
    // Expiry must follow issue, at most five minutes later.
    refused::<RelayCommand>(&COMMAND.replace("1797724960000", "1797724900000"));
    refused::<RelayCommand>(&COMMAND.replace("1797724960000", "1797725200001"));
    managed::decode::<RelayCommand>(COMMAND.replace("1797724960000", "1797725200000").as_bytes()).unwrap();
    refused::<RelayCommand>(&COMMAND.replace(r#"{"code":"482915"}"#, r#"{"code":"482915","x":1}"#));
    refused::<RelayCommand>(&COMMAND.replace(r#"{"pair":{"code":"482915"}}"#, r#""reboot""#));
    // A refusal needs its reason and an enrollment its display, and neither appears otherwise.
    refused::<CommandReport>(&COMMAND_REFUSED.replace(r#","reason":"busy""#, ""));
    refused::<CommandReport>(&COMMAND_REPORT.replace(r#","display":"1a2b3c4d5e70""#, ""));
    refused::<CommandReport>(&COMMAND_REFUSED.replace("refused", "opened"));
    refused::<CommandReport>(&COMMAND_REPORT.replace("enrolled", "opened"));
}

#[test]
fn debug_hides_pairing_codes() {
    let command: RelayCommand = managed::decode(COMMAND.as_bytes()).unwrap();
    let text = format!("{command:?}");
    assert!(!text.contains("482915") && text.contains("PairingCode(..)"), "{text}");
}
