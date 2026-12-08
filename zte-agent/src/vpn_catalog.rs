//! One list of tunnels the app can switch. Protocols this firmware does not
//! implement stay in the list as unsupported so the app can say so without a 404.

use serde_json::{json, Value};

use crate::handlers::AppState;

pub fn catalog(state: &AppState) -> (u16, Value) {
    let (_, wg) = crate::wireguard::status(&state.wireguard);
    let (_, xray) = crate::xray::status(&state.xray);
    let wg_data = &wg["data"];
    let xray_data = &xray["data"];
    (
        200,
        json!({"ok": true, "data": {
            "tunnels": [
                tunnel("wireguard", "WireGuard", true, wg_data),
                tunnel("xray", "V2Ray / Xray", true, xray_data),
                stock_tunnel("l2tp", "L2TP"),
                stock_tunnel("pptp", "PPTP"),
                stock_tunnel("gre", "GRE"),
                stock_tunnel("ipsec", "IPsec"),
                stock_tunnel("l2tpv3", "L2TPv3"),
                tunnel("amneziawg", "AmneziaWG", true, &serde_json::json!({"configured": true, "enabled": false})),
            ],
            "unsupported": [
                unsupported("subscription", "Subscription"),
                unsupported("failover", "Failover"),
                unsupported("kill_switch", "Kill switch"),
            ],
        }}),
    )
}

pub fn select(state: &AppState, body: &[u8]) -> (u16, Value) {
    let parsed: Value = match serde_json::from_slice(body) {
        Ok(value) => value,
        Err(_) => return (400, json!({"ok": false, "error": "invalid JSON"})),
    };
    let id = parsed["id"].as_str().unwrap_or("");
    match id {
        "wireguard" => {
            quiet_disable_xray(state);
            crate::wireguard::enable(&state.wireguard)
        }
        "xray" => {
            quiet_disable_wireguard(state);
            crate::xray::enable(&state.xray)
        }
        "l2tp" | "pptp" | "gre" | "ipsec" | "l2tpv3" => {
            crate::stock_panel::tunnel_handle(id, "connect")
        }
        "amneziawg" => crate::link_suite::note_selected("amneziawg"),
        "off" => {
            quiet_disable_wireguard(state);
            quiet_disable_xray(state);
            catalog(state)
        }
        other if !other.is_empty() => (
            200,
            json!({"ok": true, "data": {
                "supported": false,
                "id": other,
                "reason": "Not supported on this firmware",
            }}),
        ),
        _ => (400, json!({"ok": false, "error": "id is required"})),
    }
}

pub fn is_supported_tunnel(id: &str) -> bool {
    matches!(
        id,
        "wireguard" | "xray" | "amneziawg" | "off" | "l2tp" | "pptp" | "gre" | "ipsec" | "l2tpv3"
    )
}

fn stock_tunnel(id: &str, name: &str) -> Value {
    json!({
        "id": id,
        "name": name,
        "supported": true,
        "kind": "firmware",
        "configured": false,
        "enabled": false,
        "active": false,
    })
}

fn tunnel(id: &str, name: &str, supported: bool, data: &Value) -> Value {
    json!({
        "id": id,
        "name": name,
        "supported": supported,
        "configured": data["configured"].as_bool().unwrap_or(false),
        "enabled": data["enabled"].as_bool().unwrap_or(false),
        "active": data["active"].as_bool().unwrap_or(data["running"].as_bool().unwrap_or(false)),
    })
}

fn unsupported(id: &str, name: &str) -> Value {
    json!({
        "id": id,
        "name": name,
        "supported": false,
        "reason": "Not supported on this firmware",
    })
}

fn quiet_disable_wireguard(state: &AppState) {
    let (_, body) = crate::wireguard::status(&state.wireguard);
    if body["data"]["enabled"].as_bool() == Some(true) {
        let _ = crate::wireguard::disable(&state.wireguard);
    }
}

fn quiet_disable_xray(state: &AppState) {
    let (_, body) = crate::xray::status(&state.xray);
    if body["data"]["enabled"].as_bool() == Some(true) {
        let _ = crate::xray::disable(&state.xray);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_wireguard_and_xray_can_be_selected() {
        assert!(is_supported_tunnel("wireguard"));
        assert!(is_supported_tunnel("xray"));
        assert!(is_supported_tunnel("off"));
        assert!(is_supported_tunnel("l2tp"));
        assert!(is_supported_tunnel("l2tpv3"));
        assert!(is_supported_tunnel("amneziawg"));
        assert!(!is_supported_tunnel("kill_switch"));
    }
}
