use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde_json::Value;

/// Client-side ubus deadline. A wedged firmware method used to block the
/// settings lane until the process was killed. `ubus -t` is the same budget;
/// the process is killed if the client ignores it.
const UBUS_CALL_TIMEOUT_SECS: u64 = 12;

/// Call `ubus call <object> <method> [<params>]` and parse JSON output.
pub fn call(object: &str, method: &str, params: Option<&str>) -> Result<Value, String> {
    crate::httpd::gate::debug_assert_may_block();
    let mut cmd = call_command(object, method, params);
    let output = output_deadline(&mut cmd, Duration::from_secs(UBUS_CALL_TIMEOUT_SECS + 2))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stderr = match stderr.find("\nUsage:") {
            Some(pos) => &stderr[..pos],
            None => &stderr,
        };
        return Err(format!(
            "ubus call {object} {method} failed: {}",
            stderr.trim()
        ));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(trimmed).map_err(|e| format!("ubus JSON parse: {e}"))
}

fn call_command(object: &str, method: &str, params: Option<&str>) -> Command {
    let mut cmd = Command::new("ubus");
    cmd.args([
        "-t",
        &UBUS_CALL_TIMEOUT_SECS.to_string(),
        "call",
        object,
        method,
    ]);
    if let Some(params) = params {
        cmd.arg(params);
    }
    cmd
}

/// Run a command and kill it if it is still alive after `timeout`.
fn output_deadline(cmd: &mut Command, timeout: Duration) -> Result<std::process::Output, String> {
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("ubus exec: {e}"))?;
    let pid = child.id() as i32;
    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let waited = child.wait();
        let _ = tx.send(waited);
    });
    let status = match rx.recv_timeout(timeout) {
        Ok(Ok(status)) => status,
        Ok(Err(error)) => return Err(format!("ubus exec: {error}")),
        Err(_) => {
            if pid > 1 {
                unsafe { libc::kill(pid, libc::SIGKILL) };
            }
            let _ = rx.recv_timeout(Duration::from_secs(2));
            return Err(format!("ubus call timed out after {}s", timeout.as_secs()));
        }
    };
    let mut out = Vec::new();
    let mut err = Vec::new();
    if let Some(pipe) = stdout.as_mut() {
        let _ = pipe.read_to_end(&mut out);
    }
    if let Some(pipe) = stderr.as_mut() {
        let _ = pipe.read_to_end(&mut err);
    }
    Ok(std::process::Output {
        status,
        stdout: out,
        stderr: err,
    })
}

