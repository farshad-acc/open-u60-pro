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
const RING: usize = 8640;
const STA_CONF: &str = "/data/local/tmp/openu60_sta.conf";
const IRAN_CONF: &str = "/tmp/dnsmasq.d/openu60-iran.conf";
const DEFAULT_IRAN_URL: &str =
    "https://github.com/bootmortis/iran-hosted-domains/releases/latest/download/domains.txt";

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

pub fn boot(state: std::sync::Arc<AppState>) {
    let _ = std::thread::Builder::new()
        .name("link-suite".into())
        .spawn(move || {
            let mut ticks: u64 = 0;
            loop {
                std::thread::sleep(std::time::Duration::from_secs(30));
                ticks += 1;
                sample_signal(&state);
                let store = load();
                let interval = store["health_interval"].as_u64().unwrap_or(60).max(15);
                if store["health_enabled"].as_bool().unwrap_or(true) && ticks % (interval / 30).max(1) == 0
                {
                    let _ = health_check(&state);
                }
                let updated = store["iran_updated"].as_i64().unwrap_or(0);
                if unix_now().saturating_sub(updated) > 7 * 24 * 3600 {
                    let _ = iran_update(&state);
                }
                sync_v6_guard();
                let _ = sync_device_rules();
            }
        });
}

pub fn health_check(state: &AppState) -> (u16, Value) {
    let mut store = load();
    let url = store["health_url"]
        .as_str()
        .unwrap_or("https://connectivitycheck.gstatic.com/generate_204")
        .to_string();
    let (code, note, ms) = probe_through_tunnel(&url);
    let ok = code == Some(204) || code == Some(200);
    store["health_ok"] = json!(ok);
    store["health_code"] = json!(code);
    store["health_note"] = json!(note);
    store["health_ms"] = json!(ms);
    store["health_at"] = json!(unix_now());
    if !ok {
        let endpoints = string_list(store.get("endpoints"));
        let index = store["endpoint_index"].as_u64().unwrap_or(0) as usize;
        let next = next_index(index, endpoints.len());
        store["endpoint_index"] = json!(next);
        if let Some(endpoint) = endpoints.get(next) {
            if let Err(error) = state.wireguard.rotate_endpoint(endpoint) {
                store["health_note"] = json!(format!("failover did not apply: {error}"));
            }
        }
    }
    save(&store);
    status(state)
}

