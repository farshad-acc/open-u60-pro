//! Stock :80 panel features wrapped as agent routes. Bodies are allowlisted.
//! Password fields are forwarded to ubus and removed from every response.
//! Nothing here logs a request body.

use serde_json::{json, Map, Value};

use crate::ubus;

const SECRET_KEYS: &[&str] = &[
    "password",
    "tunnel_password",
    "password_old",
    "password_new",
    "key",
    "nfc_wifi_key",
    "ca_cert",
    "client_key",
    "ta_key",
    "preshared_key",
];

pub fn tunnel_get() -> (u16, Value) {
    let (status, mut body) = call("zwrt_tunnel.config", "get", &json!({}));
    if status == 200 {
        strip_secrets(&mut body["data"]);
    }
    (status, body)
}

pub fn tunnel_set(proto: &str, body: &[u8]) -> (u16, Value) {
    let Some(fields) = tunnel_fields(proto) else {
        return (400, json!({"ok": false, "error": "unknown tunnel"}));
    };
    let params = match allow(body, fields) {
        Ok(params) => params,
        Err(error) => return (400, json!({"ok": false, "error": error})),
    };
    let (status, mut response) = call(&format!("zwrt_tunnel.{proto}.config"), "set", &params);
    if status == 200 {
        strip_secrets(&mut response["data"]);
    }
    (status, response)
}

pub fn tunnel_handle(proto: &str, action: &str) -> (u16, Value) {
    if tunnel_fields(proto).is_none() {
        return (400, json!({"ok": false, "error": "unknown tunnel"}));
    }
    if action != "connect" && action != "disconnect" {
        return (
            400,
            json!({"ok": false, "error": "action must be connect or disconnect"}),
        );
    }
    call(
        &format!("zwrt_tunnel.{proto}"),
        "handle",
        &json!({"action": action}),
    )
}

pub fn parental_devices() -> (u16, Value) {
    call(
        "zwrt_smart_mng.api",
        "get_macs_setted_youth_devices",
        &json!({}),
    )
}

pub fn parental_set(body: &[u8]) -> (u16, Value) {
    let parsed = match object(body) {
        Ok(parsed) => parsed,
        Err(error) => return (400, json!({"ok": false, "error": error})),
    };
    let mac = match parsed.get("mac").and_then(Value::as_str) {
        Some(mac) if is_mac(mac) => mac,
        _ => return (400, json!({"ok": false, "error": "mac is required"})),
    };
    let action = parsed.get("action").and_then(Value::as_str).unwrap_or("");
    let (method, params) = match action {
        "cutoff" => (
            "smart_mng_cutoff_set",
            json!({"mac": mac, "action": parsed.get("cutoff").and_then(Value::as_str).unwrap_or("off"), "delay_time": parsed.get("delay_time").cloned().unwrap_or(json!(0))}),
        ),
        "domain" => (
            "smart_mng_domain_filter_set",
            json!({"mac": mac, "action": parsed.get("op").and_then(Value::as_str).unwrap_or("add"), "data": parsed.get("domain").and_then(Value::as_str).unwrap_or("")}),
        ),
        "time" => (
            "smart_mng_time_ctl_set",
            json!({"mac": mac, "action": parsed.get("op").and_then(Value::as_str).unwrap_or("set"), "data": parsed.get("data").and_then(Value::as_str).unwrap_or("")}),
        ),
        "allow" => (
            "smart_mng_all_func_allowed_set",
            json!({"mac": mac, "status": parsed.get("status").cloned().unwrap_or(json!(1))}),
        ),
        _ => {
            return (
                400,
                json!({"ok": false, "error": "action must be cutoff, domain, time, or allow"}),
            )
        }
    };
    call("zwrt_smart_mng.api", method, &params)
}

pub fn wps_get() -> (u16, Value) {
    call("zwrt_wlan", "get_wps_status", &json!({}))
}

pub fn wps_set(body: &[u8]) -> (u16, Value) {
    let parsed = match object(body) {
        Ok(parsed) => parsed,
        Err(error) => return (400, json!({"ok": false, "error": error})),
    };
    let action = parsed
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("pbc");
    if action != "pbc" && action != "stop" {
        return (
            400,
            json!({"ok": false, "error": "action must be pbc or stop"}),
        );
    }
    call(
        "zwrt_wlan",
        "set",
        &json!({"wps_pbc": if action == "pbc" { "1" } else { "0" }}),
    )
}

pub fn channel_get() -> (u16, Value) {
    call("zwrt_wlan", "get_current_channel", &json!({}))
}

