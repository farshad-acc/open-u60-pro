//! Two SSIDs: the main network follows the VPN, the guest network stays on
//! the carrier. Guest radios on this firmware share `br-lan`, so clients are
//! separated with a packet mark instead of a second bridge. If that cannot
//! be installed, the previous SSIDs are restored and the LAN is left alone.

use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::handlers::AppState;
use crate::ubus;
use crate::wifi;

const SPLIT_PATH: &str = "/data/local/tmp/wifi_split.json";
static ACTIVE: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Serialize, Deserialize)]
struct SplitConfig {
    enabled: bool,
    vpn_ssid: String,
    vpn_key: String,
    direct_ssid: String,
    direct_key: String,
}

impl Default for SplitConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            vpn_ssid: "_-Farshad-_".into(),
            vpn_key: String::new(),
            direct_ssid: "-Farshad-".into(),
            direct_key: String::new(),
        }
    }
}

pub fn tunnel_table() -> Option<&'static str> {
    ACTIVE.load(Ordering::SeqCst).then_some("100")
}

pub fn status(_state: &AppState) -> (u16, Value) {
    let config = load();
    (
        200,
        json!({"ok": true, "data": {
            "enabled": config.enabled && ACTIVE.load(Ordering::SeqCst),
            "configured": config.enabled,
            "vpn_ssid": config.vpn_ssid,
            "direct_ssid": config.direct_ssid,
            "mode": if ACTIVE.load(Ordering::SeqCst) { "fwmark" } else { "off" },
            "vpn_subnet": "192.168.0.0/24",
            "note": "Main SSID uses the VPN. Guest SSID stays on the carrier. Passwords are not returned.",
        }}),
    )
}

pub fn update(state: &AppState, body: &[u8]) -> (u16, Value) {
    let parsed: Value = match serde_json::from_slice(body) {
        Ok(value) => value,
        Err(_) => return (400, json!({"ok": false, "error": "invalid JSON"})),
    };
    let mut next = load();
    if let Some(value) = parsed["enabled"].as_bool() {
        next.enabled = value;
    }
    if let Some(value) = parsed["vpn_ssid"].as_str() {
        next.vpn_ssid = value.trim().to_string();
    }
    if let Some(value) = parsed["vpn_key"].as_str() {
        next.vpn_key = value.to_string();
    }
    if let Some(value) = parsed["direct_ssid"].as_str() {
        next.direct_ssid = value.trim().to_string();
    }
    if let Some(value) = parsed["direct_key"].as_str() {
        next.direct_key = value.to_string();
    }
    if next.vpn_ssid.is_empty() || next.direct_ssid.is_empty() {
        return (
            400,
            json!({"ok": false, "error": "both network names are required"}),
        );
    }
    let snapshot = snapshot_ssids();
    if let Err(error) = apply(state, &next) {
        restore_ssids(state, &snapshot);
        clear_rules();
        ACTIVE.store(false, Ordering::SeqCst);
        let _ = state.wireguard.reapply();
        return (
            503,
            json!({"ok": false, "error": format!("{error}. Previous Wi-Fi was restored.")}),
        );
    }
    if let Err(error) = save(&next) {
        restore_ssids(state, &snapshot);
        clear_rules();
        ACTIVE.store(false, Ordering::SeqCst);
        let _ = state.wireguard.reapply();
        return (503, json!({"ok": false, "error": error}));
    }
    status(state)
}

fn apply(state: &AppState, config: &SplitConfig) -> Result<(), String> {
    clear_rules();
    ACTIVE.store(false, Ordering::SeqCst);
    if !config.enabled {
        let _ = state.wireguard.reapply();
        return Ok(());
    }
    let mut main = serde_json::Map::new();
    main.insert("ssid_2g".into(), json!(config.vpn_ssid));
    main.insert("ssid_5g".into(), json!(config.vpn_ssid));
    if !config.vpn_key.is_empty() {
        main.insert("key_2g".into(), json!(config.vpn_key));
        main.insert("key_5g".into(), json!(config.vpn_key));
    }
    let (status, body) = wifi::wifi_set(state, &serde_json::to_vec(&main).unwrap_or_default());
    if status >= 400 {
        return Err(body["error"]
            .as_str()
            .unwrap_or("could not set the VPN SSID")
            .into());
    }
    let mut guest = serde_json::Map::new();
    guest.insert("guest_ssid".into(), json!(config.direct_ssid));
    if !config.direct_key.is_empty() {
        guest.insert("guest_key".into(), json!(config.direct_key));
    }
    guest.insert("guest_disabled".into(), json!("0"));
    guest.insert("guest_isolate".into(), json!("0"));
    guest.insert("guest_active_time".into(), json!("0"));
    let (status, body) = wifi::guest_set(state, &serde_json::to_vec(&guest).unwrap_or_default());
    if status >= 400 {
        return Err(body["error"]
            .as_str()
            .unwrap_or("could not set the direct SSID")
            .into());
    }
    let ifnames = guest_ifnames()?;
    if ifnames.is_empty() {
        return Err("guest radios are not up, so the two networks cannot be separated".into());
    }
    install_rules(&ifnames)?;
    ACTIVE.store(true, Ordering::SeqCst);
    state
        .wireguard
        .reapply()
        .map_err(|error| format!("VPN routes were not moved: {error}"))?;
    Ok(())
}

