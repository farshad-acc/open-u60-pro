//! Extra link controls: health, leak guard, DNS poison check, AmneziaWG
//! fields, per-operator racing, endpoint rotation, Connect Home, per-device
//! routing, the Iran direct list, the signal ring, and Wi-Fi uplink.
//!
//! Secrets the owner types (WireGuard private keys, Wi-Fi passwords) are
//! stored mode 0600 and are not returned or logged.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::net::{IpAddr, ToSocketAddrs};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use crate::handlers::AppState;

const STORE: &str = "/data/local/tmp/openu60_link.json";
const SIGNAL_LOG: &str = "/data/local/tmp/openu60_signal.json";
const IRAN_LIST: &str = "/data/local/tmp/openu60_iran.txt";
pub const HOME_ENDPOINT: &str = "109.125.160.214";
const RING: usize = 256;

pub fn status(_state: &AppState) -> (u16, Value) {
    let store = load();
    (
        200,
        json!({"ok": true, "data": public_view(&store)}),
    )
}

pub fn put_health(_state: &AppState, body: &[u8]) -> (u16, Value) {
    let mut store = load();
    let parsed = parse(body);
    if let Some(enabled) = parsed.get("enabled").and_then(Value::as_bool) {
        store["health_enabled"] = json!(enabled);
    }
    if let Some(seconds) = parsed.get("interval_secs").and_then(Value::as_u64) {
        store["health_interval"] = json!(seconds.clamp(15, 3600));
    }
    if let Some(url) = parsed.get("url").and_then(Value::as_str) {
        if url.starts_with("https://") && url.len() < 200 {
            store["health_url"] = json!(url);
        }
    }
    save(&store);
    status(_state)
}

pub fn health_check(_state: &AppState) -> (u16, Value) {
    let mut store = load();
    let url = store["health_url"]
        .as_str()
        .unwrap_or("https://connectivitycheck.gstatic.com/generate_204");
    let (code, note) = probe_url(url);
    let ok = code == Some(204) || code == Some(200);
    store["health_ok"] = json!(ok);
    store["health_code"] = json!(code);
    store["health_note"] = json!(note);
    if !ok {
        let endpoints = string_list(store.get("endpoints"));
        let index = store["endpoint_index"].as_u64().unwrap_or(0) as usize;
        store["endpoint_index"] = json!(next_index(index, endpoints.len()));
    }
    save(&store);
    status(_state)
}

pub fn dns_test(_state: &AppState, body: &[u8]) -> (u16, Value) {
    let parsed = parse(body);
    let names = string_list(parsed.get("names"));
    let names = if names.is_empty() {
        vec!["example.com".into(), "gstatic.com".into()]
    } else {
        names
    };
    let mut rows = Vec::new();
    let mut poisoned = false;
    for name in &names {
        if !safe_name(name) {
            continue;
        }
        let answer = resolve_name(name);
        let bad = answer.as_deref().is_some_and(is_poisoned);
        poisoned |= bad;
        rows.push(json!({"name": name, "answer": answer, "poisoned": bad}));
    }
    let mut store = load();
    store["dns_poisoned"] = json!(poisoned);
    store["dns_checked"] = json!(unix_now());
    save(&store);
    (200, json!({"ok": true, "data": {"poisoned": poisoned, "rows": rows}}))
}

pub fn put_profiles(_state: &AppState, body: &[u8]) -> (u16, Value) {
    let mut store = load();
    let parsed = parse(body);
    if let Some(list) = parsed.get("profiles").and_then(Value::as_array) {
        let cleaned: Vec<Value> = list.iter().filter_map(clean_profile).collect();
        store["profiles"] = json!(cleaned);
    }
    if let Some(list) = parsed.get("endpoints").and_then(Value::as_array) {
        store["endpoints"] = json!(string_list(Some(&json!(list))));
    }
    save(&store);
    status(_state)
}

pub fn race(_state: &AppState, body: &[u8]) -> (u16, Value) {
    let parsed = parse(body);
    let operator = parsed
        .get("operator")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    let store = load();
    let profiles = store
        .get("profiles")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let winner = profiles.iter().find_map(|profile| {
        let endpoint = profile.get("endpoint").and_then(Value::as_str)?;
        let port = profile.get("port").and_then(Value::as_u64).unwrap_or(443) as u16;
        if tcp_open(endpoint, port) {
            profile.get("id").and_then(Value::as_str).map(str::to_string)
        } else {
            None
        }
    });
    let mut store = store;
    let mut winners = store
        .get("winners")
        .cloned()
        .unwrap_or_else(|| json!({}));
    if let Some(id) = &winner {
        winners[operator] = json!(id);
    }
    store["winners"] = winners;
    save(&store);
    (
        200,
        json!({"ok": true, "data": {"operator": operator, "winner": winner}}),
    )
}