pub fn dns_test(_state: &AppState, body: &[u8]) -> (u16, Value) {
    let parsed = parse(body);
    let names = string_list(parsed.get("names"));
    let names = if names.is_empty() {
        vec!["example.com".into(), "gstatic.com".into()]
    } else {
        names
    };
    let (tunnel_dns, _) = crate::wireguard::split_route_targets();
    let tunnel_dns = tunnel_dns.first().cloned().unwrap_or_else(|| "10.8.0.1".into());
    let carrier_dns = carrier_resolver().unwrap_or_else(|| "1.1.1.1".into());
    let mut rows = Vec::new();
    let mut poisoned = false;
    for name in &names {
        if !safe_name(name) {
            continue;
        }
        let via_tunnel = dig_at(&tunnel_dns, name);
        let via_carrier = dig_at(&carrier_dns, name);
        let bad = via_tunnel.as_deref().is_some_and(is_poisoned)
            || via_carrier.as_deref().is_some_and(is_poisoned);
        poisoned |= bad;
        rows.push(json!({
            "name": name,
            "tunnel": via_tunnel,
            "carrier": via_carrier,
            "poisoned": bad,
        }));
    }
    let mut store = load();
    store["dns_poisoned"] = json!(poisoned);
    store["dns_checked"] = json!(unix_now());
    store["dns_rows"] = json!(rows);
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

pub fn race(state: &AppState, body: &[u8]) -> (u16, Value) {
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
    let mut results = Vec::new();
    let mut winner: Option<String> = None;
    for profile in &profiles {
        let id = profile.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        let kind = profile.get("kind").and_then(Value::as_str).unwrap_or("");
        let (ms, note) = measure_profile(state, profile);
        if winner.is_none() && ms.is_some() {
            winner = Some(id.clone());
        }
        results.push(json!({"id": id, "kind": kind, "ms": ms, "note": note}));
    }
    let mut store = store;
    let mut winners = store
        .get("winners")
        .cloned()
        .unwrap_or_else(|| json!({}));
    if let Some(id) = &winner {
        winners[operator] = json!(id);
    }
    store["winners"] = winners;
    store["race_results"] = json!(results);
    save(&store);
    (
        200,
        json!({"ok": true, "data": {"operator": operator, "winner": winner, "results": results}}),
    )
}

pub fn rotate(state: &AppState) -> (u16, Value) {
    let mut store = load();
    let endpoints = string_list(store.get("endpoints"));
    let index = store["endpoint_index"].as_u64().unwrap_or(0) as usize;
    let next = next_index(index, endpoints.len());
    store["endpoint_index"] = json!(next);
    if let Some(endpoint) = endpoints.get(next) {
        match state.wireguard.rotate_endpoint(endpoint) {
            Ok(()) => store["rotate_note"] = json!("applied"),
            Err(error) => store["rotate_note"] = json!(error),
        }
    }
    save(&store);
    status(state)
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
    if let Some(key) = parsed.get("public_key").and_then(Value::as_str) {
        if !key.is_empty() && key.len() < 128 {
            home["public_key"] = json!(key);
        }
    }
    if let Some(key) = parsed.get("private_key").and_then(Value::as_str) {
        if !key.is_empty() && key.len() < 128 {
            home["has_private_key"] = json!(true);
            home["private_key"] = json!(key);
        }
    }
    if let Some(endpoint) = parsed.get("endpoint").and_then(Value::as_str) {
        if safe_endpoint(endpoint) {
            home["endpoint"] = json!(endpoint);
        }
    } else if home.get("endpoint").and_then(Value::as_str).unwrap_or("").is_empty() {
        home["endpoint"] = json!(HOME_ENDPOINT);
    }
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
                    let name = item.get("name").and_then(Value::as_str).unwrap_or("");
                    let name = if name.len() <= 40 && !name.chars().any(|c| c.is_control()) {
                        name
                    } else {
                        ""
                    };
                    Some(json!({"mac": mac.to_ascii_lowercase(), "name": name, "mode": mode}))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    store["devices"] = json!(rules);
    save(&store);
    let _ = sync_device_rules();
    devices_get(_state)
}

pub fn iran_update(_state: &AppState) -> (u16, Value) {
    let mut store = load();
    let url = store["iran_url"].as_str().unwrap_or(DEFAULT_IRAN_URL);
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
            let count = body.lines().map(str::trim).filter(|line| safe_name(line)).count();
            let note = install_direct_list(&body, count);
            store["iran_updated"] = json!(unix_now());
            store["iran_count"] = json!(count);
            store["iran_note"] = json!(note);
            save(&store);
            (
                200,
                json!({"ok": true, "data": {"updated": true, "updated_at": unix_now(), "bytes": body.len(), "count": count, "note": store["iran_note"]}}),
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
    apply_sta(&mut sta);
    store["sta"] = sta;
    save(&store);
    sta_get(_state)
}

pub fn note_selected(kind: &str) -> (u16, Value) {
    let mut store = load();
    store["selected"] = json!(kind);
    let (applied, reason) = if kind == "amneziawg" {
        try_start_awg(store.get("home").unwrap_or(&json!({})))
    } else {
        (false, "saved".into())
    };
    store["awg_applied"] = json!(applied);
    store["awg_reason"] = json!(reason);
    save(&store);
    (
        200,
        json!({"ok": true, "data": {"selected": kind, "applied": applied, "reason": store["awg_reason"]}}),
    )
}

fn try_start_awg(home: &Value) -> (bool, String) {
    let binary = "/data/local/tmp/amneziawg-go";
    if !Path::new(binary).exists() {
        return (false, "copy the aarch64 amneziawg-go artifact to /data/local/tmp/amneziawg-go".into());
    }
    let _ = std::process::Command::new(binary).arg("awg0").spawn();
    std::thread::sleep(std::time::Duration::from_millis(400));
    let private_key = home.get("private_key").and_then(Value::as_str).unwrap_or("");
    let public_key = home.get("public_key").and_then(Value::as_str).unwrap_or("");
    if private_key.is_empty() || public_key.is_empty() {
        return (false, "amneziawg-go is installed; add the interface and peer keys in Connect Home".into());
    }
    let Some(private_hex) = key_to_hex(private_key) else {
        return (false, "the interface key is not a WireGuard key".into());
    };
    let Some(public_hex) = key_to_hex(public_key) else {
        return (false, "the peer key is not a WireGuard key".into());
    };
    let endpoint = format!(
        "{}:{}",
        home.get("endpoint").and_then(Value::as_str).unwrap_or(HOME_ENDPOINT),
        home.get("port").and_then(Value::as_u64).unwrap_or(51820)
    );
    let mut uapi = format!("set=1\nprivate_key={private_hex}\n");
    for key in ["jc", "jmin", "jmax", "s1", "s2", "h1", "h2", "h3", "h4"] {
        if let Some(value) = home.get(key) {
            if let Some(number) = value.as_u64().or_else(|| value.as_i64().map(|n| n as u64)) {
                uapi.push_str(key);
                uapi.push('=');
                uapi.push_str(&number.to_string());
                uapi.push('\n');
            }
        }
    }
    uapi.push_str(&format!(
        "public_key={public_hex}\nendpoint={endpoint}\nallowed_ip=0.0.0.0/0\npersistent_keepalive_interval=25\n"
    ));
    match std::os::unix::net::UnixStream::connect("/var/run/amneziawg/awg0.sock") {
        Ok(mut socket) => {
            use std::io::Write;
            if socket.write_all(uapi.as_bytes()).is_err() {
                return (false, "could not configure awg0".into());
            }
            let _ = std::process::Command::new("ip").args(["link", "set", "up", "dev", "awg0"]).status();
            (true, "awg0 is up".into())
        }
        Err(error) => (false, format!("amneziawg-go did not open its socket: {error}")),
    }
}

fn key_to_hex(text: &str) -> Option<String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD.decode(text.trim()).ok()?;
    if bytes.len() != 32 {
        return None;
    }
    Some(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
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
        "health_at": store["health_at"].as_i64().unwrap_or(0),
        "health_note": store["health_note"].as_str().unwrap_or(""),
        "health_interval": store["health_interval"].as_u64().unwrap_or(60),
        "dns_rows": store.get("dns_rows").cloned().unwrap_or(json!([])),
        "race_results": store.get("race_results").cloned().unwrap_or(json!([])),
        "iran_count": store["iran_count"].as_u64().unwrap_or(0),
        "iran_note": store["iran_note"].as_str().unwrap_or(""),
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
        for key in ["private_key", "key", "password", "preshared_key", "config"] {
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
    if let Some(config) = value.get("config").and_then(Value::as_str) {
        if !config.is_empty() && config.len() <= 65_536 && !config.contains('\0') {
            profile["config"] = json!(config);
        }
    }
    Some(profile)
}

fn probe_through_tunnel(url: &str) -> (Option<u16>, String, Option<u64>) {
    let started = std::time::Instant::now();
    let output = std::process::Command::new("curl")
        .args([
            "--interface",
            "wg-u60",
            "-m",
            "8",
            "-s",
            "-o",
            "/dev/null",
            "-w",
            "%{http_code}",
            url,
        ])
        .output();
    let ms = started.elapsed().as_millis() as u64;
    match output {
        Ok(output) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout);
            let code = text.trim().parse::<u16>().ok();
            (code, "via wg-u60".into(), Some(ms))
        }
        Ok(output) => (
            None,
            format!(
                "curl via wg-u60 failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ),
            Some(ms),
        ),
        Err(error) => (None, format!("curl is not available: {error}"), None),
    }
}

fn dig_at(server: &str, name: &str) -> Option<String> {
    let output = std::process::Command::new("nslookup")
        .args([name, server])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    text.split_whitespace()
        .find(|word| word.parse::<IpAddr>().is_ok() && *word != server)
        .map(str::to_string)
}

fn carrier_resolver() -> Option<String> {
    let text = std::fs::read_to_string("/tmp/resolv.conf.auto").ok()?;
    for line in text.lines() {
        let rest = line.trim().strip_prefix("nameserver")?;
        let address = rest.split_whitespace().next().unwrap_or("");
        if address.parse::<std::net::Ipv4Addr>().is_ok() {
            return Some(address.to_string());
        }
    }
    None
}

fn measure_profile(state: &AppState, profile: &Value) -> (Option<u64>, String) {
    let kind = profile.get("kind").and_then(Value::as_str).unwrap_or("");
    if matches!(kind, "vless" | "hysteria2") {
        let Some(config) = profile.get("config").and_then(Value::as_str) else {
            return (None, "profile has no outbound config to start".into());
        };
        return measure_xray(state, config);
    }
    let iface = if kind == "amneziawg" { "awg0" } else { "wg-u60" };
    let (code, note, ms) = probe_on_interface(
        iface,
        "https://connectivitycheck.gstatic.com/generate_204",
    );
    if code == Some(204) || code == Some(200) {
        (ms, note)
    } else {
        (None, note)
    }
}

fn measure_xray(state: &AppState, config: &str) -> (Option<u64>, String) {
    let previous = std::fs::read_to_string("/data/local/tmp/xray/profile.json")
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|value| value.get("source").and_then(Value::as_str).map(str::to_string));
    let body = json!({"config": config, "enabled": true}).to_string();
    let (code, value) = crate::xray::import(&state.xray, body.as_bytes());
    if code >= 400 {
        return (None, value["error"].as_str().unwrap_or("xray did not start").into());
    }
    std::thread::sleep(std::time::Duration::from_secs(1));
    let (http, note, ms) = probe_via_socks();
    if let Some(source) = previous {
        let restore = json!({"config": source, "enabled": true}).to_string();
        let _ = crate::xray::import(&state.xray, restore.as_bytes());
    }
    if http.is_some() {
        (ms, "xray fetch".into())
    } else {
        (None, note)
    }
}

fn probe_on_interface(iface: &str, url: &str) -> (Option<u16>, String, Option<u64>) {
    if iface == "wg-u60" {
        return probe_through_tunnel(url);
    }
    let started = std::time::Instant::now();
    let output = std::process::Command::new("curl")
        .args(["--interface", iface, "-m", "8", "-s", "-o", "/dev/null", "-w", "%{http_code}", url])
        .output();
    let ms = started.elapsed().as_millis() as u64;
    match output {
        Ok(output) if output.status.success() => {
            let code = String::from_utf8_lossy(&output.stdout).trim().parse().ok();
            (code, format!("via {iface}"), Some(ms))
        }
        Ok(_) => (None, format!("{iface} fetch failed"), Some(ms)),
        Err(error) => (None, format!("curl is not available: {error}"), None),
    }
}

fn probe_via_socks() -> (Option<u16>, String, Option<u64>) {
    let started = std::time::Instant::now();
    let output = std::process::Command::new("curl")
        .args([
            "--socks5-hostname",
            "127.0.0.1:10808",
            "-m",
            "12",
            "-s",
            "-o",
            "/dev/null",
            "-w",
            "%{http_code}",
            "https://connectivitycheck.gstatic.com/generate_204",
        ])
        .output();
    let ms = started.elapsed().as_millis() as u64;
    match output {
        Ok(output) if output.status.success() => {
            let code = String::from_utf8_lossy(&output.stdout).trim().parse().ok();
            (code, "fetch through xray".into(), Some(ms))
        }
        Ok(_) => (None, "xray fetch failed".into(), Some(ms)),
        Err(error) => (None, format!("curl is not available: {error}"), None),
    }
}

fn apply_sta(sta: &mut Value) {
    if !sta_tools() {
        sta["supported"] = json!(false);
        sta["note"] = json!("Not supported on this firmware");
        return;
    }
    let Some(iface) = station_iface() else {
        sta["supported"] = json!(false);
        sta["note"] = json!("Not supported on this firmware");
        return;
    };
    sta["supported"] = json!(true);
    sta["iface"] = json!(iface.clone());
    if !sta["enabled"].as_bool().unwrap_or(false) {
        stop_sta(sta);
        sta["note"] = json!("station radio is idle");
        return;
    }
    let ssid = sta["ssid"].as_str().unwrap_or("");
    let key = sta["key"].as_str().unwrap_or("");
    if ssid.is_empty()
        || key.is_empty()
        || ssid.contains(['\n', '"'])
        || key.contains(['\n', '"'])
    {
        sta["note"] = json!("the network name and key are required");
        return;
    }
    let conf = format!(
        "ctrl_interface=/data/local/tmp/openu60_wpa\nnetwork={{\nssid=\"{ssid}\"\npsk=\"{key}\"\n}}\n"
    );
    if write_private(STA_CONF, conf.as_bytes()).is_err() {
        sta["note"] = json!("could not store the station config");
        return;
    }
    stop_sta(sta);
    match std::process::Command::new("wpa_supplicant")
        .args(["-B", "-i", &iface, "-c", STA_CONF])
        .spawn()
    {
        Ok(child) => {
            sta["pid"] = json!(child.id());
            sta["note"] = json!("station is starting on the second radio");
        }
        Err(error) => {
            sta["note"] = json!(format!("wpa_supplicant did not start: {error}"));
        }
    }
}

fn stop_sta(sta: &Value) {
    if let Some(pid) = sta.get("pid").and_then(Value::as_u64) {
        let _ = std::process::Command::new("kill").arg(pid.to_string()).status();
    }
}

fn sta_tools() -> bool {
    let supplicant = std::process::Command::new("wpa_supplicant").arg("-v").output();
    let iw = std::process::Command::new("iw").arg("dev").output();
    supplicant.map(|output| output.status.success()).unwrap_or(false)
        && iw.map(|output| output.status.success()).unwrap_or(false)
}

fn station_iface() -> Option<String> {
    let output = std::process::Command::new("iw").arg("dev").output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let mut name: Option<String> = None;
    let mut managed = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Interface ") {
            name = rest.split_whitespace().next().map(str::to_string);
        } else if let Some(kind) = trimmed.strip_prefix("type ") {
            if kind.trim() == "managed" {
                if let Some(iface) = &name {
                    managed = Some(iface.clone());
                }
            }
        }
    }
    managed
}