pub fn boot(state: &AppState) {
    let config = load();
    if !config.enabled {
        ACTIVE.store(false, Ordering::SeqCst);
        return;
    }
    if let Err(error) = apply(state, &config) {
        ACTIVE.store(false, Ordering::SeqCst);
        clear_rules();
        eprintln!("[wifi-split] left a single network after boot: {error}");
    }
}

fn guest_ifnames() -> Result<Vec<String>, String> {
    let show = ubus::uci_show("wireless")?;
    let mut names = Vec::new();
    for key in ["guest_2g.ifname", "guest_5g.ifname"] {
        if let Some((_, value)) = show.lines().find_map(|line| {
            let (left, right) = line.split_once('=')?;
            (left == format!("wireless.{key}"))
                .then(|| (left, right.trim_matches('\'').to_string()))
        }) {
            if !value.is_empty() && !names.contains(&value) {
                names.push(value);
            }
        }
    }
    Ok(names)
}

fn install_rules(ifnames: &[String]) -> Result<(), String> {
    let _ = run("iptables", &["-t", "mangle", "-N", "OPENU60_SPLIT"]);
    run("iptables", &["-t", "mangle", "-F", "OPENU60_SPLIT"])?;
    for iface in ifnames {
        run(
            "iptables",
            &[
                "-t",
                "mangle",
                "-A",
                "OPENU60_SPLIT",
                "-m",
                "physdev",
                "--physdev-in",
                iface,
                "-j",
                "MARK",
                "--set-mark",
                "0x60",
            ],
        )?;
    }
    if run(
        "iptables",
        &["-t", "mangle", "-C", "PREROUTING", "-j", "OPENU60_SPLIT"],
    )
    .is_err()
    {
        run(
            "iptables",
            &[
                "-t",
                "mangle",
                "-I",
                "PREROUTING",
                "1",
                "-j",
                "OPENU60_SPLIT",
            ],
        )?;
    }
    let _ = run(
        "ip",
        &[
            "rule", "del", "fwmark", "0x60", "lookup", "main", "pref", "50",
        ],
    );
    let _ = run(
        "ip",
        &[
            "rule",
            "del",
            "from",
            "192.168.0.0/24",
            "lookup",
            "100",
            "pref",
            "100",
        ],
    );
    run(
        "ip",
        &[
            "rule", "add", "fwmark", "0x60", "lookup", "main", "pref", "50",
        ],
    )?;
    run(
        "ip",
        &[
            "rule",
            "add",
            "from",
            "192.168.0.0/24",
            "lookup",
            "100",
            "pref",
            "100",
        ],
    )?;
    Ok(())
}

fn clear_rules() {
    let _ = run(
        "iptables",
        &["-t", "mangle", "-D", "PREROUTING", "-j", "OPENU60_SPLIT"],
    );
    let _ = run("iptables", &["-t", "mangle", "-F", "OPENU60_SPLIT"]);
    let _ = run("iptables", &["-t", "mangle", "-X", "OPENU60_SPLIT"]);
    let _ = run(
        "ip",
        &[
            "rule", "del", "fwmark", "0x60", "lookup", "main", "pref", "50",
        ],
    );
    let _ = run(
        "ip",
        &[
            "rule",
            "del",
            "from",
            "192.168.0.0/24",
            "lookup",
            "100",
            "pref",
            "100",
        ],
    );
}

fn run(program: &str, args: &[&str]) -> Result<(), String> {
    let output = std::process::Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("run {program}: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{program}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

fn snapshot_ssids() -> Value {
    let show = ubus::uci_show("wireless").unwrap_or_default();
    let map = ubus::uci_show_map(&show);
    json!({
        "ssid_2g": map.get("wireless.main_2g.ssid").cloned().unwrap_or_default(),
        "ssid_5g": map.get("wireless.main_5g.ssid").cloned().unwrap_or_default(),
        "key_2g": map.get("wireless.main_2g.key").cloned().unwrap_or_default(),
        "key_5g": map.get("wireless.main_5g.key").cloned().unwrap_or_default(),
        "guest_ssid": map.get("wireless.guest_2g.ssid").cloned().unwrap_or_default(),
        "guest_key": map.get("wireless.guest_2g.key").cloned().unwrap_or_default(),
        "guest_disabled": map.get("wireless.guest_2g.disabled").cloned().unwrap_or_else(|| "1".into()),
        "guest_isolate": map.get("wireless.guest_2g.isolate").cloned().unwrap_or_default(),
        "guest_active_time": map.get("wireless.guest_2g.guest_active_time").cloned().unwrap_or_default(),
    })
}

fn restore_ssids(state: &AppState, snapshot: &Value) {
    let _ = wifi::wifi_set(state, snapshot.to_string().as_bytes());
    let guest = json!({
        "guest_ssid": snapshot["guest_ssid"],
        "guest_key": snapshot["guest_key"],
        "guest_disabled": snapshot["guest_disabled"],
        "guest_isolate": snapshot["guest_isolate"],
        "guest_active_time": snapshot["guest_active_time"],
    });
    let _ = wifi::guest_set(state, guest.to_string().as_bytes());
}

fn load() -> SplitConfig {
    std::fs::read_to_string(SPLIT_PATH)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save(config: &SplitConfig) -> Result<(), String> {
    if let Some(parent) = std::path::Path::new(SPLIT_PATH).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(SPLIT_PATH, serde_json::to_vec(config).unwrap_or_default())
        .map_err(|error| format!("save split Wi-Fi: {error}"))
}
