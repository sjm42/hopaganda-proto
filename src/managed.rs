//! Managed-mode contracts between Politburo and its relays, as JSON: device HTTPS bodies
//! ([device API](../docs/device-api.md)) and the managed MQTT payloads ([MQTT](../docs/mqtt.md#managed-pilot)).
//!
//! [`decode`] bounds, parses and validates; [`encode`] validates before serializing. Unknown and duplicate fields
//! are refused. Errors carry no input values, and `Debug` output redacts secrets and Wi-Fi passwords.
use alloc::{string::String, vec::Vec};
use core::{fmt, net::Ipv4Addr, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::DeserializeOwned};

use crate::{
    DeviceId, Error,
    settings::{DisplaySettings, Profile, TokenHash, valid_hostname, valid_time_zone},
};

/// The payload version, `v` in every MQTT payload.
pub const VERSION: u8 = 1;
/// Largest JSON body or payload, matching the broker's retained-payload limit.
pub const MAX_BODY_BYTES: usize = 16 * 1024;
/// Largest [`EnrollmentRequest`]: a bridge names its remote relays with up to [`MAX_DISPLAYS`] displays each.
pub const MAX_ENROLLMENT_BYTES: usize = 128 * 1024;
/// Largest relay backup archive accepted by the upload route.
pub const MAX_ARCHIVE_BYTES: usize = 256 * 1024;
/// Relay Wi-Fi profiles.
pub const MAX_PROFILES: usize = 3;
/// Displays one relay may have, approved or imported.
pub const MAX_DISPLAYS: usize = 64;
/// A secret: 32 random bytes as unpadded base64url.
pub const SECRET_CHARS: usize = 43;
/// The enrollment confirmation code.
pub const CODE_DIGITS: usize = 6;
/// How long the despot's enrollment window accepts new requests.
pub const ENROLLMENT_WINDOW_S: u64 = 15 * 60;
/// How long a pending enrollment, and then uncollected or unconfirmed credentials, stay valid.
pub const PENDING_EXPIRY_S: u64 = 15 * 60;
/// The capability a relay announces when it implements this contract.
pub const CAPABILITY: &str = "managed-v1";
/// The [`RelayStatus::features`] entry of a relay that takes [`Command::Pair`] on `relay/R/command`.
pub const FEATURE_REMOTE_PAIRING: &str = "remote-pairing";
/// Remote relays one bridge may serve over LoRa.
pub const MAX_REMOTES: usize = 8;
/// Longest time between issuing a [`RelayCommand`] and its expiry.
pub const MAX_COMMAND_TTL_MS: u64 = 5 * 60 * 1000;
/// Reporting interval limits for relay status and telemetry.
pub const HEARTBEAT_S: core::ops::RangeInclusive<u32> = 10..=3600;
pub const TELEMETRY_S: core::ops::RangeInclusive<u32> = 60..=86_400;
/// Longest relay OLED timeout, as the relay's local setting allows.
pub const MAX_OLED_TIMEOUT_S: u32 = 86_400;
/// Largest relay application image: one OTA slot of the relay's partition table.
pub const MAX_RELAY_IMAGE_BYTES: u32 = 5 * 1024 * 1024;

const MAX_TEXT: usize = 127;
const MAX_CA_BYTES: usize = 8192;
const MAX_MODEL: usize = 16;
const MAX_FIRMWARE: usize = 32;
const MAX_CAPABILITIES: usize = 8;
const MAX_FEATURES: usize = 8;
const MAX_ERROR_TEXT: usize = 64;

/// A record that checks its own limits.
pub trait Validate {
    /// The largest JSON text of it that is read or written.
    const MAX_BYTES: usize = MAX_BODY_BYTES;

    fn validate(&self) -> Result<(), Error>;
}

/// Parse and validate a body or payload of at most [`Validate::MAX_BYTES`].
pub fn decode<T: DeserializeOwned + Validate>(bytes: &[u8]) -> Result<T, Error> {
    if bytes.len() > T::MAX_BYTES {
        return Err(Error::TooLarge);
    }
    let value: T = serde_json::from_slice(bytes).map_err(|_| Error::InvalidJson)?;
    value.validate()?;
    Ok(value)
}

/// Validate and serialize, refusing results over [`Validate::MAX_BYTES`].
pub fn encode<T: Serialize + Validate>(value: &T) -> Result<Vec<u8>, Error> {
    value.validate()?;
    let bytes = serde_json::to_vec(value).map_err(|_| Error::InvalidJson)?;
    if bytes.len() > T::MAX_BYTES {
        return Err(Error::TooLarge);
    }
    Ok(bytes)
}

fn check(ok: bool) -> Result<(), Error> {
    if ok { Ok(()) } else { Err(Error::InvalidSetting) }
}

fn bounded(s: &str, max: usize) -> bool {
    s.len() <= max && !s.chars().any(char::is_control)
}

fn label(s: &str, max: usize) -> bool {
    !s.is_empty() && bounded(s, max)
}

fn version(v: u8) -> Result<(), Error> {
    if v == VERSION {
        Ok(())
    } else {
        Err(Error::UnsupportedVersion)
    }
}