pub fn iran_list_is_too_large(count: usize) -> bool {
    count > 4_000
}

fn install_direct_list(body: &str, count: usize) -> String {
    if iran_list_is_too_large(count) {
        return format!(
            "saved {count} names; not loaded into dnsmasq because the list is too large for this router"
        );
    }
    let domains: Vec<&str> = body.lines().map(str::trim).filter(|line| safe_name(line)).collect();
    if domains.is_empty() {
        return "saved the file; it has no domain names to route".into();
    }
    let created = std::process::Command::new("ipset")
        .args([
            "create",
            "openu60_iran",
            "hash:ip",
            "family",
            "inet",
            "maxelem",
            "65536",
            "-exist",
        ])
        .status();
    if created.map(|status| !status.success()).unwrap_or(true) {
        return format!("saved {count} names; ipset is not available so they are not direct-routed");
    }
    let mut conf = String::new();
    for domain in &domains {
        conf.push_str("ipset=/");
        conf.push_str(domain);
        conf.push_str("/openu60_iran\n");
    }
    if fs::write(IRAN_CONF, conf).is_err() {
        return "saved the list; could not write the dnsmasq snippet".into();
    }
    restore_iran_route();
    let restart = std::process::Command::new("/etc/init.d/dnsmasq")
        .arg("restart")
        .status();
    if restart.map(|status| !status.success()).unwrap_or(true) {
        let _ = fs::remove_file(IRAN_CONF);
        let _ = std::process::Command::new("/etc/init.d/dnsmasq")
            .arg("restart")
            .status();
        return "saved the list; dnsmasq rejected the direct-route snippet and it was removed".into();
    }
    format!("direct-routing {count} names")
}

