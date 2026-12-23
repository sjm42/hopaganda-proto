// SPDX-License-Identifier: MIT
use hopaganda_proto::settings::{ZONES, valid_time_zone, zone_names, zone_rule, zones_script};

const HELSINKI: &str = "EET-2EEST,M3.5.0/3,M10.5.0/4";

#[test]
fn every_zone_has_a_valid_rule_and_one_entry() {
    assert!(ZONES.len() > 400);
    for pair in ZONES.windows(2) {
        assert!(pair[0].0 < pair[1].0, "{} before {}", pair[0].0, pair[1].0);
    }
    for (name, rule) in ZONES {
        assert!(valid_time_zone(rule), "{name}: {rule}");
        assert!(
            !name.contains(['"', '\\', '<', '>', '&']) && !rule.contains(['"', '\\']),
            "{name}"
        );
    }
}

#[test]
fn names_resolve_to_rules() {
    for name in [
        "Europe/Helsinki",
        " europe/helsinki ",
        "Helsinki",
        "Tallinn",
        "Europe/Kiev",
        "Europe/Kyiv",
    ] {
        assert_eq!(zone_rule(name), Some(HELSINKI), "{name}");
    }
    assert_eq!(zone_rule("sao paulo"), zone_rule("America/Sao_Paulo"));
    assert_eq!(zone_rule("UTC"), Some("UTC0"));
    assert_eq!(zone_rule("Asia/Kathmandu"), Some("<+0545>-5:45"));
    assert_eq!(zone_rule("Asia/Jerusalem"), Some("IST-2IDT,M3.4.4/26,M10.5.0"));
    for unknown in ["EET", "Europe/Nowhere", "", HELSINKI] {
        assert_eq!(zone_rule(unknown), None, "{unknown}");
    }
    let names: Vec<_> = zone_names(HELSINKI).collect();
    assert!(names.contains(&"Europe/Helsinki") && names.contains(&"Europe/Athens"));
    assert!(names.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn the_script_lists_every_zone() {
    let script = zones_script();
    assert!(script.contains(r#"["Europe/Helsinki","EET-2EEST,M3.5.0/3,M10.5.0/4"]"#));
    assert_eq!(script.matches("\",\"").count(), ZONES.len());
    assert!(script.contains("datalist[data-zones]") && script.contains("function describeZone(input)"));
    // The options' text is the name: Firefox searches and shows nothing else.
    assert!(script.contains(r#"new Option(name.replaceAll("_", " "), name)"#));
}