pub fn rotate(_state: &AppState) -> (u16, Value) {
    let mut store = load();
    let count = string_list(store.get("endpoints")).len();
    let index = store["endpoint_index"].as_u64().unwrap_or(0) as usize;
    store["endpoint_index"] = json!(next_index(index, count));
    save(&store);
    status(_state)
}

pub fn home_get(_state: &AppState) -> (u16, Value) {
    let store = load();
    let home = store.get("home").cloned().unwrap_or_else(home_preset);
    (200, json!({"ok": true, "data": strip_secrets(&home)}))
}

pub fn home_put(_state: &AppState, body: &[u8]) -> (u16, Value) {
    let mut store = load();
    let mut home = store.get("home").cloned().unwrap_or_else(home_preset);
    let parsed = parse(body);
    if let Some(kind) = parsed.get("kind").and_then(Value::as_str) {
        if matches!(kind, "wireguard" | "amneziawg") {
            home["kind"] = json!(kind);
        }
    }
    if let Some(port) = parsed.get("port").and_then(Value::as_u64) {
        home["port"] = json!(port.min(65535));
    }
    for key in ["jc", "jmin", "jmax", "s1", "s2", "h1", "h2", "h3", "h4"] {
        if parsed.get(key).is_some() {
            home[key] = parsed[key].clone();
        }
    }
    if let Some(key) = parsed.get("private_key").and_then(Value::as_str) {
        if !key.is_empty() && key.len() < 128 {
            home["has_private_key"] = json!(true);
            home["private_key"] = json!(key);
        }
    }
    home["endpoint"] = json!(HOME_ENDPOINT);
    store["home"] = home;
    save(&store);
    home_get(_state)
}

pub fn devices_get(_state: &AppState) -> (u16, Value) {
    let store = load();
    (
        200,
        json!({"ok": true, "data": {"rules": store.get("devices").cloned().unwrap_or(json!([]))}}),
    )
}