pub fn restore_iran_route() {
    if !Path::new(IRAN_CONF).exists() {
        return;
    }
    let present = std::process::Command::new("iptables")
        .args([
            "-t",
            "mangle",
            "-C",
            "OPENU60_SPLIT",
            "-m",
            "set",
            "--match-set",
            "openu60_iran",
            "dst",
            "-j",
            "RETURN",
        ])
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    if !present {
        let _ = std::process::Command::new("iptables")
            .args([
                "-t",
                "mangle",
                "-I",
                "OPENU60_SPLIT",
                "1",
                "-m",
                "set",
                "--match-set",
                "openu60_iran",
                "dst",
                "-j",
                "RETURN",
            ])
            .status();
    }
}

fn safe_endpoint(endpoint: &str) -> bool {
    !endpoint.is_empty()
        && endpoint.len() < 200
        && endpoint
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
}

fn sample_signal(state: &AppState) {
    let (code, body) = crate::handlers::network_signal(state);
    if code != 200 {
        return;
    }
    let data = &body["data"];
    signal_record(json!({
        "unix": unix_now(),
        "rsrp": data.get("rsrp").cloned().unwrap_or(Value::Null),
        "rsrq": data.get("rsrq").cloned().unwrap_or(Value::Null),
        "sinr": data.get("sinr").cloned().unwrap_or(Value::Null),
        "band": data.get("band").and_then(Value::as_str).unwrap_or(""),
        "cell": data.get("cell").or_else(|| data.get("cell_id")).and_then(Value::as_str).unwrap_or(""),
    }));
}

