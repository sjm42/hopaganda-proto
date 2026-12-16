//! Linux client. Mosquitto clients own TLS, broker authentication and MQTT framing.
use hopaganda_proto::{self as wire, Content, DeviceId, Message, Operation, Target, json};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::{env, error::Error};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const USAGE: &str = "hopg-cli encode [--hex] | size       < full-content.json
hopg-cli decode [--hex]              < record
hopg-cli publish ID postcard|json|text [--dry-run] < payload
hopg-cli observe ID [--stdin]
Set HOPG_HOST for live MQTT. HOPG_PORT, HOPG_CA and HOPG_ROOT are optional.
TLS is the default. Set HOPG_PLAINTEXT=1 only on an isolated development network.
Publish reads raw Postcard, REST editor JSON or literal UTF-8. Observe reads Mosquitto %t<TAB>%x with --stdin.";

fn input(max: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    io::stdin().take((max + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > max {
        return Err("input too large".into());
    }
    Ok(bytes)
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn unhex(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut digits = bytes.iter().filter(|b| !b.is_ascii_whitespace());
    let mut out = Vec::new();
    while let Some(&high) = digits.next() {
        let low = *digits.next().ok_or("odd hex length")?;
        let digit = |b: u8| char::from(b).to_digit(16).ok_or("invalid hex");
        out.push((digit(high)? * 16 + digit(low)?) as u8);
    }
    Ok(out)
}

fn decoded(record: &Message<'_>) -> Result<String> {
    Ok(match record {
        Message::Content(_) => json::encode(record)?,
        Message::Report(r) => {
            let target = match r.target {
                Target::Relay(id) => json!({"relay":id.to_string()}),
                Target::Display(id) => json!({"display":id.to_string()}),
            };
            json!({"version":wire::VERSION,"category":"report","relay":r.relay.to_string(),"target":target,
                "revision":r.revision,"result":format!("{:?}",r.result)})
            .to_string()
        }
        Message::Heartbeat(h) => json!({"version":wire::VERSION,"category":"heartbeat","relay":h.relay.to_string(),
            "uptime_s":h.uptime_seconds,"rssi_dbm":h.rssi_dbm,"enrolled_count":h.enrolled_count})
        .to_string(),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Editor {
    template_id: u16,
    template_revision: u16,
    values: Values,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Values {
    text: String,
}

fn submission(id: DeviceId, format: &str, bytes: &[u8]) -> Result<&'static str> {
    if bytes.is_empty() {
        return Err("empty publications delete retained state".into());
    }
    let target = Target::Relay(id);
    let (suffix, text) = match format {
        "postcard" => {
            wire::decode_content(bytes, target)?;
            return Ok("set");
        }
        "text" => ("set/text", str::from_utf8(bytes)?.to_owned()),
        "json" => {
            // Serde structs can also deserialize from positional arrays. REST requires objects.
            let body: Value = serde_json::from_slice(bytes)?;
            if !body.is_object() || !body["values"].is_object() {
                return Err("expected editor objects".into());
            }
            let value: Editor = serde_json::from_slice(bytes).map_err(|_| "expected a REST content body")?;
            if value.template_id != 1 || value.template_revision != 1 {
                return Err("unsupported template".into());
            }
            ("set/json", value.values.text)
        }
        _ => return Err(USAGE.into()),
    };
    // A lower bound. Only the relay knows its next local revision and timestamp.
    wire::encoded_len(&Message::Content(Content {
        target,
        revision: 1,
        issued_at: None,
        operation: Operation::PlainText(text.into()),
    }))?;
    Ok(suffix)
}

fn client(name: &str) -> Result<Command> {
    let mut cmd = Command::new(name);
    let host = env::var("HOPG_HOST").map_err(|_| "set HOPG_HOST to the broker hostname")?;
    let plain = env::var("HOPG_PLAINTEXT").as_deref() == Ok("1");
    let port = env::var("HOPG_PORT").unwrap_or_else(|_| if plain { "1883" } else { "8883" }.into());
    cmd.args(["-V", "mqttv311", "-q", "1", "-h", &host, "-p", &port]);
    if !plain {
        if let Some(path) = env::var_os("HOPG_CA") {
            cmd.arg("--cafile").arg(path);
        } else {
            cmd.arg("--tls-use-os-certs");
        }
    }
    Ok(cmd)
}

fn publish(topic: &str, payload: &[u8]) -> Result<()> {
    let mut child = client("mosquitto_pub")?
        .args(["-r", "-s", "-t", topic])
        .stdin(Stdio::piped())
        .spawn()?;
    let result = child.stdin.take().ok_or("missing publisher pipe")?.write_all(payload);
    if !child.wait()?.success() {
        return Err("MQTT publish failed".into());
    }
    result?;
    eprintln!("Broker acknowledged {topic}. Check reported for durable acceptance.");
    Ok(())
}

fn observe(mut reader: impl BufRead, base: &str, id: DeviceId) -> Result<()> {
    loop {
        let mut line = String::new();
        if reader.by_ref().take(33_024).read_line(&mut line)? == 0 {
            break;
        }
        if line.len() >= 33_024 {
            return Err("oversized broker message".into());
        }
        let (topic, payload) = line
            .trim_end_matches(['\r', '\n'])
            .split_once('\t')
            .ok_or("expected topic and hex")?;
        let suffix = topic.strip_prefix(base).ok_or("unexpected topic")?;
        let bytes = unhex(payload.as_bytes())?;
        let value = match suffix {
            "reported" => {
                let msg = wire::decode(&bytes)?;
                if !matches!(msg,Message::Report(r) if r.relay==id && r.target==Target::Relay(id)) {
                    return Err("mismatched report".into());
                }
                decoded(&msg)?
            }
            "availability" if bytes == b"online" || bytes == b"offline" => String::from_utf8(bytes)?,
            "status" | "telemetry" => serde_json::from_slice::<Value>(&bytes)?.to_string(),
            _ => return Err("invalid standalone topic or payload".into()),
        };
        println!("{topic}\t{value}");
    }
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["encode"] | ["encode", "--hex"] | ["size"] => {
            let data = input(json::MAX_JSON_BYTES)?;
            let msg = json::decode(&data)?;
            if args[0] == "size" {
                println!("{}", wire::encoded_len(&msg)?);
            } else if args.len() == 2 {
                println!("{}", hex(&wire::encode(&msg)?));
            } else {
                io::stdout().write_all(&wire::encode(&msg)?)?;
            }
        }
        ["decode"] | ["decode", "--hex"] => {
            let bytes = if args.len() == 2 {
                unhex(&input(16384)?)?
            } else {
                input(wire::MAX_RECORD_BYTES)?
            };
            println!("{}", decoded(&wire::decode(&bytes)?)?);
        }
        ["publish", id, _, ..] | ["observe", id, ..] => {
            let id: DeviceId = id.parse()?;
            let root = env::var("HOPG_ROOT").unwrap_or_else(|_| "hopaganda/v1".into());
            if root.is_empty() || root.len() > 96 || root.ends_with('/') || root.contains(['#', '+', '\n', '\r', '\t'])
            {
                return Err("invalid HOPG_ROOT".into());
            }
            let base = format!("{root}/relay/{id}/");
            match args.as_slice() {
                ["publish", _, format] | ["publish", _, format, "--dry-run"] => {
                    let bytes = input(16384)?;
                    let topic = format!("{base}{}", submission(id, format, &bytes)?);
                    if args.len() == 4 {
                        println!("{topic}\t{}", hex(&bytes));
                    } else {
                        publish(&topic, &bytes)?;
                    }
                }
                ["observe", _, "--stdin"] => observe(io::stdin().lock(), &base, id)?,
                ["observe", _] => {
                    let mut cmd = client("mosquitto_sub")?;
                    for suffix in ["availability", "status", "telemetry", "reported"] {
                        cmd.arg("-t").arg(format!("{base}{suffix}"));
                    }
                    let mut child = cmd.args(["-F", "%t\t%x"]).stdout(Stdio::piped()).spawn()?;
                    let pipe = child.stdout.take().ok_or("missing subscriber pipe")?;
                    let result = observe(BufReader::new(pipe), &base, id);
                    if result.is_err() {
                        let _ = child.kill();
                    }
                    let status = child.wait()?;
                    result?;
                    if !status.success() {
                        return Err("MQTT subscription failed".into());
                    }
                }
                _ => return Err(USAGE.into()),
            }
        }
        ["--help"] | ["-h"] => println!("{USAGE}"),
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("hopg-cli: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: DeviceId = DeviceId([0, 17, 34, 51, 68, 85]);

    #[test]
    fn publisher_preflight() {
        let bytes = unhex(b"01 00 00 00 11 22 33 44 55 01 00 00 01 01 02 48 69").unwrap();
        assert_eq!(submission(ID, "postcard", &bytes).unwrap(), "set");
        assert!(submission(DeviceId([1; 6]), "postcard", &bytes).is_err());
        assert!(submission(ID, "text", b"").is_err());
        assert!(submission(ID, "text", &[0xff]).is_err());
        assert!(
            submission(
                ID,
                "json",
                br#"{"template_id":1,"template_revision":1,"values":["Hi"]}"#
            )
            .is_err()
        );
        assert!(unhex(b"aa b").is_err());
        assert!(unhex(b"zy").is_err());
    }

    #[test]
    fn subscriber_binds_report_to_route() {
        let data =
            b"root/availability\t6f6e6c696e65\nroot/status\t7b7d\nroot/reported\t0101001122334455000011223344550100\n";
        observe(&data[..], "root/", ID).unwrap();
        assert!(observe(&data[..], "root/", DeviceId([0; 6])).is_err());
        assert!(observe(&data[..], "other/", ID).is_err());
    }
}
