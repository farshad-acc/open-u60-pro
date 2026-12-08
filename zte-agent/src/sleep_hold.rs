//! While WireGuard or Xray is enabled, ZTE auto-sleep is forced off. The
//! user's switch and timeout are kept and written back when both tunnels stop.
//! The saved choice is not a secret; it is only the sleep switch and minutes.

use serde_json::{json, Value};

const HOLD_PATH: &str = "/data/local/tmp/openu60_sleep_hold.json";

pub fn held() -> bool {
    std::path::Path::new(HOLD_PATH).exists()
}

pub fn saved() -> Option<(bool, String)> {
    let text = std::fs::read_to_string(HOLD_PATH).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    let enabled = value
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let timeout = value
        .get("timeout")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    Some((enabled, timeout))
}

/// Remember a dashboard change without letting the modem sleep while a tunnel
/// is up. The live switch stays off until [`sync`] is called with no tunnel.
pub fn remember(enabled: Option<bool>, timeout: Option<&str>) {
    let (mut current_enabled, mut current_timeout) =
        saved().unwrap_or_else(|| (false, String::new()));
    if let Some(enabled) = enabled {
        current_enabled = enabled;
    }
    if let Some(timeout) = timeout {
        current_timeout = timeout.to_string();
    }
    let _ = std::fs::write(
        HOLD_PATH,
        json!({"enabled": current_enabled, "timeout": current_timeout}).to_string(),
    );
    force_off();
}

/// `tunnel_on` is the in-memory state of the tunnel that just changed, or-ed
/// with the other tunnel's saved config by the caller.
pub fn sync(tunnel_on: bool) {
    if tunnel_on {
        if !held() {
            let enabled = crate::ubus::uci_get("zwrt_sleep.ztmp_switch.sleepSwitch")
                .ok()
                .as_deref()
                == Some("1");
            let timeout =
                crate::ubus::uci_get("zwrt_sleep.ztmp_time.SysIdTime").unwrap_or_default();
            let _ = std::fs::write(
                HOLD_PATH,
                json!({"enabled": enabled, "timeout": timeout}).to_string(),
            );
        }
        force_off();
    } else if held() {
        restore();
    }
}

pub fn wg_config_enabled() -> bool {
    flag_enabled("/data/local/tmp/wireguard_config.json")
}

pub fn xray_config_enabled() -> bool {
    flag_enabled("/data/local/tmp/xray/profile.json")
}

fn flag_enabled(path: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    serde_json::from_str::<Value>(&text)
        .ok()
        .and_then(|value| value.get("enabled").and_then(Value::as_bool))
        .unwrap_or(false)
}

fn force_off() {
    let _ = crate::ubus::call(
        "zwrt_zte_sleep_faw.wakelock",
        "enableAutoSleep",
        Some(r#"{"switch":false}"#),
    );
    let _ = crate::ubus::uci_set("zwrt_sleep.ztmp_switch.sleepSwitch", "0");
}

fn restore() {
    let Some((enabled, timeout)) = saved() else {
        return;
    };
    let params = format!(r#"{{"switch":{enabled}}}"#);
    let _ = crate::ubus::call(
        "zwrt_zte_sleep_faw.wakelock",
        "enableAutoSleep",
        Some(&params),
    );
    let _ = crate::ubus::uci_set(
        "zwrt_sleep.ztmp_switch.sleepSwitch",
        if enabled { "1" } else { "0" },
    );
    if timeout == "-1"
        || timeout
            .parse::<u32>()
            .ok()
            .is_some_and(|minutes| (1..=1440).contains(&minutes))
    {
        let params = format!(r#"{{"ufiSleepTime":"{timeout}"}}"#);
        let _ = crate::ubus::call(
            "zwrt_zte_sleep_faw.wakelock",
            "set_ufi_sleep",
            Some(&params),
        );
    }
    let _ = std::fs::remove_file(HOLD_PATH);
}