pub fn devices_put(_state: &AppState, body: &[u8]) -> (u16, Value) {
    let mut store = load();
    let parsed = parse(body);
    let rules = parsed
        .get("rules")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|item| {
                    let mac = item.get("mac").and_then(Value::as_str)?;
                    let mode = item.get("mode").and_then(Value::as_str)?;
                    if !valid_mac(mac) || !matches!(mode, "direct" | "tunnel" | "blocked") {
                        return None;
                    }
                    Some(json!({"mac": mac.to_ascii_lowercase(), "mode": mode}))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    store["devices"] = json!(rules);
    save(&store);
    devices_get(_state)
}

pub fn iran_update(_state: &AppState) -> (u16, Value) {
    let mut store = load();
    let url = store["iran_url"].as_str().unwrap_or("");
    if !url.starts_with("https://") {
        return (
            200,
            json!({"ok": true, "data": {
                "updated": false,
                "reason": "no https list URL is configured",
                "updated_at": store["iran_updated"].as_i64().unwrap_or(0),
            }}),
        );
    }
    match ureq::get(url).call() {
        Ok(mut response) => {
            let body = response.body_mut().read_to_string().unwrap_or_default();
            let _ = fs::write(IRAN_LIST, body.as_bytes());
            store["iran_updated"] = json!(unix_now());
            save(&store);
            (
                200,
                json!({"ok": true, "data": {"updated": true, "updated_at": unix_now(), "bytes": body.len()}}),
            )
        }
        Err(error) => (
            200,
            json!({"ok": true, "data": {"updated": false, "reason": error.to_string()}}),
        ),
    }
}

pub fn signal_log(_state: &AppState) -> (u16, Value) {
    let samples = read_ring();
    (
        200,
        json!({"ok": true, "data": {"count": samples.len(), "samples": samples}}),
    )
}

pub fn signal_csv(_state: &AppState) -> (u16, Value) {
    let mut csv = String::from("unix,rsrp,rsrq,sinr,band,cell\n");
    for sample in read_ring() {
        csv.push_str(&format!(
            "{},{},{},{},{},{}\n",
            sample["unix"].as_i64().unwrap_or(0),
            sample["rsrp"].as_f64().unwrap_or(0.0),
            sample["rsrq"].as_f64().unwrap_or(0.0),
            sample["sinr"].as_f64().unwrap_or(0.0),
            sample["band"].as_str().unwrap_or(""),
            sample["cell"].as_str().unwrap_or(""),
        ));
    }
    (200, json!({"ok": true, "data": {"csv": csv}}))
}

pub fn signal_post(_state: &AppState, body: &[u8]) -> (u16, Value) {
    let parsed = parse(body);
    signal_record(json!({
        "unix": unix_now(),
        "rsrp": parsed.get("rsrp").cloned().unwrap_or(Value::Null),
        "rsrq": parsed.get("rsrq").cloned().unwrap_or(Value::Null),
        "sinr": parsed.get("sinr").cloned().unwrap_or(Value::Null),
        "band": parsed.get("band").and_then(Value::as_str).unwrap_or(""),
        "cell": parsed.get("cell").and_then(Value::as_str).unwrap_or(""),
    }));
    signal_log(_state)
}

pub fn signal_record(sample: Value) {
    let mut ring = read_ring();
    ring.push(sample);
    if ring.len() > RING {
        let drop_n = ring.len() - RING;
        ring.drain(0..drop_n);
    }
    let _ = write_private(SIGNAL_LOG, serde_json::json!(ring).to_string().as_bytes());
}

pub fn sta_get(_state: &AppState) -> (u16, Value) {
    let store = load();
    let sta = store.get("sta").cloned().unwrap_or(json!({"enabled": false}));
    (200, json!({"ok": true, "data": strip_secrets(&sta)}))
}

pub fn sta_put(_state: &AppState, body: &[u8]) -> (u16, Value) {
    let mut store = load();
    let parsed = parse(body);
    let mut sta = store.get("sta").cloned().unwrap_or(json!({}));
    if let Some(enabled) = parsed.get("enabled").and_then(Value::as_bool) {
        sta["enabled"] = json!(enabled);
    }
    if let Some(ssid) = parsed.get("ssid").and_then(Value::as_str) {
        sta["ssid"] = json!(ssid);
    }
    if parsed.get("key").and_then(Value::as_str).is_some_and(|key| !key.is_empty()) {
        sta["has_key"] = json!(true);
        sta["key"] = parsed["key"].clone();
    }
    sta["note"] = json!("Saved on the router. Joining that network as WAN still depends on the firmware STA interface.");
    store["sta"] = sta;
    save(&store);
    sta_get(_state)
}

pub fn note_selected(kind: &str) -> (u16, Value) {
    let mut store = load();
    store["selected"] = json!(kind);
    save(&store);
    (
        200,
        json!({"ok": true, "data": {
            "selected": kind,
            "applied": false,
            "reason": "AmneziaWG is saved. It starts when amneziawg-go or the kernel module is installed.",
        }}),
    )
}

pub fn leak_plan(tunnel_has_v6: bool, guard_on: bool) -> bool {
    guard_on && !tunnel_has_v6
}

pub fn is_poisoned(answer: &str) -> bool {
    let Ok(addr) = answer.parse::<IpAddr>() else {
        return false;
    };
    match addr {
        IpAddr::V4(v4) => {
            let octets = v4.octets();
            octets[0] == 10 && octets[1] == 10 && octets[2] == 34
        }
        IpAddr::V6(_) => false,
    }
}

pub fn next_index(current: usize, len: usize) -> usize {
    if len == 0 {
        0
    } else {
        (current + 1) % len
    }
}

fn home_preset() -> Value {
    json!({
        "kind": "wireguard",
        "endpoint": HOME_ENDPOINT,
        "port": 51820,
        "has_private_key": false,
        "note": "Keys stay on the router after you type them. This preset only fills the home address.",
    })
}

fn public_view(store: &Value) -> Value {
    json!({
        "health_ok": store["health_ok"].as_bool().unwrap_or(false),
        "health_code": store["health_code"].clone(),
        "health_interval": store["health_interval"].as_u64().unwrap_or(60),
        "endpoint_index": store["endpoint_index"].as_u64().unwrap_or(0),
        "endpoints": string_list(store.get("endpoints")),
        "winners": store.get("winners").cloned().unwrap_or(json!({})),
        "dns_poisoned": store["dns_poisoned"].as_bool().unwrap_or(false),
        "iran_updated": store["iran_updated"].as_i64().unwrap_or(0),
        "profiles": store.get("profiles").cloned().unwrap_or(json!([])).as_array().map(|list| list.iter().map(strip_secrets).collect::<Vec<_>>()).unwrap_or_default(),
        "home": strip_secrets(&store.get("home").cloned().unwrap_or_else(home_preset)),
        "devices": store.get("devices").cloned().unwrap_or(json!([])),
        "sta": strip_secrets(&store.get("sta").cloned().unwrap_or(json!({"enabled": false}))),
        "update": "Signed A/B updates with rollback are /api/update/*. The verification key on the agent is public.",
        "events": "/api/events",
    })
}

fn strip_secrets(value: &Value) -> Value {
    let mut copy = value.clone();
    if let Some(map) = copy.as_object_mut() {
        for key in ["private_key", "key", "password", "preshared_key"] {
            if map.remove(key).is_some() {
                map.insert(format!("has_{key}"), json!(true));
            }
        }
    }
    copy
}

fn clean_profile(value: &Value) -> Option<Value> {
    let id = value.get("id").and_then(Value::as_str)?;
    let kind = value.get("kind").and_then(Value::as_str).unwrap_or("vless");
    if !matches!(kind, "vless" | "hysteria2" | "amneziawg" | "wireguard") {
        return None;
    }
    if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') || id.len() > 40 {
        return None;
    }
    let mut profile = json!({
        "id": id,
        "kind": kind,
        "endpoint": value.get("endpoint").and_then(Value::as_str).unwrap_or(""),
        "port": value.get("port").and_then(Value::as_u64).unwrap_or(443),
    });
    if kind == "amneziawg" {
        for key in ["jc", "jmin", "jmax", "s1", "s2", "h1", "h2", "h3", "h4"] {
            if let Some(number) = value.get(key) {
                profile[key] = number.clone();
            }
        }
    }
    Some(profile)
}