fn revision(r: u64) -> Result<(), Error> {
    if r == 0 { Err(Error::ZeroRevision) } else { Ok(()) }
}

fn unique<T, K: PartialEq>(items: &[T], key: impl Fn(&T) -> K) -> bool {
    items
        .iter()
        .enumerate()
        .all(|(i, a)| items[..i].iter().all(|b| key(a) != key(b)))
}

impl Serialize for DeviceId {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for DeviceId {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        DeviceId::from_str(&text).map_err(|_| serde::de::Error::custom("device ID"))
    }
}

/// A SHA-256 value as 64 lowercase hex digits.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Fingerprint(pub [u8; 32]);

impl Serialize for Fingerprint {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        struct Hex<'a>(&'a [u8; 32]);
        impl fmt::Display for Hex<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
            }
        }
        s.collect_str(&Hex(&self.0))
    }
}

impl<'de> Deserialize<'de> for Fingerprint {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        let bad = || serde::de::Error::custom("fingerprint");
        if text.len() != 64 {
            return Err(bad());
        }
        let mut out = [0; 32];
        for (byte, pair) in out.iter_mut().zip(text.as_bytes().chunks(2)) {
            let digits = core::str::from_utf8(pair).map_err(|_| bad())?;
            if !digits.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
                return Err(bad());
            }
            *byte = u8::from_str_radix(digits, 16).map_err(|_| bad())?;
        }
        Ok(Fingerprint(out))
    }
}

/// A bearer secret: 32 random bytes as 43 unpadded base64url characters. `Debug` never shows it.
#[derive(Clone, Eq, PartialEq)]
pub struct Secret(String);

impl Secret {
    pub fn new(text: String) -> Result<Self, Error> {
        if valid_secret(&text) {
            Ok(Secret(text))
        } else {
            Err(Error::InvalidSetting)
        }
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether text has the form of a [`Secret`].
pub fn valid_secret(text: &str) -> bool {
    text.len() == SECRET_CHARS
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(..)")
    }
}

impl Serialize for Secret {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Secret::new(String::deserialize(d)?).map_err(|_| serde::de::Error::custom("secret"))
    }
}

/// One of the relay's infrastructure Wi-Fi networks. WPA-Personal when `username` is empty, else WPA-Enterprise
/// with `identity`, `server_domain` and a PEM `ca`. Fixed IPv4 when all four address fields are set, else DHCP.
/// Field names match the relay's stored profile. `Debug` redacts the password.
#[derive(Clone, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WifiProfile {
    pub ssid: String,
    pub password: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub username: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub identity: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub server_domain: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ca: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub address: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mask: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub gateway: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dns: String,
}

impl fmt::Debug for WifiProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WifiProfile")
            .field("ssid", &self.ssid)
            .field("enterprise", &self.enterprise())
            .field("fixed_ipv4", &!self.address.is_empty())
            .finish_non_exhaustive()
    }
}

impl WifiProfile {
    pub fn enterprise(&self) -> bool {
        !self.username.is_empty()
    }

    /// The display's form of this network: WPA-Personal profiles only. Displays support neither Enterprise nor
    /// fixed addresses, and use DHCP on the same network.
    pub fn display_profile(&self) -> Option<Profile> {
        let profile = Profile {
            ssid: self.ssid.clone(),
            password: self.password.clone(),
        };
        (!self.enterprise() && profile.valid()).then_some(profile)
    }
}

impl Validate for WifiProfile {
    fn validate(&self) -> Result<(), Error> {
        let auth = if self.enterprise() {
            label(&self.username, MAX_TEXT)
                && bounded(&self.identity, MAX_TEXT)
                && host(&self.server_domain)
                && self.ca.contains("-----BEGIN CERTIFICATE-----")
        } else {
            (8..=63).contains(&self.password.len()) && self.identity.is_empty() && self.server_domain.is_empty()
        };
        let fields = [&self.address, &self.mask, &self.gateway, &self.dns];
        let addressed = |s: &String| {
            s.parse::<Ipv4Addr>()
                .is_ok_and(|a| !a.is_unspecified() && !a.is_multicast())
        };
        let network = fields.iter().all(|v| v.is_empty())
            || (fields.iter().all(|v| addressed(v))
                && self.mask.parse::<Ipv4Addr>().is_ok_and(|m| {
                    let bits = u32::from(m);
                    bits.leading_ones() + bits.trailing_zeros() == 32
                }));
        check(
            label(&self.ssid, 32)
                && !self.password.is_empty()
                && self.password.len() <= MAX_TEXT
                && !self.password.contains('\0')
                && self.ca.len() <= MAX_CA_BYTES
                && !self.ca.contains('\0')
                && auth
                && network,
        )
    }
}

/// The Wi-Fi list a managed relay gives its displays: its WPA-Personal profiles, in order, then its Service Wi-Fi if
/// there is room.
pub fn display_profiles(profiles: &[WifiProfile], downloads: Option<&Downloads>) -> Vec<Profile> {
    let mut list: Vec<_> = profiles.iter().filter_map(WifiProfile::display_profile).collect();
    if let Some(service) = downloads.and_then(|d| d.wifi.as_ref())
        && list.len() < MAX_PROFILES
        && list.iter().all(|p| p.ssid != service.ssid)
    {
        list.push(service.profile());
    }
    list
}

