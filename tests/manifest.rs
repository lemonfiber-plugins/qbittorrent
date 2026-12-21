//! The addresses qBittorrent is reached by, as the manifest names them, and the host-header
//! validation its starting configuration keeps on.

use toml::{Table, Value};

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