pub fn channel_set(body: &[u8]) -> (u16, Value) {
    let parsed = match object(body) {
        Ok(parsed) => parsed,
        Err(error) => return (400, json!({"ok": false, "error": error})),
    };
    match parsed
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("scan")
    {
        "scan" => call("zwrt_wlan", "start_ap_scan", &json!({})),
        "optimize" => call("zwrt_wlan", "set", &json!({"wifi_optimize": "1"})),
        "set" => {
            let channel = parsed.get("channel").and_then(Value::as_str).unwrap_or("");
            if channel.is_empty() || !channel.chars().all(|c| c.is_ascii_digit()) {
                return (
                    400,
                    json!({"ok": false, "error": "channel must be a number"}),
                );
            }
            call("zwrt_wlan", "set", &json!({"channel": channel}))
        }
        _ => (
            400,
            json!({"ok": false, "error": "action must be scan, optimize, or set"}),
        ),
    }
}

pub fn nfc_get() -> (u16, Value) {
    let (status, mut body) = call("zwrt_nfc", "zwrt_nfc_wifi_get", &json!({}));
    if status == 200 {
        strip_secrets(&mut body["data"]);
    }
    (status, body)
}

pub fn nfc_set(body: &[u8]) -> (u16, Value) {
    let params = match allow(body, &["switch", "flag"]) {
        Ok(params) => params,
        Err(error) => return (400, json!({"ok": false, "error": error})),
    };
    call("zwrt_nfc", "zwrt_nfc_wifi_set", &params)
}

pub fn mac_filter_get() -> (u16, Value) {
    let mode = ubus::uci_get("wireless.main_2g.macfilter").unwrap_or_default();
    // Stock `#wireless_filter` pages `router_wireless_access_list` with
    // start_id/end_id in windows of 10 beginning at 1. A zero start or a
    // wider span makes this firmware answer "Command failed".
    match ubus::call(
        "zwrt_router.api",
        "router_wireless_access_list",
        Some(&mac_filter_page().to_string()),
    ) {
        Ok(data) => {
            let clients = data
                .get("wireless_access_list_info")
                .cloned()
                .unwrap_or(json!([]));
            (
                200,
                json!({"ok": true, "data": {"supported": true, "mode": mode, "clients": clients}}),
            )
        }
        Err(_) => (
            200,
            json!({"ok": true, "data": {
                "supported": false,
                "reason": "Not supported on this firmware",
                "mode": mode,
            }}),
        ),
    }
}

/// First page the stock MAC-filter list requests.
pub fn mac_filter_page() -> Value {
    json!({"start_id": 1, "end_id": 10})
}

pub fn mac_filter_set(body: &[u8]) -> (u16, Value) {
    let parsed = match object(body) {
        Ok(parsed) => parsed,
        Err(error) => return (400, json!({"ok": false, "error": error})),
    };
    if let Some(mode) = parsed.get("mode").and_then(Value::as_str) {
        if !matches!(mode, "allow" | "deny" | "disable" | "") {
            return (
                400,
                json!({"ok": false, "error": "mode must be allow, deny, or disable"}),
            );
        }
        for section in ["main_2g", "main_5g"] {
            let _ = ubus::uci_set_no_commit(&format!("wireless.{section}.macfilter"), mode);
        }
        if let Err(error) = ubus::uci_commit("wireless") {
            return (503, json!({"ok": false, "error": error}));
        }
    }
    if let Some(mac) = parsed.get("mac").and_then(Value::as_str) {
        if !is_mac(mac) {
            return (400, json!({"ok": false, "error": "mac is invalid"}));
        }
        return call(
            "zwrt_wlan",
            "set",
            &json!({"macfilter_mac": mac, "macfilter": parsed.get("mode").and_then(Value::as_str).unwrap_or("deny")}),
        );
    }
    mac_filter_get()
}

pub fn ddns_get() -> (u16, Value) {
    let (status, mut body) = call("zwrt_router.api", "router_get_ddns", &json!({}));
    if status == 200 {
        strip_secrets(&mut body["data"]);
    }
    (status, body)
}

pub fn ddns_set(body: &[u8]) -> (u16, Value) {
    let params = match allow(
        body,
        &[
            "enable", "accout", "account", "password", "mode", "service", "domain", "hash",
        ],
    ) {
        Ok(mut params) => {
            if let Some(account) = params.get("account").cloned() {
                params
                    .as_object_mut()
                    .unwrap()
                    .insert("accout".into(), account);
                params.as_object_mut().unwrap().remove("account");
            }
            params
        }
        Err(error) => return (400, json!({"ok": false, "error": error})),
    };
    let (status, mut body) = call("zwrt_router.api", "router_set_ddns", &params);
    if status == 200 {
        strip_secrets(&mut body["data"]);
    }
    (status, body)
}