/// What a remote relay needs to fetch firmware over Wi-Fi. LoRa is too slow for that.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Downloads {
    /// Good for the firmware files its config names, and nothing else.
    pub token: Secret,
    /// The Service Wi-Fi: a network that is there only during a visit, such as a phone's hotspot. The relay looks for
    /// it while it has firmware to fetch. Displays learn it too, for their own maintenance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wifi: Option<ServiceWifi>,
}

/// A WPA-Personal network. `Debug` redacts the password.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceWifi {
    pub ssid: String,
    pub password: String,
}

impl fmt::Debug for ServiceWifi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ServiceWifi({:?})", self.ssid)
    }
}

impl ServiceWifi {
    /// The display's form of this network.
    pub fn profile(&self) -> Profile {
        Profile {
            ssid: self.ssid.clone(),
            password: self.password.clone(),
        }
    }
}

impl Validate for ServiceWifi {
    fn validate(&self) -> Result<(), Error> {
        check(self.profile().valid() && label(&self.ssid, 32))
    }
}

fn profiles_valid(profiles: &[WifiProfile]) -> Result<(), Error> {
    check(profiles.len() <= MAX_PROFILES && unique(profiles, |p| p.ssid.clone()))?;
    profiles.iter().try_for_each(Validate::validate)
}

/// A DNS name or address, as the relay accepts for its NTP server.
fn host(s: &str) -> bool {
    !s.is_empty() && s.len() <= MAX_TEXT && s.bytes().all(|c| c.is_ascii_alphanumeric() || b".-:".contains(&c))
}

// ---------------------------------------------------------------------------------------------------------------
// Device HTTPS
// ---------------------------------------------------------------------------------------------------------------

/// A display the relay already has, offered for import at enrollment.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayImport {
    pub display: DeviceId,
    /// The relay's mark for the current BLE bond. Absent for legacy associations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bond: Option<PairingMark>,
    /// The display's name on the relay; empty for its default name.
    #[serde(default)]
    pub name: String,
    pub model: String,
    pub firmware: String,
}

/// The relay's current local values, offered so the despot can adopt them as the initial central values.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Import {
    pub displays: Vec<DisplayImport>,
    pub wifi: Vec<WifiProfile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub admin_token: Option<TokenHash>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_admin_token: Option<TokenHash>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub time_zone: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub hostname: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ntp: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oled_timeout_s: Option<u32>,
}

impl Validate for Import {
    fn validate(&self) -> Result<(), Error> {
        check(
            self.displays.len() <= MAX_DISPLAYS
                && unique(&self.displays, |d| d.display)
                && self
                    .displays
                    .iter()
                    .all(|d| valid_hostname(&d.name) && label(&d.model, MAX_MODEL) && label(&d.firmware, MAX_FIRMWARE))
                && self.admin_token.as_ref().is_none_or(TokenHash::valid)
                && self.display_admin_token.as_ref().is_none_or(TokenHash::valid)
                && valid_time_zone(&self.time_zone)
                && valid_hostname(&self.hostname)
                && (self.ntp.is_empty() || host(&self.ntp))
                && self.oled_timeout_s.is_none_or(|t| t <= MAX_OLED_TIMEOUT_S),
        )?;
        profiles_valid(&self.wifi)
    }
}

/// `POST /device/v1/enrollments`: a relay asks to be enrolled. Unauthenticated, gated by the enrollment window.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnrollmentRequest {
    pub relay: DeviceId,
    pub model: String,
    pub firmware: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
    pub capabilities: Vec<String>,
    /// The six-digit code shown on the relay's page, compared by the despot.
    pub code: String,
    /// The pending session's secret, generated by the relay. It authenticates the poll, collect and nothing else.
    pub session: Secret,
    #[serde(default)]
    pub import: Import,
    /// The relays it serves over LoRa, so the despot approves the whole chain at once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remotes: Vec<RemoteOffer>,
}

impl Validate for EnrollmentRequest {
    const MAX_BYTES: usize = MAX_ENROLLMENT_BYTES;

    fn validate(&self) -> Result<(), Error> {
        check(
            label(&self.model, MAX_MODEL)
                && label(&self.firmware, MAX_FIRMWARE)
                && self.build.as_deref().is_none_or(|b| label(b, MAX_FIRMWARE))
                && self.capabilities.len() <= MAX_CAPABILITIES
                && self.capabilities.iter().all(|c| label(c, 32))
                && self.capabilities.iter().any(|c| c == CAPABILITY)
                && self.code.len() == CODE_DIGITS
                && self.code.bytes().all(|b| b.is_ascii_digit())
                && self.remotes.len() <= MAX_REMOTES
                && unique(&self.remotes, |r| r.link.relay)
                && self.remotes.iter().all(|r| r.link.relay != self.relay),
        )?;
        self.remotes
            .iter()
            .filter_map(|r| r.details.as_ref())
            .try_for_each(Validate::validate)?;
        self.import.validate()
    }
}

