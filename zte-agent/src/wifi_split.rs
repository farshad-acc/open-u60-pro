//! Two SSIDs on the one `br-lan`. Main radios (`wlan0`/`wlan2`) and other LAN
//! ports are marked into routing table 100, where the WireGuard routes live.
//! Guest radios (`wlan1`/`wlan3`) stay unmarked and use the main table, so
//! they go out the carrier. A separate 192.168.1.0/24 is not used: that block
//! sits inside this profile's AllowedIPs. Backhaul uses the guest ifnames, so
//! it is left disabled while the guest SSID is on. Guest radios share `br-lan`
//! with the VPN radios, so they are removed from the mark list instead of
//! failing the split. If the tunnel is not up yet, the saved split stays and
//! the marks are installed when the tunnel comes up.

use std::os::unix::fs::OpenOptionsExt;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::handlers::AppState;
use crate::ubus;
use crate::wifi;

const SPLIT_PATH: &str = "/data/local/tmp/wifi_split.json";
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// Saved split is on, but the marks wait until the tunnel is up.
static PENDING: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Serialize, Deserialize)]
struct SplitConfig {
    enabled: bool,
    vpn_ssid: String,
    vpn_key: String,
    /// `both`, `2g`, or `5g`. One name on the chosen radios.
    #[serde(default = "both_bands")]
    vpn_band: String,
    direct_ssid: String,
    direct_key: String,
    #[serde(default = "both_bands")]
    direct_band: String,
}

fn both_bands() -> String {
    "both".into()
}

fn normalize_band(band: &str) -> &'static str {
    match band {
        "2g" | "5g" => {
            if band == "2g" {
                "2g"
            } else {
                "5g"
            }
        }
        _ => "both",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_choice_disables_only_the_other_radio() {
        assert_eq!(band_disabled("2g"), ("0", "1"));
        assert_eq!(band_disabled("5g"), ("1", "0"));
        assert_eq!(band_disabled("both"), ("0", "0"));
        assert_eq!(normalize_band("nope"), "both");
    }

    #[test]
    fn guest_radios_on_br_lan_stay_off_the_vpn_mark() {
        let ports = ["wlan0", "wlan1", "wlan2", "wlan3", "rndis0"]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>();
        let guests = vec!["wlan1".to_string(), "wlan3".to_string()];
        let main = vec!["wlan0".to_string(), "wlan2".to_string()];
        let chosen = choose_vpn_ifnames(&main, &ports, &guests, &[]).unwrap();
        assert_eq!(
            chosen,
            vec![
                "wlan0".to_string(),
                "wlan2".to_string(),
                "rndis0".to_string()
            ]
        );
    }

    #[test]
    fn a_guest_bridge_is_left_unmarked() {
        let chosen = choose_vpn_ifnames(
            &["wlan0".into()],
            &["wlan0".into(), "wlan2".into(), "rndis0".into()],
            &["wlan1".into()],
            &["wlan-guest".into(), "rndis0".into()],
        )
        .unwrap();
        assert_eq!(chosen, vec!["wlan0".to_string(), "wlan2".to_string()]);
    }
}

pub fn band_disabled(band: &str) -> (&'static str, &'static str) {
    match band {
        "2g" => ("0", "1"),
        "5g" => ("1", "0"),
        _ => ("0", "0"),
    }
}

impl Default for SplitConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            vpn_ssid: "_-Farshad-_".into(),
            vpn_key: String::new(),
            vpn_band: both_bands(),
            direct_ssid: "-Farshad-".into(),
            direct_key: String::new(),
            direct_band: both_bands(),
        }
    }
}

pub fn tunnel_table() -> Option<&'static str> {
    ACTIVE.load(Ordering::SeqCst).then_some("100")
}

/// Re-install marks and the guest DNS redirect after a WAN change. Does not
/// touch SSIDs and does not call back into WireGuard.
pub fn refresh() {
    if !ACTIVE.load(Ordering::SeqCst) && !PENDING.load(Ordering::SeqCst) {
        return;
    }
    if let Err(error) = install_rules() {
        eprintln!("[wifi-split] refresh after WAN failed: {error}");
        return;
    }
    ACTIVE.store(true, Ordering::SeqCst);
    PENDING.store(false, Ordering::SeqCst);
}

