//! The addresses qBittorrent is reached by, as the manifest names them, the host-header
//! validation its starting configuration keeps on, and the configuration it is recorded over.

use toml::{Table, Value};

/// The lines the recorded configuration adds to the starting one: DHT, local peer discovery
/// and the peer-country lookup off.
const RECORDING_ONLY: [&str; 4] = [
    "[BitTorrent]",
    "Session\\DHTEnabled=false",
    "Session\\LSDEnabled=false",
    "Connection\\ResolvePeerCountries=false",
];

fn read(path: &str) -> String {
    std::fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR"))).unwrap_or_default()
}

fn manifest() -> Table {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/plugin.toml"))
        .unwrap_or_default()
        .parse()
        .unwrap_or_default()
}

#[test]
fn every_address_qbittorrent_is_reached_by_names_the_port_its_web_ui_listens_on() {
    let manifest = manifest();
    let qbittorrent = manifest
        .get("service")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_table)
        .find(|service| service.get("id").and_then(Value::as_str) == Some("qbittorrent"));
    let named = qbittorrent.map(|service| {
        [
            service.get("listens"),
            service.get("port"),
            service.get("env").and_then(|env| env.get("WEBUI_PORT")),
        ]
        .map(|port| port.and_then(Value::as_integer))
    });
    let addressed = qbittorrent_adapter::adapter::ADDRESS
        .rsplit_once(':')
        .and_then(|(_, port)| port.parse::<i64>().ok());
    assert!(addressed.is_some());
    assert_eq!(named, Some([addressed; 3]));
}

#[test]
fn the_starting_configuration_keeps_host_header_validation_on() {
    let configuration = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/config/qbittorrent/qBittorrent/qBittorrent.conf"
    ))
    .unwrap_or_default();
    let validation: Vec<&str> = configuration
        .lines()
        .filter(|line| line.starts_with("WebUI\\HostHeaderValidation="))
        .collect();
    assert_eq!(validation, ["WebUI\\HostHeaderValidation=true"]);
}

#[test]
fn qbittorrent_is_recorded_over_its_starting_configuration_with_dht_discovery_and_the_country_lookup_off(
) {
    let manifest = manifest();
    let replacements = manifest
        .get("service")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_table)
        .find(|service| service.get("id").and_then(Value::as_str) == Some("qbittorrent"))
        .and_then(|service| service.get("recorded_replacements"))
        .and_then(Value::as_table)
        .cloned()
        .unwrap_or_default();
    let replacement = replacements
        .get("qBittorrent/qBittorrent.conf")
        .and_then(Value::as_str)
        .unwrap_or_default();
    assert_eq!(replacements.len(), 1);
    assert_eq!(replacement, "recording/qbittorrent/qBittorrent.conf");

    let starting = read("config/qbittorrent/qBittorrent/qBittorrent.conf");
    let recorded = read(replacement);
    let written = |text: &str| {
        text.lines()
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let added: Vec<String> = written(&recorded)
        .into_iter()
        .filter(|line| RECORDING_ONLY.contains(&line.as_str()))
        .collect();
    let kept: Vec<String> = written(&recorded)
        .into_iter()
        .filter(|line| !RECORDING_ONLY.contains(&line.as_str()))
        .collect();
    assert!(!written(&starting).is_empty());
    assert_eq!(added.len(), RECORDING_ONLY.len());
    assert_eq!(kept, written(&starting));
    assert!(written(&starting)
        .iter()
        .all(|line| !line.starts_with("[BitTorrent]")
            && !line.starts_with("Session\\DHTEnabled")
            && !line.starts_with("Session\\LSDEnabled")
            && !line.starts_with("Connection\\ResolvePeerCountries")));
}