/// Where a pending enrollment or display pairing stands.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Pending,
    Approved,
    Rejected,
}

/// The reply to an enrollment request and to `GET /device/v1/enrollments/current`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnrollmentReply {
    pub state: Decision,
    /// When a pending request, or approved credentials not yet confirmed, expire: Unix milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_ms: Option<u64>,
}

impl Validate for EnrollmentReply {
    fn validate(&self) -> Result<(), Error> {
        Ok(())
    }
}

/// The relay's broker access, delivered once with its credentials.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MqttAccess {
    /// `mqtts://host:port`.
    pub uri: String,
    /// The relay's ID in 12 lowercase hex digits.
    pub client_id: String,
    pub username: String,
    pub password: Secret,
    /// Topic root, normally `hopaganda/v1`.
    pub root: String,
    /// PEM trust for the broker's certificate chain.
    pub ca: String,
}

/// `POST /device/v1/enrollments/current/collect`: what an approved pending session receives.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credentials {
    pub relay: DeviceId,
    /// The device HTTPS bearer token for every later request.
    pub device_token: Secret,
    pub mqtt: MqttAccess,
}

impl Validate for Credentials {
    fn validate(&self) -> Result<(), Error> {
        let m = &self.mqtt;
        let endpoint = m.uri.strip_prefix("mqtts://").unwrap_or_default();
        check(
            !endpoint.is_empty()
                && endpoint.len() <= MAX_TEXT
                && endpoint
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b".-:[]".contains(&c))
                && m.client_id == alloc::format!("{}", self.relay)
                && label(&m.username, MAX_TEXT)
                && label(&m.root, MAX_TEXT)
                && !m.root.contains(['+', '#'])
                && m.ca.contains("-----BEGIN CERTIFICATE-----")
                && m.ca.len() <= MAX_CA_BYTES,
        )
    }
}

/// `POST /device/v1/displays/pending`: a relay submits a newly paired display for approval.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PairingRequest {
    pub display: DeviceId,
    /// The relay's mark for the current BLE bond. Absent for legacy associations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bond: Option<PairingMark>,
    pub model: String,
    pub firmware: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
    /// The name set on the relay, if any.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The [`RelayCommand`] whose pairing window this display enrolled in, absent for a window opened on the relay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<u64>,
}

impl Validate for PairingRequest {
    fn validate(&self) -> Result<(), Error> {
        check(
            label(&self.model, MAX_MODEL)
                && label(&self.firmware, MAX_FIRMWARE)
                && self.build.as_deref().is_none_or(|b| label(b, MAX_FIRMWARE))
                && valid_hostname(&self.name)
                && self.request != Some(0),
        )
    }
}

/// The reply to a pairing submission. Advisory: `relay/R/displays` is what the relay acts on.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PairingReply {
    pub state: Decision,
}

impl Validate for PairingReply {
    fn validate(&self) -> Result<(), Error> {
        Ok(())
    }
}

/// One relay a bridge serves over LoRa.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemoteLink {
    pub relay: DeviceId,
    /// Tells one pairing of the two relays from the next: 16 hex digits derived from their shared key.
    pub pairing: PairingMark,
}

/// An opaque 8-byte pairing identifier, encoded as lowercase hexadecimal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PairingMark(pub [u8; 8]);

impl fmt::Display for PairingMark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

impl core::str::FromStr for PairingMark {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self, Error> {
        check(text.len() == 16 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))?;
        u64::from_str_radix(text, 16)
            .map(|value| Self(value.to_be_bytes()))
            .map_err(|_| Error::InvalidSetting)
    }
}

impl Serialize for PairingMark {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for PairingMark {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        text.parse().map_err(|_| serde::de::Error::custom("pairing mark"))
    }
}

/// `POST /device/v1/remotes`: every relay the enrolled bridge is paired with, also none.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemoteList {
    pub remotes: Vec<RemoteLink>,
}

impl Validate for RemoteList {
    fn validate(&self) -> Result<(), Error> {
        check(self.remotes.len() <= MAX_REMOTES && unique(&self.remotes, |r| r.relay))
    }
}

/// What Politburo makes of a bridge's remote relay.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemoteState {
    /// Not enrolled: the bridge sends a [`RemoteEnrollment`] once it knows the relay's details.
    Unknown,
    /// Enrolled through this bridge, which carries its topics.
    Enrolled,
    /// Revoked by the despot. Restoring this identity requires a direct, approved enrollment.
    Removed,
    /// Enrolled on its own or through another bridge. The despot removes that enrollment first.
    Elsewhere,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemoteStanding {
    pub relay: DeviceId,
    pub state: RemoteState,
}

/// The reply to a [`RemoteList`], in its order, and to a [`RemoteEnrollment`], for that relay alone.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemoteReply {
    pub remotes: Vec<RemoteStanding>,
}

impl Validate for RemoteReply {
    fn validate(&self) -> Result<(), Error> {
        check(self.remotes.len() <= MAX_REMOTES)
    }
}