pub fn sync_v6_guard() {
    let (dns, sources) = crate::wireguard::split_route_targets();
    let has_v6 = sources.iter().any(|item| item.contains(':'));
    let _ = dns;
    if leak_plan(has_v6, true) {
        for iface in ["wlan0", "wlan2"] {
            let present = std::process::Command::new("ip6tables")
                .args(["-C", "FORWARD", "-m", "physdev", "--physdev-in", iface, "-j", "REJECT"])
                .status()
                .map(|status| status.success())
                .unwrap_or(false);
            if !present {
                let _ = std::process::Command::new("ip6tables")
                    .args(["-I", "FORWARD", "1", "-m", "physdev", "--physdev-in", iface, "-j", "REJECT"])
                    .status();
            }
        }
    } else {
        for iface in ["wlan0", "wlan2"] {
            let _ = std::process::Command::new("ip6tables")
                .args(["-D", "FORWARD", "-m", "physdev", "--physdev-in", iface, "-j", "REJECT"])
                .status();
        }
    }
}

pub fn sync_device_rules() -> Result<(), String> {
    let _ = std::process::Command::new("iptables")
        .args(["-t", "mangle", "-F", "OPENU60_DEV"])
        .status();
    let _ = std::process::Command::new("iptables")
        .args(["-t", "mangle", "-N", "OPENU60_DEV"])
        .status();
    let store = load();
    let rules = store.get("devices").and_then(Value::as_array).cloned().unwrap_or_default();
    for rule in rules {
        let Some(mac) = rule.get("mac").and_then(Value::as_str) else { continue };
        let mode = rule.get("mode").and_then(Value::as_str).unwrap_or("direct");
        let target = match mode {
            "blocked" => "DROP",
            "tunnel" => "MARK",
            _ => "RETURN",
        };
        let mut args = vec![
            "-t".into(),
            "mangle".into(),
            "-A".into(),
            "OPENU60_DEV".into(),
            "-m".into(),
            "mac".into(),
            "--mac-source".into(),
            mac.into(),
            "-j".into(),
            target.into(),
        ];
        if target == "MARK" {
            args.extend(["--set-mark".into(), "0x60".into()]);
        }
        let _ = std::process::Command::new("iptables")
            .args(args.iter().map(String::as_str))
            .status();
    }
    let listed = std::process::Command::new("iptables")
        .args(["-t", "mangle", "-C", "PREROUTING", "-j", "OPENU60_DEV"])
        .status();
    if listed.map(|s| !s.success()).unwrap_or(true) {
        let _ = std::process::Command::new("iptables")
            .args(["-t", "mangle", "-I", "PREROUTING", "1", "-j", "OPENU60_DEV"])
            .status();
    }
    Ok(())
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
    fn the_default_domain_list_is_not_pushed_into_dnsmasq() {
        assert!(iran_list_is_too_large(127_068));
        assert!(!iran_list_is_too_large(10));
    }

    #[test]
    fn outbound_config_is_stored_and_hidden() {
        let profile = clean_profile(&json!({
            "id": "a",
            "kind": "vless",
            "config": "vless://example"
        }))
        .unwrap();
        assert_eq!(profile["config"], "vless://example");
        let shown = strip_secrets(&profile);
        assert!(shown.get("config").is_none());
        assert_eq!(shown["has_config"], true);
    }

    #[test]
    fn secrets_are_stripped_from_the_public_view() {
        let shown = strip_secrets(&json!({"private_key": "secret-value", "endpoint": HOME_ENDPOINT}));
        assert!(shown.get("private_key").is_none());
        assert_eq!(shown["has_private_key"], true);
        assert_eq!(shown["endpoint"], HOME_ENDPOINT);
    }
}