pub fn bind_get() -> (u16, Value) {
    call("zwrt_router.api", "router_get_arptable", &json!({}))
}

pub fn bind_set(body: &[u8]) -> (u16, Value) {
    let params = match allow(
        body,
        &["action", "mac", "ip", "name", "enable", "section_id"],
    ) {
        Ok(params) => params,
        Err(error) => return (400, json!({"ok": false, "error": error})),
    };
    call("zwrt_router.api", "router_set_mac_ip_bind", &params)
}

pub fn port_mapping_get() -> (u16, Value) {
    call("zwrt_router.api", "router_get_portmapping_rule", &json!({}))
}

pub fn port_mapping_set(body: &[u8]) -> (u16, Value) {
    let params = match allow(
        body,
        &[
            "action",
            "section_id",
            "dest_ip",
            "dest_port",
            "proto",
            "src_ip",
            "src_dport",
            "enabled",
            "comment",
        ],
    ) {
        Ok(params) => params,
        Err(error) => return (400, json!({"ok": false, "error": error})),
    };
    call("zwrt_router.api", "router_set_portmapping", &params)
}

pub fn port_mapping_switch(body: &[u8]) -> (u16, Value) {
    let params = match allow(body, &["portmapping_enable"]) {
        Ok(params) => params,
        Err(error) => return (400, json!({"ok": false, "error": error})),
    };
    call("zwrt_router.api", "router_set_portmapping_switch", &params)
}

pub fn diagnose(body: &[u8]) -> (u16, Value) {
    let parsed = match object(body) {
        Ok(parsed) => parsed,
        Err(error) => return (400, json!({"ok": false, "error": error})),
    };
    let target = parsed.get("target").and_then(Value::as_str).unwrap_or("");
    if !is_host(target) {
        return (
            400,
            json!({"ok": false, "error": "target must be a hostname or address"}),
        );
    }
    match parsed.get("kind").and_then(Value::as_str).unwrap_or("ping") {
        "ping" => call(
            "zwrt_router.api",
            "router_set_ping_diagnose",
            &json!({"ping_target": target, "ping_action": "start", "ping_count": 4}),
        ),
        "traceroute" => call(
            "zwrt_router.api",
            "router_set_traceroute_diagnose",
            &json!({"traceroute_target": target, "traceroute_action": "start", "traceroute_maxhop": 8}),
        ),
        _ => (
            400,
            json!({"ok": false, "error": "kind must be ping or traceroute"}),
        ),
    }
}

pub fn fota_get() -> (u16, Value) {
    call("zwrt_zte_dm", "get_update_info", &json!({}))
}

pub fn fota_set(body: &[u8]) -> (u16, Value) {
    let parsed = match object(body) {
        Ok(parsed) => parsed,
        Err(error) => return (400, json!({"ok": false, "error": error})),
    };
    match parsed
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("status")
    {
        "check" => call("zwrt_zte_dm", "check_new_version", &json!({})),
        "download" => call("zwrt_zte_dm", "confirm_download", &json!({})),
        "cancel" => call("zwrt_zte_dm", "cancel_download", &json!({})),
        "status" => fota_get(),
        _ => (
            400,
            json!({"ok": false, "error": "action must be check, download, cancel, or status"}),
        ),
    }
}

pub fn sntp_get() -> (u16, Value) {
    call("zwrt_sntp", "get_systime", &json!({}))
}

pub fn sntp_set(body: &[u8]) -> (u16, Value) {
    let params = match allow(
        body,
        &[
            "timezone",
            "dst_enable",
            "dst_start_time",
            "dst_end_time",
            "dst_bias",
            "server0",
            "server1",
            "server2",
        ],
    ) {
        Ok(params) => params,
        Err(error) => return (400, json!({"ok": false, "error": error})),
    };
    call("zwrt_sntp", "set_auto_time", &params)
}

pub fn ims_get() -> (u16, Value) {
    let value = ubus::uci_get("zwrt_wms.config.mdm_ims_switch").unwrap_or_default();
    if value.is_empty() {
        return (
            200,
            json!({"ok": true, "data": {"supported": false, "reason": "unsupported"}}),
        );
    }
    (200, json!({"ok": true, "data": {"ims_switch": value}}))
}