/// What a remote relay tells its bridge about itself, for its enrollment and status.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemoteDetails {
    pub model: String,
    pub firmware: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
    /// Its local values, without Wi-Fi profiles: those stay its own.
    #[serde(default)]
    pub import: Import,
}

impl Validate for RemoteDetails {
    fn validate(&self) -> Result<(), Error> {
        check(
            label(&self.model, MAX_MODEL)
                && label(&self.firmware, MAX_FIRMWARE)
                && self.build.as_deref().is_none_or(|b| label(b, MAX_FIRMWARE))
                && self.import.wifi.is_empty(),
        )?;
        self.import.validate()
    }
}

/// A remote relay in its bridge's [`EnrollmentRequest`].
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemoteOffer {
    pub link: RemoteLink,
    /// Absent while the bridge has not heard from it since its start. It is then enrolled later, as after a new pairing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<RemoteDetails>,
}

/// `POST /device/v1/remotes/enroll`: enroll a relay through its bridge, approved by the bridge's own enrollment.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemoteEnrollment {
    pub link: RemoteLink,
    pub details: RemoteDetails,
}

impl Validate for RemoteEnrollment {
    fn validate(&self) -> Result<(), Error> {
        self.details.validate()
    }
}

/// `POST /device/v1/remotes/displays/pending`: a display newly paired with a remote relay, submitted by its bridge.
/// Answered with a [`PairingReply`].
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemotePairing {
    pub relay: DeviceId,
    pub pairing: PairingRequest,
}

impl Validate for RemotePairing {
    fn validate(&self) -> Result<(), Error> {
        self.pairing.validate()
    }
}

/// `POST /device/v1/revisions`: the central revisions the relay has accepted, `None` for none yet.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RevisionCheck {
    pub content: Option<u64>,
    pub settings: Option<u64>,
    pub displays: Option<u64>,
}

impl Validate for RevisionCheck {
    fn validate(&self) -> Result<(), Error> {
        [self.content, self.settings, self.displays]
            .into_iter()
            .flatten()
            .try_for_each(revision)
    }
}

/// Whether the relay may keep converging over MQTT.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    /// Politburo's revisions are at or above the relay's: carry on.
    Current,
    /// The relay accepted a revision above what Politburo has issued. Publishing to it is held until the despot
    /// resolves it; the relay keeps serving its cached state.
    Fenced,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevisionReply {
    pub state: Standing,
    /// Politburo's clock, Unix milliseconds.
    pub server_ms: u64,
}

impl Validate for RevisionReply {
    fn validate(&self) -> Result<(), Error> {
        Ok(())
    }
}

/// Machine-readable error codes in a device HTTPS error body.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    Invalid,
    Unauthorized,
    EnrollmentClosed,
    AlreadyActive,
    NotFound,
    Expired,
    Rejected,
    TooLarge,
    DigestMismatch,
    IdentityMismatch,
    RateLimited,
    Unavailable,
}

/// The body of every device HTTPS error response.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ErrorReply {
    pub error: ErrorCode,
}

impl Validate for ErrorReply {
    fn validate(&self) -> Result<(), Error> {
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------------------------
// MQTT
// ---------------------------------------------------------------------------------------------------------------

/// The relay's own centrally managed settings. Everything else in its record stays local.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelaySettings {
    /// POSIX TZ string such as `EET-2EEST,M3.5.0/3,M10.5.0/4`; empty for UTC.
    #[serde(default)]
    pub time_zone: String,
    /// The relay's network hostname; empty for its default name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hostname: String,
    /// NTP server name or address; empty for the relay's default.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ntp: String,
    pub oled_timeout_s: u32,
    pub heartbeat_s: u32,
    pub telemetry_s: u32,
    /// Empty with `wifi_local`, else at least one.
    pub wifi: Vec<WifiProfile>,
    /// The relay keeps its own Wi-Fi profiles: a remote relay, reached over LoRa.
    #[serde(default, skip_serializing_if = "is_false")]
    pub wifi_local: bool,
    /// Only with `wifi_local`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downloads: Option<Downloads>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admin_token: Option<TokenHash>,
    /// The display firmware package the relay offers to its displays; none offered when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_firmware: Option<FirmwarePackage>,
    /// The relay application image the relay should run; the relay keeps its current firmware when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay_firmware: Option<FirmwarePackage>,
}

impl Validate for RelaySettings {
    fn validate(&self) -> Result<(), Error> {
        check(
            valid_time_zone(&self.time_zone)
                && valid_hostname(&self.hostname)
                && (self.ntp.is_empty() || host(&self.ntp))
                && self.oled_timeout_s <= MAX_OLED_TIMEOUT_S
                && HEARTBEAT_S.contains(&self.heartbeat_s)
                && TELEMETRY_S.contains(&self.telemetry_s)
                && self.wifi.is_empty() == self.wifi_local
                && (self.wifi_local || self.downloads.is_none())
                && self.admin_token.as_ref().is_none_or(TokenHash::valid)
                && self
                    .display_firmware
                    .is_none_or(|f| f.bytes > 0 && f.bytes <= crate::firmware::MAX_PACKAGE_BYTES)
                && self
                    .relay_firmware
                    .is_none_or(|f| f.bytes > 0 && f.bytes <= MAX_RELAY_IMAGE_BYTES),
        )?;
        if let Some(wifi) = self.downloads.as_ref().and_then(|d| d.wifi.as_ref()) {
            wifi.validate()?;
        }
        profiles_valid(&self.wifi)
    }
}

/// A firmware file Politburo serves at `GET /device/v1/firmware/{sha256}`, named by the SHA-256 of its bytes: a
/// display package (`HGFW`) or a relay application image. The relay checks size and digest before using it.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FirmwarePackage {
    pub sha256: Fingerprint,
    pub bytes: u32,
}