pub fn status(_state: &AppState) -> (u16, Value) {
    let config = load();
    (
        200,
        json!({"ok": true, "data": {
            "enabled": config.enabled && (ACTIVE.load(Ordering::SeqCst) || PENDING.load(Ordering::SeqCst)),
            "configured": config.enabled,
            "vpn_ssid": config.vpn_ssid,
            "vpn_band": normalize_band(&config.vpn_band),
            "direct_ssid": config.direct_ssid,
            "direct_band": normalize_band(&config.direct_band),
            "mode": if ACTIVE.load(Ordering::SeqCst) {
                "fwmark"
            } else if PENDING.load(Ordering::SeqCst) {
                "waiting"
            } else {
                "off"
            },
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
    if let Some(value) = parsed["vpn_band"].as_str() {
        next.vpn_band = normalize_band(value).to_string();
    }
    if let Some(value) = parsed["direct_band"].as_str() {
        next.direct_band = normalize_band(value).to_string();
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
    PENDING.store(false, Ordering::SeqCst);
    if !config.enabled {
        clear_rules();
        let _ = ubus::uci_set_no_commit("wireless.main_2g.disabled", "0");
        let _ = ubus::uci_set_no_commit("wireless.main_5g.disabled", "0");
        let _ = ubus::uci_commit("wireless");
        let off = json!({"guest_disabled": "1"});
        let _ = wifi::guest_set(state, off.to_string().as_bytes());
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
    // Backhaul is the same wlan1/wlan3. Leave it down so both are never up.
    let _ = ubus::uci_set_no_commit("wireless.backhaul_2g.disabled", "1");
    let _ = ubus::uci_set_no_commit("wireless.backhaul_5g.disabled", "1");
    let _ = ubus::uci_commit("wireless");
    let (guest_2g, guest_5g) = band_disabled(&config.direct_band);
    guest.insert("guest_disabled_2g".into(), json!(guest_2g));
    guest.insert("guest_disabled_5g".into(), json!(guest_5g));
    guest.insert("guest_isolate".into(), json!("0"));
    guest.insert("guest_active_time".into(), json!("0"));
    let (vpn_2g, vpn_5g) = band_disabled(&config.vpn_band);
    let _ = ubus::uci_set_no_commit("wireless.main_2g.disabled", vpn_2g);
    let _ = ubus::uci_set_no_commit("wireless.main_5g.disabled", vpn_5g);
    let _ = ubus::uci_commit("wireless");
    let (status, body) = wifi::guest_set(state, &serde_json::to_vec(&guest).unwrap_or_default());
    if status >= 400 {
        return Err(body["error"]
            .as_str()
            .unwrap_or("could not set the direct SSID")
            .into());
    }
    install_rules()?;
    ACTIVE.store(true, Ordering::SeqCst);
    if let Err(error) = state.wireguard.reapply() {
        // The saved split stays. Marks wait until the tunnel is up; refresh()
        // installs them. Leaving them in place now would send LAN traffic
        // into an empty table 100.
        clear_rules();
        ACTIVE.store(false, Ordering::SeqCst);
        PENDING.store(true, Ordering::SeqCst);
        eprintln!("[wifi-split] tunnel is not up yet; split stays configured: {error}");
    }
    Ok(())
}

pub fn boot(state: &AppState) {
    let config = load();
    if !config.enabled {
        ACTIVE.store(false, Ordering::SeqCst);
        PENDING.store(false, Ordering::SeqCst);
        return;
    }
    if let Err(error) = apply(state, &config) {
        ACTIVE.store(false, Ordering::SeqCst);
        PENDING.store(false, Ordering::SeqCst);
        clear_rules();
        eprintln!("[wifi-split] left a single network after boot: {error}");
    }
}

fn uci_iface(section: &str, fallback: &str) -> String {
    ubus::uci_get(&format!("wireless.{section}.ifname"))
        .ok()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

fn guest_ifnames() -> Vec<String> {
    unique(vec![
        uci_iface("guest_2g", "wlan1"),
        uci_iface("guest_5g", "wlan3"),
    ])
}

fn bridge_ports(bridge: &str) -> Vec<String> {
    let mut names = Vec::new();
    let Ok(entries) = std::fs::read_dir(format!("/sys/class/net/{bridge}/brif")) else {
        return names;
    };
    for entry in entries.flatten() {
        if let Some(name) = entry.file_name().to_str() {
            names.push(name.to_string());
        }
    }
    names
}

fn guest_bridge_ports() -> Vec<String> {
    let mut names = Vec::new();
    let Ok(entries) = std::fs::read_dir("/sys/class/net") else {
        return names;
    };
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else {
            continue;
        };
        // br-lan carries both SSIDs. Only a bridge that is just for guests
        // is excluded as a whole.
        if name == "br-lan" || !name.contains("guest") {
            continue;
        }
        names.extend(bridge_ports(name));
    }
    names
}

fn vpn_ifnames(guests: &[String]) -> Result<Vec<String>, String> {
    let main = vec![uci_iface("main_2g", "wlan0"), uci_iface("main_5g", "wlan2")];
    let mut lan = bridge_ports("br-lan");
    if lan.is_empty() {
        for extra in ["rndis0", "usb0", "ecm0"] {
            if std::path::Path::new(&format!("/sys/class/net/{extra}")).exists() {
                lan.push(extra.to_string());
            }
        }
    }
    choose_vpn_ifnames(&main, &lan, guests, &guest_bridge_ports())
}

/// Main radios and other LAN ports, minus guest radios and guest-bridge ports.
fn choose_vpn_ifnames(
    main: &[String],
    lan_ports: &[String],
    guests: &[String],
    guest_bridge: &[String],
) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    names.extend(main.iter().cloned());
    names.extend(lan_ports.iter().cloned());
    let names: Vec<String> = unique(names)
        .into_iter()
        .filter(|name| !guests.iter().any(|guest| guest == name))
        .filter(|name| !guest_bridge.iter().any(|guest| guest == name))
        .collect();
    if names.is_empty() {
        return Err("no main Wi-Fi interface to mark".into());
    }
    Ok(names)
}

fn unique(names: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for name in names {
        if !name.is_empty() && !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

fn install_rules() -> Result<(), String> {
    let guests = guest_ifnames();
    let vpn = vpn_ifnames(&guests)?;
    clear_rules();
    let _ = run("iptables", &["-t", "mangle", "-N", "OPENU60_SPLIT"]);
    run("iptables", &["-t", "mangle", "-F", "OPENU60_SPLIT"])?;
    for iface in &vpn {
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
    ensure_jump("mangle", "OPENU60_SPLIT")?;
    run(
        "ip",
        &[
            "rule", "add", "fwmark", "0x60", "lookup", "100", "pref", "100",
        ],
    )?;
    install_tunnel_policy_rules();
    install_guest_dns(&guests);
    crate::wireguard::hold_lan_ipv6("split");
    crate::link_suite::sync_v6_guard();
    crate::link_suite::restore_iran_route();
    Ok(())
}

const POLICY_STATE: &str = "/data/local/tmp/openu60_split_policy.json";

fn install_tunnel_policy_rules() {
    let (dns, sources) = crate::wireguard::split_route_targets();
    for address in dns.iter().chain(sources.iter()) {
        let kind = if dns.iter().any(|item| item == address) {
            "to"
        } else {
            "from"
        };
        let pref = if kind == "to" { "99" } else { "98" };
        let _ = run(
            "ip",
            &["rule", "del", kind, address, "lookup", "100", "pref", pref],
        );
        let _ = run(
            "ip",
            &["rule", "add", kind, address, "lookup", "100", "pref", pref],
        );
    }
    let _ = std::fs::write(
        POLICY_STATE,
        serde_json::json!({"to": dns, "from": sources}).to_string(),
    );
}

fn clear_policy_rules() {
    let text = std::fs::read_to_string(POLICY_STATE).unwrap_or_default();
    let value: Value = serde_json::from_str(&text).unwrap_or(serde_json::json!({}));
    for (kind, pref) in [("to", "99"), ("from", "98")] {
        if let Some(list) = value.get(kind).and_then(Value::as_array) {
            for item in list {
                if let Some(address) = item.as_str() {
                    let _ = run(
                        "ip",
                        &["rule", "del", kind, address, "lookup", "100", "pref", pref],
                    );
                }
            }
        }
    }
    let _ = std::fs::remove_file(POLICY_STATE);
}

fn ensure_jump(table: &str, chain: &str) -> Result<(), String> {
    if run("iptables", &["-t", table, "-C", "PREROUTING", "-j", chain]).is_err() {
        run(
            "iptables",
            &["-t", table, "-I", "PREROUTING", "1", "-j", chain],
        )?;
    }
    Ok(())
}

fn install_guest_dns(guests: &[String]) {
    let Some(dns) = carrier_dns() else {
        return;
    };
    let _ = run("iptables", &["-t", "nat", "-N", "OPENU60_SPLIT_DNS"]);
    let _ = run("iptables", &["-t", "nat", "-F", "OPENU60_SPLIT_DNS"]);
    for iface in guests {
        for proto in ["udp", "tcp"] {
            let _ = run(
                "iptables",
                &[
                    "-t",
                    "nat",
                    "-A",
                    "OPENU60_SPLIT_DNS",
                    "-m",
                    "physdev",
                    "--physdev-in",
                    iface,
                    "-p",
                    proto,
                    "--dport",
                    "53",
                    "-j",
                    "DNAT",
                    "--to-destination",
                    &dns,
                ],
            );
        }
    }
    let _ = ensure_jump("nat", "OPENU60_SPLIT_DNS");
}

fn carrier_dns() -> Option<String> {
    if let Ok(text) = std::fs::read_to_string("/data/local/tmp/wireguard_runtime.json") {
        if let Ok(value) = serde_json::from_str::<Value>(&text) {
            if let Some(address) =
                value
                    .get("carrier_dns")
                    .and_then(Value::as_array)
                    .and_then(|list| {
                        list.iter().find_map(|item| {
                            item.as_str()
                                .filter(|text| text.parse::<std::net::Ipv4Addr>().is_ok())
                                .map(str::to_string)
                        })
                    })
            {
                return Some(address);
            }
        }
    }
    for path in [
        "/tmp/resolv.conf.auto",
        "/tmp/resolv.conf.d/resolv.conf.auto",
        "/etc/resolv.conf",
    ] {
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        for line in text.lines() {
            let Some(rest) = line.trim().strip_prefix("nameserver") else {
                continue;
            };
            let address = rest.split_whitespace().next().unwrap_or("");
            if address.parse::<std::net::Ipv4Addr>().is_ok() {
                return Some(address.to_string());
            }
        }
    }
    None
}

fn clear_rules() {
    clear_policy_rules();
    crate::wireguard::release_lan_ipv6("split");
    let _ = run(
        "iptables",
        &["-t", "mangle", "-D", "PREROUTING", "-j", "OPENU60_SPLIT"],
    );
    let _ = run("iptables", &["-t", "mangle", "-F", "OPENU60_SPLIT"]);
    let _ = run("iptables", &["-t", "mangle", "-X", "OPENU60_SPLIT"]);
    let _ = run(
        "iptables",
        &["-t", "nat", "-D", "PREROUTING", "-j", "OPENU60_SPLIT_DNS"],
    );
    let _ = run("iptables", &["-t", "nat", "-F", "OPENU60_SPLIT_DNS"]);
    let _ = run("iptables", &["-t", "nat", "-X", "OPENU60_SPLIT_DNS"]);
    // Rules from the first split attempt, plus the current mark.
    let _ = run(
        "ip",
        &[
            "rule", "del", "fwmark", "0x60", "lookup", "main", "pref", "50",
        ],
    );
    let _ = run(
        "ip",
        &[
            "rule", "del", "fwmark", "0x60", "lookup", "100", "pref", "100",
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
        "main_2g_disabled": map.get("wireless.main_2g.disabled").cloned().unwrap_or_default(),
        "main_5g_disabled": map.get("wireless.main_5g.disabled").cloned().unwrap_or_default(),
        "key_2g": map.get("wireless.main_2g.key").cloned().unwrap_or_default(),
        "key_5g": map.get("wireless.main_5g.key").cloned().unwrap_or_default(),
        "guest_ssid": map.get("wireless.guest_2g.ssid").cloned().unwrap_or_default(),
        "guest_key": map.get("wireless.guest_2g.key").cloned().unwrap_or_default(),
        "guest_disabled": map.get("wireless.guest_2g.disabled").cloned().unwrap_or_else(|| "1".into()),
        "guest_isolate": map.get("wireless.guest_2g.isolate").cloned().unwrap_or_default(),
        "guest_active_time": map.get("wireless.guest_2g.guest_active_time").cloned().unwrap_or_default(),
        "backhaul_2g_disabled": map.get("wireless.backhaul_2g.disabled").cloned().unwrap_or_else(|| "1".into()),
        "backhaul_5g_disabled": map.get("wireless.backhaul_5g.disabled").cloned().unwrap_or_else(|| "1".into()),
    })
}

fn restore_ssids(state: &AppState, snapshot: &Value) {
    let _ = wifi::wifi_set(state, snapshot.to_string().as_bytes());
    let _ = ubus::uci_set_no_commit(
        "wireless.main_2g.disabled",
        snapshot["main_2g_disabled"].as_str().unwrap_or("0"),
    );
    let _ = ubus::uci_set_no_commit(
        "wireless.main_5g.disabled",
        snapshot["main_5g_disabled"].as_str().unwrap_or("0"),
    );
    let guest = json!({
        "guest_ssid": snapshot["guest_ssid"],
        "guest_key": snapshot["guest_key"],
        "guest_disabled": snapshot["guest_disabled"],
        "guest_isolate": snapshot["guest_isolate"],
        "guest_active_time": snapshot["guest_active_time"],
    });
    let _ = wifi::guest_set(state, guest.to_string().as_bytes());
    let _ = ubus::uci_set_no_commit(
        "wireless.backhaul_2g.disabled",
        snapshot["backhaul_2g_disabled"].as_str().unwrap_or("1"),
    );
    let _ = ubus::uci_set_no_commit(
        "wireless.backhaul_5g.disabled",
        snapshot["backhaul_5g_disabled"].as_str().unwrap_or("1"),
    );
    let _ = ubus::uci_commit("wireless");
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
    let bytes = serde_json::to_vec(config).unwrap_or_default();
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(SPLIT_PATH)
        .map_err(|error| format!("save split Wi-Fi: {error}"))?;
    std::io::Write::write_all(&mut file, &bytes)
        .map_err(|error| format!("save split Wi-Fi: {error}"))
}
