# hopg-cli

Run `cargo build -p hopg-cli` at the repository root. The examples use fictional data.
The codec and offline checks need no broker.

```sh
cli=target/debug/hopg-cli
id=001122334455
record='{"version":1,"category":"content","target":{"relay":"001122334455"},"revision":1,"issued_at":null,"operation":"set","template_id":1,"template_revision":1,"values":{"text":"Hi"}}'
printf '%s' "$record" | "$cli" size
printf '%s' "$record" | "$cli" encode --hex
printf '%s' "$record" | "$cli" encode | "$cli" decode
printf 'Hi' | "$cli" publish "$id" text --dry-run
printf 'hopaganda/v1/relay/001122334455/reported\t0101001122334455000011223344550100\n' | "$cli" observe "$id" --stdin
```

The example is 17 bytes. Encode reads complete content JSON and writes binary by default.
Decode also understands reports and heartbeats. Use `--hex` on either command for hexadecimal I/O.
Dry-run and offline observation exchange one topic, a tab and hexadecimal payload per line.

## MQTT

Install Mosquitto 2.x clients (`mosquitto_pub` and `mosquitto_sub`). Set `HOPG_HOST` to the broker hostname.
TLS uses system trust or `HOPG_CA` pointing to a private PEM CA. Override `HOPG_PORT` (default 8883)
and `HOPG_ROOT` (default `hopaganda/v1`) as needed. Only explicit `HOPG_PLAINTEXT=1` selects development
plaintext on port 1883. For authenticated brokers use private, permission-restricted Mosquitto client
configuration files outside Git. Keep those files free of extra topics and conflicting transport options.

Use the actual relay ID in both the record and command. In one terminal run
`"$cli" observe "$id"` to follow availability, status, telemetry and reported acceptance.
In another terminal submit one input at a time.

```sh
printf '%s' "$record" | "$cli" encode | "$cli" publish "$id" postcard
printf '%s' '{"template_id":1,"template_revision":1,"values":{"text":"Hello"}}' | "$cli" publish "$id" json
printf '%s' 'Å' | "$cli" publish "$id" text
```

All three use MQTT 3.1.1 with retained QoS 1. A broker acknowledgement only confirms the publish.
The binary report carries the relay's durable local revision. The OLED has no delivery identity.