/// `relay/R/config`, retained, from Politburo.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelayConfig {
    pub v: u8,
    pub relay: DeviceId,
    pub revision: u64,
    pub issued_ms: u64,
    pub relay_settings: RelaySettings,
    /// What every display inherits. `profiles` and `hostname` are absent: displays get the relay's WPA-Personal
    /// profiles and their own name. See [`RelayConfig::display_record`].
    pub display_defaults: DisplaySettings,
}

impl Validate for RelayConfig {
    fn validate(&self) -> Result<(), Error> {
        version(self.v)?;
        revision(self.revision)?;
        self.relay_settings.validate()?;
        check(self.display_defaults.profiles.is_none() && self.display_defaults.hostname.is_none())?;
        self.display_defaults.validate()?;
        // Every display's record must fit the BLE link, whatever its name.
        self.display_record("x".repeat(crate::settings::MAX_HOSTNAME_BYTES).as_str())
            .encode_completed()
            .map(|_| ())
    }
}

impl RelayConfig {
    /// The settings record a display named `name` should hold: the defaults, the relay's WPA-Personal profiles, then
    /// the Service Wi-Fi if there is room, and the name as hostname (absent when empty, for the display's default name).
    pub fn display_record(&self, name: &str) -> DisplaySettings {
        let mut record = self.display_defaults.clone();
        let relay = &self.relay_settings;
        record.profiles = Some(display_profiles(&relay.wifi, relay.downloads.as_ref()));
        record.hostname = (!name.is_empty()).then(|| name.into());
        record
    }
}

/// One approved display and its name.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApprovedDisplay {
    pub display: DeviceId,
    /// The BLE bond Politburo approved. Absent for legacy associations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bond: Option<PairingMark>,
    /// Hostname-style name; empty for the display's default name.
    #[serde(default)]
    pub name: String,
}

/// `relay/R/displays`, retained, from Politburo: the complete approved list.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelayDisplays {
    pub v: u8,
    pub relay: DeviceId,
    pub revision: u64,
    pub issued_ms: u64,
    pub displays: Vec<ApprovedDisplay>,
}

impl Validate for RelayDisplays {
    fn validate(&self) -> Result<(), Error> {
        version(self.v)?;
        revision(self.revision)?;
        check(
            self.displays.len() <= MAX_DISPLAYS
                && unique(&self.displays, |d| d.display)
                && self.displays.iter().all(|d| valid_hostname(&d.name))
                && unique(
                    &self.displays.iter().filter(|d| !d.name.is_empty()).collect::<Vec<_>>(),
                    |d| d.name.to_ascii_lowercase(),
                ),
        )
    }
}

/// Why a relay refused a settings or displays record.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// It failed validation.
    Invalid,
    /// Another record had already been accepted at the same revision.
    RevisionConflict,
    /// It names another relay or an unsupported version.
    WrongTarget,
    /// It could not be stored.
    Storage,
}

/// A refused revision and why.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Refused {
    pub revision: u64,
    pub reason: Refusal,
}

/// The relay's acceptance of one revision stream.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Accepted {
    /// The last revision durably accepted.
    pub revision: Option<u64>,
    /// The latest refused revision, until a later revision is accepted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<Refused>,
}

/// Which Wi-Fi profiles the relay runs on.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WifiSource {
    /// The profiles from the accepted settings revision.
    #[default]
    Central,
    /// A newer central set could not reach the broker, so the relay went back to its last working set.
    Reverted,
    /// A local override by the relay's administrator, awaiting the despot.
    Override,
}

/// `relay/R/config/reported`, retained, from the relay.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigReported {
    pub v: u8,
    pub relay: DeviceId,
    /// When the relay last changed this report, Unix milliseconds; absent while its clock is unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_ms: Option<u64>,
    pub settings: Accepted,
    pub displays: Accepted,
    pub wifi: WifiSource,
    /// The SSID the relay is joined to, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ssid: Option<String>,
}

impl Validate for ConfigReported {
    fn validate(&self) -> Result<(), Error> {
        version(self.v)?;
        check(self.ssid.as_deref().is_none_or(|s| label(s, 32)))?;
        [self.settings, self.displays]
            .iter()
            .flat_map(|a| a.revision.into_iter().chain(a.refused.map(|r| r.revision)))
            .try_for_each(revision)
    }
}