pub fn ims_set(body: &[u8]) -> (u16, Value) {
    let parsed = match object(body) {
        Ok(parsed) => parsed,
        Err(error) => return (400, json!({"ok": false, "error": error})),
    };
    let enabled = parsed
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    call(
        "zwrt_wms",
        "zwrt_wms_set_ims_switch",
        &json!({"ims_switch": if enabled { 1 } else { 0 }}),
    )
}

pub fn web_password(body: &[u8]) -> (u16, Value) {
    let params = match allow(
        body,
        &[
            "user",
            "password_old",
            "password_new",
            "username_old",
            "username_new",
        ],
    ) {
        Ok(params) => params,
        Err(error) => return (400, json!({"ok": false, "error": error})),
    };
    let (status, mut response) = call("zwrt_web", "web_change_password", &params);
    strip_secrets(&mut response);
    (status, response)
}

pub fn config_proc(body: &[u8]) -> (u16, Value) {
    let parsed = match object(body) {
        Ok(parsed) => parsed,
        Err(error) => return (400, json!({"ok": false, "error": error})),
    };
    let method = match parsed.get("action").and_then(Value::as_str) {
        Some("backup") => "device_backup_proc",
        Some("restore") => "device_restore_proc",
        _ => {
            return (
                400,
                json!({"ok": false, "error": "action must be backup or restore"}),
            )
        }
    };
    call(
        "zwrt_mc.device.manager",
        method,
        &json!({"procType": parsed.get("action").and_then(Value::as_str).unwrap_or("")}),
    )
}

pub fn sim_slots_get() -> (u16, Value) {
    call("zwrt_zte_mdm.api", "get_sim_info_before", &json!({}))
}

pub fn sim_slots_set(body: &[u8]) -> (u16, Value) {
    let parsed = match object(body) {
        Ok(parsed) => parsed,
        Err(error) => return (400, json!({"ok": false, "error": error})),
    };
    let slot = parsed.get("slot").and_then(Value::as_u64).unwrap_or(0);
    if slot != 1 && slot != 2 {
        return (400, json!({"ok": false, "error": "slot must be 1 or 2"}));
    }
    call(
        "zwrt_zte_mdm.api",
        "zwrt_zte_mdm_activate_sim",
        &json!({"sim_card_id": slot}),
    )
}

pub fn mesh_get() -> (u16, Value) {
    let value = ubus::uci_get("wireless.zte_mbb.mesh_onoff").unwrap_or_default();
    (
        200,
        json!({"ok": true, "data": {"mesh_onoff": value, "supported": !value.is_empty()}}),
    )
}

pub fn mesh_set(body: &[u8]) -> (u16, Value) {
    let parsed = match object(body) {
        Ok(parsed) => parsed,
        Err(error) => return (400, json!({"ok": false, "error": error})),
    };
    let on = parsed
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if ubus::uci_set("wireless.zte_mbb.mesh_onoff", if on { "1" } else { "0" }).is_err() {
        return (
            200,
            json!({"ok": true, "data": {"supported": false, "reason": "unsupported"}}),
        );
    }
    mesh_get()
}

pub fn voip_status() -> (u16, Value) {
    call("zwrt_voip_api", "voip_get_reg_status", &json!({}))
}

pub fn known_tunnel(proto: &str) -> bool {
    tunnel_fields(proto).is_some()
}

fn tunnel_fields(proto: &str) -> Option<&'static [&'static str]> {
    Some(match proto {
        "l2tp" => &[
            "server_address",
            "username",
            "tunnel_password",
            "password",
            "auto_start",
            "hostname",
        ][..],
        "pptp" => &["server_address", "username", "password", "auto_start"][..],
        "gre" => &[
            "server_address",
            "level",
            "host",
            "remote",
            "remote_ip",
            "remote_mask",
            "auto_start",
        ][..],
        "ipsec" => &[
            "server_address",
            "password",
            "remote_address",
            "remote_netmask",
            "show_adv",
            "lifetime",
            "key_exchange",
            "cipher_p1",
            "hash_p1",
            "dh_p1",
            "cipher_p2",
            "hash_p2",
            "auto_start",
        ][..],
        "l2tpv3" => &[
            "local_address",
            "remote_address",
            "tunnel_id",
            "peer_tunnel_id",
            "session_id",
            "peer_session_id",
            "encapsulation_type",
            "udp_source_port",
            "udp_destination_port",
            "vlan_enable",
            "vlan_id",
            "auto_start",
        ][..],
        _ => return None,
    })
}