fn probe_url(url: &str) -> (Option<u16>, String) {
    match ureq::get(url).call() {
        Ok(response) => (Some(response.status().as_u16()), "ok".into()),
        Err(ureq::Error::StatusCode(code)) => (Some(code), "http".into()),
        Err(error) => (None, error.to_string()),
    }
}

fn resolve_name(name: &str) -> Option<String> {
    std::net::ToSocketAddrs::to_socket_addrs(&(name, 443u16))
        .ok()
        .and_then(|mut list| list.next())
        .map(|addr| addr.ip().to_string())
}

fn tcp_open(host: &str, port: u16) -> bool {
    std::net::TcpStream::connect_timeout(
        &match (host, port).to_socket_addrs() {
            Ok(mut list) => match list.next() {
                Some(addr) => addr,
                None => return false,
            },
            Err(_) => return false,
        },
        std::time::Duration::from_secs(2),
    )
    .is_ok()
}

fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() < 200
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
}

fn valid_mac(mac: &str) -> bool {
    let parts: Vec<&str> = mac.split(':').collect();
    parts.len() == 6
        && parts.iter().all(|part| part.len() == 2 && part.chars().all(|c| c.is_ascii_hexdigit()))
}

fn string_list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn parse(body: &[u8]) -> Value {
    serde_json::from_slice(body).unwrap_or(json!({}))
}

fn load() -> Value {
    fs::read_to_string(STORE)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| json!({}))
}

fn save(value: &Value) {
    let _ = write_private(STORE, value.to_string().as_bytes());
}

fn read_ring() -> Vec<Value> {
    fs::read_to_string(SIGNAL_LOG)
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<Value>>(&text).ok())
        .unwrap_or_default()
}

fn write_private(path: &str, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = Path::new(path).parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| error.to_string())?;
    file.write_all(bytes).map_err(|error| error.to_string())
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poisoned_answers_are_the_known_hijack_range() {
        assert!(is_poisoned("10.10.34.36"));
        assert!(!is_poisoned("1.1.1.1"));
        assert!(!is_poisoned("not-an-ip"));
    }

    #[test]
    fn failover_wraps_the_endpoint_list() {
        assert_eq!(next_index(0, 3), 1);
        assert_eq!(next_index(2, 3), 0);
        assert_eq!(next_index(4, 0), 0);
    }

    #[test]
    fn ipv6_is_blocked_only_when_the_tunnel_has_none() {
        assert!(leak_plan(false, true));
        assert!(!leak_plan(true, true));
        assert!(!leak_plan(false, false));
    }

    #[test]
    fn home_preset_has_the_address_and_no_key() {
        let home = home_preset();
        assert_eq!(home["endpoint"], HOME_ENDPOINT);
        assert_eq!(home["has_private_key"], false);
        assert!(home.get("private_key").is_none());
    }

    #[test]
    fn secrets_are_stripped_from_the_public_view() {
        let shown = strip_secrets(&json!({"private_key": "secret-value", "endpoint": HOME_ENDPOINT}));
        assert!(shown.get("private_key").is_none());
        assert_eq!(shown["has_private_key"], true);
        assert_eq!(shown["endpoint"], HOME_ENDPOINT);
    }
}