/// `relay/R/availability`, retained, from the relay and its Last Will: the bare ASCII bytes `online` or `offline`,
/// not JSON. Advisory: a retained copy says which transition the broker saw last, not when.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Availability {
    Online,
    Offline,
}

impl Availability {
    /// The exact payload bytes.
    pub const fn as_bytes(self) -> &'static [u8] {
        match self {
            Availability::Online => b"online",
            Availability::Offline => b"offline",
        }
    }

    /// Accept exactly `online` or `offline`: no whitespace, other case, quotes or trailing bytes.
    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        match bytes {
            b"online" => Ok(Availability::Online),
            b"offline" => Ok(Availability::Offline),
            _ => Err(Error::InvalidReport),
        }
    }
}

/// A relay's operating mode, as its status reports it.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Standalone,
    Pending,
    Managed,
    ManagedOffline,
    Revoked,
    Decommissioned,
}

/// `relay/R/status`, retained, from the relay. Republished on every connect.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelayStatus {
    pub v: u8,
    pub relay: DeviceId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_ms: Option<u64>,
    pub mode: Mode,
    pub model: String,
    pub firmware: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
    pub uptime_s: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rssi_dbm: Option<i8>,
    /// The relay's IPv4 address on its Wi-Fi network, for reaching its local web interface. Politburo may see another
    /// source address through NAT.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<Ipv4Addr>,
    /// The central content revision the relay serves, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_revision: Option<u64>,
    pub displays: u32,
    /// The display firmware package from the accepted config, while one is named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_firmware: Option<PackageStatus>,
    /// The relay image from the accepted config, while one is named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay_firmware: Option<PackageStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heap_free: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heap_min: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub psram_free: Option<u32>,
    /// Optional managed features the relay implements, such as [`FEATURE_REMOTE_PAIRING`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<String>,
    /// The LoRa link of a remote relay, from its bridge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<LinkStatus>,
}

/// How a remote relay is heard over LoRa, and how it hears its bridge.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkStatus {
    pub bridge: DeviceId,
    pub rssi_dbm: i16,
    /// In quarters of a decibel.
    pub snr_quarters: i8,
    /// The other direction, as the remote relay reported it: how it received the bridge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_rssi_dbm: Option<i16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_snr_quarters: Option<i8>,
    /// How often the bridge asks, in seconds. Reports are as old as this at times.
    pub interval_s: u32,
}

impl RelayStatus {
    pub fn supports(&self, feature: &str) -> bool {
        self.features.iter().any(|f| f == feature)
    }
}

impl Validate for RelayStatus {
    fn validate(&self) -> Result<(), Error> {
        version(self.v)?;
        check(
            label(&self.model, MAX_MODEL)
                && label(&self.firmware, MAX_FIRMWARE)
                && self.build.as_deref().is_none_or(|b| label(b, MAX_FIRMWARE))
                && self.displays as usize <= MAX_DISPLAYS
                && self.features.len() <= MAX_FEATURES
                && self.features.iter().all(|f| label(f, 32)),
        )?;
        self.content_revision.into_iter().try_for_each(revision)
    }
}

/// Where the relay stands with a firmware package.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageState {
    /// Downloading, or waiting to retry.
    Fetching,
    /// Remote relay: it has no Wi-Fi at the moment to fetch it over, and looks for the Service Wi-Fi.
    Waiting,
    /// Display package: held, verified and offered to eligible displays.
    Ready,
    /// Relay image: verified and written; the relay restarts into it at a quiet moment.
    Pending,
    /// Relay image: running and marked valid.
    Running,
    /// Size or digest did not match, or the package or image header was refused. Not fetched again until the config
    /// names another file.
    Invalid,
    /// Relay image: it did not confirm itself after restarting and the bootloader returned to the previous image.
    /// Not installed again until the config names another file.
    RolledBack,
    /// Display package: the relay's flash has no partition for one. It needs flashing over USB once.
    NoRoom,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageStatus {
    pub sha256: Fingerprint,
    pub state: PackageState,
}

/// A display's power source, as its charger reports it.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerSource {
    Battery,
    Charging,
    Charged,
    External,
}

impl From<crate::link::Power> for PowerSource {
    fn from(p: crate::link::Power) -> Self {
        match p {
            crate::link::Power::Battery => PowerSource::Battery,
            crate::link::Power::Charging => PowerSource::Charging,
            crate::link::Power::Charged => PowerSource::Charged,
            crate::link::Power::External => PowerSource::External,
        }
    }
}

/// A display's settings, as the relay last saw them.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DisplaySettingsState {
    /// Fingerprint of the record the relay offers this display.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offered: Option<Fingerprint>,
    /// Fingerprint of the record the display reported holding.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held: Option<Fingerprint>,
    /// The display's local-field mask; 0 on a display that adopted managed policy.
    pub local: u32,
    /// The display announced support for the managed flag.
    pub managed: bool,
}

impl DisplaySettingsState {
    /// The display holds exactly the offered record and keeps no local values: adoption is confirmed.
    pub fn adopted(&self) -> bool {
        self.managed && self.local == 0 && self.offered.is_some() && self.offered == self.held
    }
}