fn allow(body: &[u8], fields: &[&str]) -> Result<Value, String> {
    let parsed = object(body)?;
    let mut out = Map::new();
    for field in fields {
        if let Some(value) = parsed.get(*field) {
            match value {
                Value::String(text) if text.len() <= 256 => {
                    out.insert((*field).to_string(), Value::String(text.clone()));
                }
                Value::Number(number) => {
                    out.insert((*field).to_string(), Value::Number(number.clone()));
                }
                Value::Bool(flag) => {
                    out.insert(
                        (*field).to_string(),
                        Value::String(if *flag { "1" } else { "0" }.into()),
                    );
                }
                Value::Array(_) if *field == "section_id" => {
                    out.insert((*field).to_string(), value.clone());
                }
                _ => return Err(format!("{field} has an unsupported value")),
            }
        }
    }
    Ok(Value::Object(out))
}

fn object(body: &[u8]) -> Result<Map<String, Value>, String> {
    serde_json::from_slice::<Value>(body)
        .map_err(|_| "invalid JSON".to_string())?
        .as_object()
        .cloned()
        .ok_or_else(|| "JSON object required".to_string())
}

fn call(object_name: &str, method: &str, params: &Value) -> (u16, Value) {
    let secrets = secret_strings(params);
    match ubus::call(object_name, method, Some(&params.to_string())) {
        Ok(data) => (200, json!({"ok": true, "data": data})),
        Err(error) if method_missing(&error) => (
            200,
            json!({"ok": true, "data": {"supported": false, "reason": "unsupported"}}),
        ),
        Err(error) => (503, json!({"ok": false, "error": scrub(&error, &secrets)})),
    }
}

fn method_missing(error: &str) -> bool {
    let lower = error.to_ascii_lowercase();
    lower.contains("method not found")
}

fn secret_strings(value: &Value) -> Vec<String> {
    let mut found = Vec::new();
    collect_secrets(value, &mut found);
    found.retain(|item| item.len() >= 4);
    found
}

fn collect_secrets(value: &Value, found: &mut Vec<String>) {
    let Some(object) = value.as_object() else {
        return;
    };
    for (key, item) in object {
        if SECRET_KEYS.contains(&key.as_str()) {
            if let Some(text) = item.as_str() {
                found.push(text.to_string());
            }
        }
        collect_secrets(item, found);
    }
}

fn scrub(error: &str, secrets: &[String]) -> String {
    let mut text = error.to_string();
    for secret in secrets {
        text = text.replace(secret, "••••");
    }
    text
}

fn strip_secrets(value: &mut Value) {
    match value {
        Value::Object(object) => {
            for key in SECRET_KEYS {
                if object.remove(*key).is_some() {
                    object.insert(format!("has_{key}"), Value::Bool(true));
                }
            }
            for item in object.values_mut() {
                strip_secrets(item);
            }
        }
        Value::Array(items) => {
            for item in items {
                strip_secrets(item);
            }
        }
        _ => {}
    }
}

fn is_mac(value: &str) -> bool {
    value.len() <= 17
        && value
            .chars()
            .all(|c| c.is_ascii_hexdigit() || c == ':' || c == '-')
}

fn is_host(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 253
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-' | '%'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tunnel_allowlist_drops_unknown_and_keeps_password_out_of_errors() {
        assert!(known_tunnel("l2tp"));
        assert!(known_tunnel("l2tpv3"));
        assert!(!known_tunnel("openvpn"));
        let params = allow(
            br#"{"server_address":"vpn.example","password":"s3cret-value","extra":"no"}"#,
            tunnel_fields("pptp").unwrap(),
        )
        .unwrap();
        assert!(params.get("extra").is_none());
        assert_eq!(params["password"], "s3cret-value");
        let scrubbed = scrub("ubus failed s3cret-value", &secret_strings(&params));
        assert!(!scrubbed.contains("s3cret-value"));
    }

    #[test]
    fn mac_filter_uses_the_stock_page_window() {
        assert_eq!(mac_filter_page(), json!({"start_id": 1, "end_id": 10}));
    }

    #[test]
    fn responses_do_not_keep_password_fields() {
        let mut value = json!({"password": "hide-me", "server_address": "vpn.example", "nested": {"key": "also"}});
        strip_secrets(&mut value);
        assert!(value.get("password").is_none());
        assert_eq!(value["has_password"], true);
        assert!(value["nested"].get("key").is_none());
        assert_eq!(value["server_address"], "vpn.example");
    }
}