/// A deadline-limited call for a bounded handover transaction.
pub(crate) fn call_bounded(
    object: &str,
    method: &str,
    params: Option<&str>,
    seconds: u8,
) -> Result<Value, String> {
    crate::httpd::gate::debug_assert_may_block();
    let mut cmd = Command::new("ubus");
    let seconds = seconds.max(1);
    cmd.args(["-t", &seconds.to_string(), "call", object, method]);
    if let Some(params) = params {
        cmd.arg(params);
    }
    let output = output_deadline(&mut cmd, Duration::from_secs(u64::from(seconds) + 2))
        .map_err(|e| format!("ubus exec: {e}"))?;
    if !output.status.success() {
        return Err(format!("bounded ubus {object} {method} failed"));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    if text.trim().is_empty() {
        Ok(Value::Null)
    } else {
        serde_json::from_str(text.trim()).map_err(|e| format!("ubus JSON parse: {e}"))
    }
}

/// `ubus send <event> <payload>`: broadcasts an agent event to other processes on the router.
pub fn send(event: &str, payload: &Value) -> Result<(), String> {
    crate::httpd::gate::debug_assert_may_block();
    let output = send_command(event, payload)
        .output()
        .map_err(|e| format!("ubus exec: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "ubus send {event} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

fn send_command(event: &str, payload: &Value) -> Command {
    let mut cmd = Command::new("ubus");
    cmd.args(["-t", "3", "send", event, &payload.to_string()]);
    cmd
}

/// Run `uci get <key>` and return the value.
pub fn uci_get(key: &str) -> Result<String, String> {
    crate::httpd::gate::debug_assert_may_block();
    let output = Command::new("uci")
        .args(["get", key])
        .output()
        .map_err(|e| format!("uci exec: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("uci get {key}: {stderr}"));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Run `uci -q show <target>`: one fork for a whole section, as
/// `config.section.option='value'` lines.
pub fn uci_show(target: &str) -> Result<String, String> {
    crate::httpd::gate::debug_assert_may_block();
    let output = Command::new("uci")
        .args(["-q", "show", target])
        .output()
        .map_err(|e| format!("uci exec: {e}"))?;
    if !output.status.success() {
        return Err(format!("uci show {target}: {}", output.status));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Run `uci set <key>=<value>` followed by `uci commit <config>`.
#[allow(dead_code)]
pub fn uci_set(key: &str, value: &str) -> Result<(), String> {
    crate::httpd::gate::debug_assert_may_block();
    uci_set_no_commit(key, value)?;
    let config = key.split('.').next().unwrap_or(key);
    uci_commit(config)
}

/// Run `uci set <key>=<value>` without committing.
/// Parse `uci show <config>` output into `key -> value`, undoing uci's quoting
/// (`'...'` with embedded quotes written as `'\''`). Section headers
/// (`wireless.wifi0=wifi-device`) are included unquoted; lists keep their raw
/// `'a' 'b'` form.
pub fn uci_show_map(show: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for line in show.lines() {
        let Some((key, raw)) = line.split_once('=') else {
            continue;
        };
        map.insert(key.to_string(), uci_unquote(raw));
    }
    map
}

fn uci_unquote(raw: &str) -> String {
    let raw = raw.trim_end();
    if raw.len() >= 2 && raw.starts_with('\'') && raw.ends_with('\'') {
        // `uci show` prints a list option as `'a' 'b'`. Neutralise escaped
        // quotes first so a scalar like `'x'\'' '\''y'` (value `x' 'y`) is not
        // mistaken for a list; if a `' '` separator survives, keep the raw
        // form rather than mangling it into `a' 'b`.
        if raw.replace("'\\''", "\u{0}").contains("' '") {
            return raw.to_string();
        }
        raw[1..raw.len() - 1].replace("'\\''", "'")
    } else {
        raw.to_string()
    }
}

#[cfg(test)]
mod uci_show_tests {
    use super::uci_show_map;

    #[test]
    fn parses_values_sections_and_escaped_quotes() {
        let show = "wireless.wifi0=wifi-device\nwireless.wifi0.disabled='1'\nwireless.main_5g.ssid='Bob'\\''s Wi-Fi'\nwireless.main_5g.key=''\nwireless.zte_mbb.wifi_onoff='1'\n";
        let m = uci_show_map(show);
        assert_eq!(m["wireless.wifi0"], "wifi-device");
        assert_eq!(m["wireless.wifi0.disabled"], "1");
        assert_eq!(m["wireless.main_5g.ssid"], "Bob's Wi-Fi");
        assert_eq!(m["wireless.main_5g.key"], "");
        assert_eq!(m["wireless.zte_mbb.wifi_onoff"], "1");
        assert!(!m.contains_key("wireless.missing"));
    }

    #[test]
    fn lists_keep_raw_form_and_scalars_still_unescape() {
        let show = "wireless.x.list='a' 'b'\nwireless.x.list2='a'\\''b' 'c'\nwireless.x.ssid='Bob'\\''s Wi-Fi'\nwireless.x.tricky=''\\'' '\\'''\nwireless.x.spaced='a b'\n";
        let m = uci_show_map(show);
        assert_eq!(m["wireless.x.list"], "'a' 'b'");
        assert_eq!(m["wireless.x.list2"], "'a'\\''b' 'c'");
        assert_eq!(m["wireless.x.ssid"], "Bob's Wi-Fi");
        assert_eq!(m["wireless.x.tricky"], "' '");
        assert_eq!(m["wireless.x.spaced"], "a b");
    }

    #[test]
    fn call_command_sets_a_client_timeout() {
        let cmd = super::call_command("zwrt_router.api", "router_get_qos_switch", Some("{}"));
        assert_eq!(cmd.get_program(), "ubus");
        let args: Vec<_> = cmd
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            [
                "-t",
                "12",
                "call",
                "zwrt_router.api",
                "router_get_qos_switch",
                "{}"
            ]
        );
    }

    #[test]
    fn send_command_passes_event_and_compact_json() {
        let cmd = super::send_command(
            "zte_agent.sim_identity",
            &serde_json::json!({"phase": "online", "epoch": 1}),
        );
        assert_eq!(cmd.get_program(), "ubus");
        let args: Vec<_> = cmd.get_args().collect();
        assert_eq!(
            args,
            [
                "-t",
                "3",
                "send",
                "zte_agent.sim_identity",
                r#"{"epoch":1,"phase":"online"}"#
            ]
        );
    }
}

pub fn uci_set_no_commit(key: &str, value: &str) -> Result<(), String> {
    crate::httpd::gate::debug_assert_may_block();
    let set_out = Command::new("uci")
        .args(["set", &format!("{key}={value}")])
        .output()
        .map_err(|e| format!("uci set: {e}"))?;
    if !set_out.status.success() {
        return Err(format!(
            "uci set {key}: {}",
            String::from_utf8_lossy(&set_out.stderr)
        ));
    }
    Ok(())
}

/// Run `uci commit <config>`.
pub fn uci_commit(config: &str) -> Result<(), String> {
    crate::httpd::gate::debug_assert_may_block();
    let commit_out = Command::new("uci")
        .args(["commit", config])
        .output()
        .map_err(|e| format!("uci commit: {e}"))?;
    if !commit_out.status.success() {
        return Err(format!(
            "uci commit {config}: {}",
            String::from_utf8_lossy(&commit_out.stderr)
        ));
    }
    Ok(())
}