/// A display's content, in central revisions. A frame of non-central origin counts as none.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DisplayContent {
    /// The central revision of the frame the display reported storing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stored: Option<u64>,
    /// The central revision of the frame the display reported applying to its panel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub applied: Option<u64>,
    /// The latest render, transfer or refresh error, short and without content.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// `relay/R/display/D/status`, retained, from the relay. Changes at each check-in; republished on every connect.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayStatus {
    pub v: u8,
    pub relay: DeviceId,
    pub display: DeviceId,
    /// The display's last check-in, Unix milliseconds; absent while the relay's clock was unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_ms: Option<u64>,
    pub model: String,
    pub firmware: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<PowerSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battery_mv: Option<u16>,
    /// Since when the display runs on battery, Unix milliseconds. Absent on external power or when unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battery_since_ms: Option<u64>,
    /// When its battery was first full after external power last came, Unix milliseconds; absent when unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub full_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rssi_dbm: Option<i8>,
    pub settings: DisplaySettingsState,
    pub content: DisplayContent,
}

impl Validate for DisplayStatus {
    fn validate(&self) -> Result<(), Error> {
        version(self.v)?;
        check(
            label(&self.model, MAX_MODEL)
                && label(&self.firmware, MAX_FIRMWARE)
                && self.build.as_deref().is_none_or(|b| label(b, MAX_FIRMWARE))
                && self.content.error.as_deref().is_none_or(|e| label(e, MAX_ERROR_TEXT)),
        )?;
        [self.content.stored, self.content.applied]
            .into_iter()
            .flatten()
            .try_for_each(revision)
    }
}

/// A display's six-digit passkey. `Debug` hides it, so a logged command never shows a live code.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PairingCode(String);

impl PairingCode {
    pub fn new(code: &str) -> Result<Self, Error> {
        let code = Self(code.into());
        check(code.valid())?;
        Ok(code)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn valid(&self) -> bool {
        self.0.len() == CODE_DIGITS && self.0.bytes().all(|b| b.is_ascii_digit())
    }
}

impl fmt::Debug for PairingCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PairingCode(..)")
    }
}

/// A one-time operation in a [`RelayCommand`].
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    /// Open the relay's pairing window for one display with the passkey it shows. A display that enrolls in it is
    /// submitted with this command's request, and Politburo approves it.
    Pair { code: PairingCode },
    /// Close the window this command's request opened, if it is still open.
    CancelPair,
}

/// `relay/R/command`, not retained, from Politburo: a one-time operation. The relay drops one that names another
/// relay, has expired by its clock, or repeats a request it has already seen, and reports the rest on
/// `relay/R/command/reported`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelayCommand {
    pub v: u8,
    pub relay: DeviceId,
    /// Politburo's request number, unique per relay. A cancel carries the request it cancels.
    pub request: u64,
    pub issued_ms: u64,
    /// After this Unix millisecond the relay refuses the command unacted.
    pub expires_ms: u64,
    pub op: Command,
}

impl Validate for RelayCommand {
    fn validate(&self) -> Result<(), Error> {
        version(self.v)?;
        check(
            self.request != 0
                && self.expires_ms > self.issued_ms
                && self.expires_ms - self.issued_ms <= MAX_COMMAND_TTL_MS
                && match &self.op {
                    Command::Pair { code } => code.valid(),
                    Command::CancelPair => true,
                },
        )
    }
}

/// Where a command's pairing window stands.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandState {
    /// The window is open and waits for the display.
    Opened,
    /// A pairing attempt failed, usually a mistyped code. The window stays open until the third failure.
    Failed,
    /// A display paired and introduced itself; the relay submits it with this request.
    Enrolled,
    /// The window closed after too many failed pairings.
    Closed,
    /// The window timed out without a display.
    Expired,
    /// A cancel closed the window.
    Cancelled,
    /// The relay did not act on the command.
    Refused,
}

/// Why a relay did not act on a command.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandRefusal {
    /// The command arrived after its expiry.
    Expired,
    /// The relay's clock is not set, so it cannot check expiry.
    NoClock,
    /// The relay already has its maximum number of displays.
    Full,
    /// The relay's display records are unreadable and locked.
    Locked,
    /// Another pairing window is open.
    Busy,
}

/// `relay/R/command/reported`, not retained, from the relay: progress of one command.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandReport {
    pub v: u8,
    pub relay: DeviceId,
    pub request: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_ms: Option<u64>,
    pub state: CommandState,
    /// Set with [`CommandState::Refused`] only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<CommandRefusal>,
    /// Failed pairings in this window so far.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub failures: u8,
    /// The display that enrolled, with [`CommandState::Enrolled`] only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<DeviceId>,
}

fn is_false(value: &bool) -> bool {
    !value
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

impl Validate for CommandReport {
    fn validate(&self) -> Result<(), Error> {
        version(self.v)?;
        check(
            self.request != 0
                && (self.state == CommandState::Refused) == self.reason.is_some()
                && (self.state == CommandState::Enrolled) == self.display.is_some(),
        )
    }
}
