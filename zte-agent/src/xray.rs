//! Xray-core (V2Ray) for LAN filter bypass.
//!
//! The agent writes a config, supervises one `xray-core` process and, for a
//! pasted share link, redirects LAN TCP through it. Private ranges, including
//! the carrier DNS in 10.0.0.0/8, are not redirected. The binary is not
//! downloaded: place an aarch64 `xray` at `/data/local/bin/xray`.
//!
//! Share links and JSON configs contain credentials. They are stored mode
//! 0600 and never logged or returned by the status API.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, ToSocketAddrs};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{json, Map, Value};

const DIR: &str = "/data/local/tmp/xray";
const PROFILE_PATH: &str = "/data/local/tmp/xray/profile.json";
const PROFILE_TEMP: &str = "/data/local/tmp/xray/profile.json.tmp";
const CONFIG_PATH: &str = "/data/local/tmp/xray/config.json";
const PID_PATH: &str = "/data/local/tmp/xray/xray.pid";
const LOG_PATH: &str = "/data/local/tmp/xray/xray.log";
const CHAIN: &str = "OPENU60_XRAY";
const LAN_INTERFACE: &str = "br-lan";
const REDIRECT_PORT: u16 = 12345;
const SOCKS_PORT: u16 = 10808;
const MAX_CONFIG_BYTES: usize = 64 * 1024;
const RETRY_MIN: Duration = Duration::from_secs(2);
const RETRY_MAX: Duration = Duration::from_secs(60);

const BINARY_CANDIDATES: &[&str] = &[
    "/data/local/bin/xray",
    "/data/local/bin/xray-core",
    "/usr/bin/xray",
    "/usr/bin/xray-core",
];

struct State {
    profile: Profile,
    last_error: Option<String>,
    redirect_installed: bool,
    resolved: HashMap<String, Ipv4Addr>,
    child: Option<std::process::Child>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Profile {
    enabled: bool,
    /// Share link or JSON. Contains secrets. Never logged or rendered.
    source: String,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            enabled: false,
            source: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Summary {
    protocol: String,
    endpoint: String,
    remark: String,
    redirect: bool,
}

#[derive(Debug)]
struct Prepared {
    runtime: Value,
    summary: Summary,
}

pub struct XrayManager {
    state: Mutex<State>,
    apply_lock: Mutex<()>,
}

impl XrayManager {
    pub fn new() -> Self {
        let (profile, last_error) = load_profile();
        Self {
            state: Mutex::new(State {
                profile,
                last_error,
                redirect_installed: false,
                resolved: HashMap::new(),
                child: None,
            }),
            apply_lock: Mutex::new(()),
        }
    }

    pub fn start(self: &Arc<Self>, wan_events: mpsc::Receiver<Value>) {
        let manager = Arc::clone(self);
        crate::system::spawn_named("xray", move || {
            let mut delay = RETRY_MIN;
            if manager.enabled() && manager.reconcile("startup").is_err() {
                delay = delay.saturating_mul(2).clamp(RETRY_MIN, RETRY_MAX);
            }
            loop {
                let received = if manager.enabled() {
                    match wan_events.recv_timeout(delay) {
                        Ok(event) => Some(event),
                        Err(mpsc::RecvTimeoutError::Timeout) => None,
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                } else {
                    match wan_events.recv() {
                        Ok(event) => Some(event),
                        Err(_) => break,
                    }
                };
                if received.as_ref().is_some_and(|event| !wan_connected(event)) {
                    delay = RETRY_MAX;
                    continue;
                }
                if !manager.enabled() {
                    delay = RETRY_MIN;
                    continue;
                }
                let needs = received.is_some() || !manager.process_alive();
                if !needs {
                    delay = RETRY_MAX;
                    continue;
                }
                let reason = if received.is_some() {
                    "WAN reconnect"
                } else {
                    "retry"
                };
                match manager.reconcile(reason) {
                    Ok(()) => delay = RETRY_MAX,
                    Err(_) => delay = delay.saturating_mul(2).clamp(RETRY_MIN, RETRY_MAX),
                }
            }
        });
    }

    fn enabled(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .profile
            .enabled
    }

    fn reconcile(&self, reason: &str) -> Result<(), String> {
        match self.apply_saved() {
            Ok(()) => Ok(()),
            Err(error) => {
                eprintln!("[xray] {reason} apply failed: {error}");
                Err(error)
            }
        }
    }

    fn apply_saved(&self) -> Result<(), String> {
        let _apply = self
            .apply_lock
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let profile = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .profile
            .clone();
        if !profile.enabled {
            self.stop_locked();
            self.note(None);
            return Ok(());
        }
        let prepared = match prepare(&profile.source) {
            Ok(prepared) => prepared,
            Err(error) => {
                self.note(Some(error.clone()));
                return Err(error);
            }
        };
        let binary = match find_binary() {
            Some(path) => path,
            None => {
                let error = "xray-core is not installed. Place the aarch64 binary at /data/local/bin/xray and enable again".to_string();
                self.note(Some(error.clone()));
                return Err(error);
            }
        };
        let server = if prepared.summary.redirect {
            let endpoint = prepared.summary.endpoint.clone();
            let mut resolved = self
                .state
                .lock()
                .unwrap_or_else(|poison| poison.into_inner())
                .resolved
                .clone();
            let address = match resolve_cached(&endpoint, &mut resolved) {
                Ok(address) => address,
                Err(error) => {
                    self.note(Some(error.clone()));
                    let mut state = self
                        .state
                        .lock()
                        .unwrap_or_else(|poison| poison.into_inner());
                    state.resolved = resolved;
                    return Err(error);
                }
            };
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            state.resolved = resolved;
            Some(address)
        } else {
            None
        };
        if let Err(error) = write_private(
            CONFIG_PATH,
            &serde_json::to_vec_pretty(&prepared.runtime).unwrap_or_default(),
        ) {
            self.note(Some(error.clone()));
            return Err(error);
        }
        self.stop_locked();
        if let Err(error) = self.spawn_locked(&binary) {
            self.note(Some(error.clone()));
            return Err(error);
        }
        thread::sleep(Duration::from_millis(300));
        if !self.process_alive() {
            let error =
                "xray-core exited immediately. Check /data/local/tmp/xray/xray.log".to_string();
            self.note(Some(error.clone()));
            return Err(error);
        }
        if let Some(address) = server {
            if let Err(error) = install_redirect(address) {
                clear_redirect();
                self.note(Some(error.clone()));
                return Err(error);
            }
            self.state
                .lock()
                .unwrap_or_else(|poison| poison.into_inner())
                .redirect_installed = true;
        }
        self.note(None);
        Ok(())
    }

    fn spawn_locked(&self, binary: &str) -> Result<(), String> {
        let _ = fs::create_dir_all(DIR);
        let log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(LOG_PATH)
            .map_err(|error| format!("open xray log: {error}"))?;
        let log_err = log
            .try_clone()
            .map_err(|error| format!("open xray log: {error}"))?;
        let child = Command::new(binary)
            .args(["run", "-c", CONFIG_PATH])
            .stdin(Stdio::null())
            .stdout(Stdio::from(log))
            .stderr(Stdio::from(log_err))
            .spawn()
            .map_err(|error| format!("start xray-core: {error}"))?;
        let pid = child.id();
        let _ = fs::write(PID_PATH, pid.to_string());
        self.state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .child = Some(child);
        Ok(())
    }

    fn stop_locked(&self) {
        clear_redirect();
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        state.redirect_installed = false;
        if let Some(mut child) = state.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        drop(state);
        if let Ok(text) = fs::read_to_string(PID_PATH) {
            if let Ok(pid) = text.trim().parse::<i32>() {
                if pid > 1 {
                    unsafe { libc::kill(pid, libc::SIGTERM) };
                }
            }
        }
        let _ = fs::remove_file(PID_PATH);
    }

    fn process_alive(&self) -> bool {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if let Some(child) = state.child.as_mut() {
            match child.try_wait() {
                Ok(None) => return true,
                _ => state.child = None,
            }
        }
        pid_alive()
    }

    fn note(&self, error: Option<String>) {
        self.state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .last_error = error;
    }

    fn replace(&self, profile: Profile) -> Result<(), String> {
        prepare(&profile.source)?;
        save_profile(&profile)?;
        let enabled = profile.enabled;
        crate::sleep_hold::sync(enabled || crate::sleep_hold::wg_config_enabled());
        self.state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .profile = profile;
        if !enabled {
            let _apply = self
                .apply_lock
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            self.stop_locked();
            self.note(None);
            return Ok(());
        }
        self.apply_saved()
    }

    fn set_enabled(&self, enabled: bool) -> Result<(), String> {
        let mut profile = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .profile
            .clone();
        if profile.source.trim().is_empty() {
            return Err(
                "import a VLESS, VMess, Trojan, Shadowsocks or Xray JSON config first".into(),
            );
        }
        profile.enabled = enabled;
        self.replace(profile)
    }

    fn status_value(&self) -> Value {
        let running = self.process_alive();
        let state = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let prepared = prepare(&state.profile.source).ok();
        let summary = prepared.as_ref().map(|item| &item.summary);
        json!({
            "supported": true,
            "role": "proxy_client",
            "binary": find_binary(),
            "configured": !state.profile.source.trim().is_empty() && summary.is_some(),
            "enabled": state.profile.enabled,
            "running": state.profile.enabled && running,
            "protocol": summary.map(|item| item.protocol.as_str()).unwrap_or(""),
            "endpoint": summary.map(|item| item.endpoint.as_str()).unwrap_or(""),
            "remark": summary.map(|item| item.remark.as_str()).unwrap_or(""),
            "redirect": summary.is_some_and(|item| item.redirect),
            "redirect_installed": state.redirect_installed,
            "listen": {
                "transparent": REDIRECT_PORT,
                "socks": format!("127.0.0.1:{SOCKS_PORT}"),
            },
            "last_error": state.last_error,
            "note": "V2Ray/Xray proxy client. A share link redirects LAN TCP; private addresses (including carrier DNS) stay on the WAN, and DNS is not hijacked. Full JSON configs are started as written, with no redirect. This is separate from /api/router/vpn, which is only ALG/SIP passthrough. Install xray-core at /data/local/bin/xray."
        })
    }
}

fn pid_alive() -> bool {
    let Ok(text) = fs::read_to_string(PID_PATH) else {
        return false;
    };
    let Ok(pid) = text.trim().parse::<i32>() else {
        return false;
    };
    pid > 1 && unsafe { libc::kill(pid, 0) == 0 }
}

pub fn status(manager: &XrayManager) -> (u16, Value) {
    (200, json!({"ok": true, "data": manager.status_value()}))
}

pub fn import(manager: &XrayManager, body: &[u8]) -> (u16, Value) {
    let request: ImportRequest = match serde_json::from_slice(body) {
        Ok(request) => request,
        Err(_) => return (400, json!({"ok": false, "error": "config is required"})),
    };
    if request.config.trim().is_empty() {
        return (400, json!({"ok": false, "error": "config is empty"}));
    }
    if request.config.len() > MAX_CONFIG_BYTES {
        return (
            400,
            json!({"ok": false, "error": format!("config exceeds {MAX_CONFIG_BYTES} bytes")}),
        );
    }
    if let Err(error) = prepare(&request.config) {
        return (400, json!({"ok": false, "error": error}));
    }
    let profile = Profile {
        enabled: request.enabled,
        source: request.config,
    };
    match manager.replace(profile) {
        Ok(()) => status(manager),
        Err(error) => (503, json!({"ok": false, "error": error})),
    }
}

pub fn enable(manager: &XrayManager) -> (u16, Value) {
    match manager.set_enabled(true) {
        Ok(()) => status(manager),
        Err(error) if error.contains("import a") => (400, json!({"ok": false, "error": error})),
        Err(error) => (503, json!({"ok": false, "error": error})),
    }
}

pub fn disable(manager: &XrayManager) -> (u16, Value) {
    match manager.set_enabled(false) {
        Ok(()) => status(manager),
        Err(error) => (503, json!({"ok": false, "error": error})),
    }
}

#[derive(Deserialize)]
struct ImportRequest {
    config: String,
    #[serde(default)]
    enabled: bool,
}

fn prepare(source: &str) -> Result<Prepared, String> {
    let text = source.trim();
    if text.is_empty() {
        return Err("config is empty".into());
    }
    if text.starts_with('{') {
        return prepare_json(text);
    }
    prepare_share(text)
}

fn prepare_json(text: &str) -> Result<Prepared, String> {
    let runtime: Value =
        serde_json::from_str(text).map_err(|error| format!("Xray JSON: {error}"))?;
    let Some(object) = runtime.as_object() else {
        return Err("Xray JSON must be an object".into());
    };
    if object.get("outbounds").and_then(Value::as_array).is_none() {
        return Err("Xray JSON needs an outbounds array".into());
    }
    if contains_external(&runtime) {
        return Err("Xray protocol \"external\" is not accepted".into());
    }
    let protocol = object
        .get("outbounds")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .and_then(|item| item.get("protocol"))
        .and_then(Value::as_str)
        .unwrap_or("custom")
        .to_string();
    let endpoint = first_endpoint(&runtime).unwrap_or_default();
    Ok(Prepared {
        runtime,
        summary: Summary {
            protocol,
            endpoint,
            remark: String::new(),
            redirect: false,
        },
    })
}

fn contains_external(value: &Value) -> bool {
    match value {
        Value::Object(map) => {
            map.get("protocol").and_then(Value::as_str) == Some("external")
                || map.values().any(contains_external)
        }
        Value::Array(items) => items.iter().any(contains_external),
        _ => false,
    }
}

fn first_endpoint(value: &Value) -> Option<String> {
    let outbounds = value.get("outbounds")?.as_array()?;
    for outbound in outbounds {
        if let Some(address) = outbound
            .pointer("/settings/vnext/0/address")
            .and_then(Value::as_str)
        {
            let port = outbound
                .pointer("/settings/vnext/0/port")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            return Some(if port == 0 {
                address.to_string()
            } else {
                format!("{address}:{port}")
            });
        }
        if let Some(address) = outbound
            .pointer("/settings/servers/0/address")
            .and_then(Value::as_str)
        {
            let port = outbound
                .pointer("/settings/servers/0/port")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            return Some(if port == 0 {
                address.to_string()
            } else {
                format!("{address}:{port}")
            });
        }
    }
    None
}

fn prepare_share(text: &str) -> Result<Prepared, String> {
    let share = parse_share_link(text)?;
    let summary = Summary {
        protocol: share.protocol.clone(),
        endpoint: format!("{}:{}", share.host, share.port),
        remark: share.remark.clone(),
        redirect: true,
    };
    Ok(Prepared {
        runtime: runtime_config(&share),
        summary,
    })
}

struct Share {
    protocol: String,
    host: String,
    port: u16,
    remark: String,
    user: String,
    method: String,
    flow: String,
    alter_id: u16,
    security: String,
    network: String,
    sni: String,
    path: String,
    host_header: String,
    fingerprint: String,
    public_key: String,
    short_id: String,
    service_name: String,
    encryption: String,
}

fn parse_share_link(text: &str) -> Result<Share, String> {
    let (scheme, rest) = text.split_once("://").ok_or_else(|| {
        "config must be a VLESS, VMess, Trojan or Shadowsocks link, or Xray JSON".to_string()
    })?;
    let scheme = scheme.to_ascii_lowercase();
    match scheme.as_str() {
        "vless" | "trojan" => parse_user_host(&scheme, rest),
        "vmess" => parse_vmess(rest),
        "ss" => parse_shadowsocks(rest),
        _ => Err(format!("unsupported share link {scheme}")),
    }
}

fn parse_user_host(protocol: &str, rest: &str) -> Result<Share, String> {
    let (body, remark) = split_remark(rest);
    let (authority, query) = body.split_once('?').unwrap_or((body, ""));
    let (user, host, port) = split_authority(authority)?;
    if user.is_empty() {
        return Err(format!("{protocol} link is missing a user or password"));
    }
    let query = query_map(query);
    let mut share = empty_share(protocol, host, port, remark, user);
    share.security = query.get("security").cloned().unwrap_or_else(|| {
        if protocol == "trojan" {
            "tls".into()
        } else {
            "none".into()
        }
    });
    share.network = query
        .get("type")
        .cloned()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "tcp".into());
    share.sni = query.get("sni").cloned().unwrap_or_default();
    share.path = query.get("path").cloned().unwrap_or_default();
    share.host_header = query.get("host").cloned().unwrap_or_default();
    share.fingerprint = query.get("fp").cloned().unwrap_or_default();
    share.public_key = query.get("pbk").cloned().unwrap_or_default();
    share.short_id = query.get("sid").cloned().unwrap_or_default();
    share.service_name = query.get("serviceName").cloned().unwrap_or_default();
    share.flow = query.get("flow").cloned().unwrap_or_default();
    share.encryption = query
        .get("encryption")
        .cloned()
        .unwrap_or_else(|| "none".into());
    Ok(share)
}

fn parse_vmess(rest: &str) -> Result<Share, String> {
    let (body, remark_from_link) = split_remark(rest);
    let bytes = b64_decode(body)?;
    let value: Value =
        serde_json::from_slice(&bytes).map_err(|error| format!("VMess JSON: {error}"))?;
    let host = value
        .get("add")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let port = value
        .get("port")
        .and_then(|port| {
            port.as_u64()
                .or_else(|| port.as_str().and_then(|text| text.parse().ok()))
        })
        .and_then(|port| u16::try_from(port).ok())
        .filter(|port| *port != 0)
        .ok_or_else(|| "VMess link is missing a port".to_string())?;
    if host.is_empty() {
        return Err("VMess link is missing a host".into());
    }
    let user = value
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if user.is_empty() {
        return Err("VMess link is missing an id".into());
    }
    let remark = {
        let from_body = value
            .get("ps")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if !remark_from_link.is_empty() {
            remark_from_link
        } else {
            from_body
        }
    };
    let mut share = empty_share("vmess", host, port, remark, user);
    share.alter_id = value
        .get("aid")
        .and_then(|value| {
            value
                .as_u64()
                .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
        })
        .and_then(|value| u16::try_from(value).ok())
        .unwrap_or(0);
    share.method = value
        .get("scy")
        .and_then(Value::as_str)
        .unwrap_or("auto")
        .to_string();
    share.network = value
        .get("net")
        .and_then(Value::as_str)
        .unwrap_or("tcp")
        .to_string();
    share.path = value
        .get("path")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    share.host_header = value
        .get("host")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let tls = value.get("tls").and_then(Value::as_str).unwrap_or("");
    share.security = if tls.eq_ignore_ascii_case("tls") {
        "tls".into()
    } else if tls.eq_ignore_ascii_case("reality") {
        "reality".into()
    } else {
        "none".into()
    };
    share.sni = value
        .get("sni")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    share.fingerprint = value
        .get("fp")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    Ok(share)
}

fn parse_shadowsocks(rest: &str) -> Result<Share, String> {
    let (body, remark) = split_remark(rest);
    let body = body.split_once('?').map(|(body, _)| body).unwrap_or(body);
    let (method, password, host, port) = if let Some((userinfo, hostport)) = body.rsplit_once('@') {
        let decoded = decode_userinfo(userinfo)?;
        let (method, password) = decoded
            .split_once(':')
            .ok_or_else(|| "Shadowsocks user info must be method:password".to_string())?;
        let (host, port) = split_host_port(hostport)?;
        (method.to_string(), password.to_string(), host, port)
    } else {
        let decoded = String::from_utf8(b64_decode(body)?)
            .map_err(|_| "Shadowsocks link is not valid base64".to_string())?;
        let (user, host, port) = split_authority(&decoded)?;
        let (method, password) = user
            .split_once(':')
            .ok_or_else(|| "Shadowsocks link must contain method:password@host:port".to_string())?;
        (method.to_string(), password.to_string(), host, port)
    };
    if method.is_empty() || password.is_empty() {
        return Err("Shadowsocks link is missing a method or password".into());
    }
    let mut share = empty_share("shadowsocks", host, port, remark, password);
    share.method = method;
    share.security = "none".into();
    Ok(share)
}

fn empty_share(protocol: &str, host: String, port: u16, remark: String, user: String) -> Share {
    Share {
        protocol: protocol.to_string(),
        host,
        port,
        remark: sanitize_remark(&remark),
        user,
        method: String::new(),
        flow: String::new(),
        alter_id: 0,
        security: "none".into(),
        network: "tcp".into(),
        sni: String::new(),
        path: String::new(),
        host_header: String::new(),
        fingerprint: String::new(),
        public_key: String::new(),
        short_id: String::new(),
        service_name: String::new(),
        encryption: "none".into(),
    }
}

fn sanitize_remark(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).take(80).collect()
}

fn runtime_config(share: &Share) -> Value {
    json!({
        "log": {"loglevel": "warning"},
        "inbounds": [
            {
                "tag": "openu60-transparent",
                "listen": "0.0.0.0",
                "port": REDIRECT_PORT,
                "protocol": "dokodemo-door",
                "settings": {"network": "tcp", "followRedirect": true},
                "sniffing": {"enabled": true, "destOverride": ["http", "tls"]}
            },
            {
                "tag": "openu60-socks",
                "listen": "127.0.0.1",
                "port": SOCKS_PORT,
                "protocol": "socks",
                "settings": {"udp": true}
            }
        ],
        "outbounds": [proxy_outbound(share), {"tag": "direct", "protocol": "freedom"}, {"tag": "block", "protocol": "blackhole"}],
        "routing": {
            "domainStrategy": "AsIs",
            "rules": [
                {
                    "type": "field",
                    "ip": ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "127.0.0.0/8", "169.254.0.0/16"],
                    "outboundTag": "direct"
                },
                {"type": "field", "network": "tcp,udp", "outboundTag": "proxy"}
            ]
        }
    })
}

fn proxy_outbound(share: &Share) -> Value {
    let stream = stream_settings(share);
    match share.protocol.as_str() {
        "vless" => {
            let mut user = Map::new();
            user.insert("id".into(), json!(share.user));
            user.insert(
                "encryption".into(),
                json!(if share.encryption.is_empty() {
                    "none"
                } else {
                    share.encryption.as_str()
                }),
            );
            if !share.flow.is_empty() {
                user.insert("flow".into(), json!(share.flow));
            }
            json!({
                "tag": "proxy",
                "protocol": "vless",
                "settings": {"vnext": [{"address": share.host, "port": share.port, "users": [user]}]},
                "streamSettings": stream
            })
        }
        "vmess" => json!({
            "tag": "proxy",
            "protocol": "vmess",
            "settings": {"vnext": [{"address": share.host, "port": share.port, "users": [{
                "id": share.user,
                "alterId": share.alter_id,
                "security": if share.method.is_empty() { "auto" } else { share.method.as_str() }
            }]}]},
            "streamSettings": stream
        }),
        "trojan" => json!({
            "tag": "proxy",
            "protocol": "trojan",
            "settings": {"servers": [{"address": share.host, "port": share.port, "password": share.user}]},
            "streamSettings": stream
        }),
        _ => json!({
            "tag": "proxy",
            "protocol": "shadowsocks",
            "settings": {"servers": [{"address": share.host, "port": share.port, "method": share.method, "password": share.user}]},
            "streamSettings": stream
        }),
    }
}

fn stream_settings(share: &Share) -> Value {
    let mut settings = Map::new();
    let network = if share.network == "http" {
        "h2"
    } else {
        share.network.as_str()
    };
    settings.insert("network".into(), json!(network));
    let sni = if share.sni.is_empty() {
        share.host.clone()
    } else {
        share.sni.clone()
    };
    match share.security.as_str() {
        "tls" => {
            settings.insert("security".into(), json!("tls"));
            settings.insert(
                "tlsSettings".into(),
                json!({"serverName": sni, "allowInsecure": false}),
            );
        }
        "reality" => {
            settings.insert("security".into(), json!("reality"));
            settings.insert(
                "realitySettings".into(),
                json!({
                    "serverName": sni,
                    "fingerprint": if share.fingerprint.is_empty() { "chrome" } else { share.fingerprint.as_str() },
                    "publicKey": share.public_key,
                    "shortId": share.short_id,
                }),
            );
        }
        _ => {
            settings.insert("security".into(), json!("none"));
        }
    }
    match network {
        "ws" => {
            settings.insert(
                "wsSettings".into(),
                json!({
                    "path": if share.path.is_empty() { "/" } else { share.path.as_str() },
                    "headers": {"Host": if share.host_header.is_empty() { share.host.as_str() } else { share.host_header.as_str() }}
                }),
            );
        }
        "grpc" => {
            settings.insert(
                "grpcSettings".into(),
                json!({"serviceName": share.service_name}),
            );
        }
        "h2" => {
            settings.insert(
                "httpSettings".into(),
                json!({"path": share.path, "host": [if share.host_header.is_empty() { share.host.as_str() } else { share.host_header.as_str() }]}),
            );
        }
        _ => {}
    }
    Value::Object(settings)
}

fn split_remark(text: &str) -> (&str, String) {
    match text.split_once('#') {
        Some((body, remark)) => (body, percent_decode(remark)),
        None => (text, String::new()),
    }
}

fn split_authority(authority: &str) -> Result<(String, String, u16), String> {
    let (userinfo, hostport) = match authority.rfind('@') {
        Some(index) => (&authority[..index], &authority[index + 1..]),
        None => ("", authority),
    };
    let (host, port) = split_host_port(hostport)?;
    Ok((percent_decode(userinfo), host, port))
}

fn split_host_port(hostport: &str) -> Result<(String, u16), String> {
    let (host, port) = if let Some(rest) = hostport.strip_prefix('[') {
        let (host, rest) = rest
            .split_once(']')
            .ok_or_else(|| format!("invalid host {hostport}"))?;
        let port = rest
            .strip_prefix(':')
            .ok_or_else(|| format!("invalid host {hostport}"))?;
        (host.to_string(), port)
    } else {
        let (host, port) = hostport
            .rsplit_once(':')
            .ok_or_else(|| format!("link needs host:port, got {hostport}"))?;
        (host.to_string(), port)
    };
    let port = port
        .parse::<u16>()
        .ok()
        .filter(|port| *port != 0)
        .ok_or_else(|| format!("invalid port in {hostport}"))?;
    if host.is_empty() {
        return Err("link is missing a host".into());
    }
    Ok((host, port))
}

fn query_map(query: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        map.insert(percent_decode(key), percent_decode(value));
    }
    map
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let Ok(value) = u8::from_str_radix(
                std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or(""),
                16,
            ) {
                out.push(value);
                index += 3;
                continue;
            }
        }
        out.push(if bytes[index] == b'+' {
            b' '
        } else {
            bytes[index]
        });
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn decode_userinfo(userinfo: &str) -> Result<String, String> {
    if userinfo.contains(':') {
        return Ok(percent_decode(userinfo));
    }
    let bytes = b64_decode(&percent_decode(userinfo))?;
    String::from_utf8(bytes).map_err(|_| "Shadowsocks user info is not valid base64".into())
}

fn b64_decode(input: &str) -> Result<Vec<u8>, String> {
    use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
    use base64::Engine;
    let cleaned: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    for engine in [&STANDARD, &STANDARD_NO_PAD, &URL_SAFE, &URL_SAFE_NO_PAD] {
        if let Ok(bytes) = engine.decode(&cleaned) {
            return Ok(bytes);
        }
    }
    let padded = format!("{cleaned}{}", "=".repeat((4 - cleaned.len() % 4) % 4));
    URL_SAFE
        .decode(padded)
        .or_else(|_| STANDARD.decode(&cleaned))
        .map_err(|_| "base64 decode failed".to_string())
}

fn resolve_cached(
    endpoint: &str,
    cache: &mut HashMap<String, Ipv4Addr>,
) -> Result<Ipv4Addr, String> {
    let (host, port) = split_host_port(endpoint)?;
    let fresh = resolve_v4(&host, port);
    if let Ok(address) = fresh {
        cache.insert(endpoint.to_string(), address);
        return Ok(address);
    }
    cached_or(endpoint, cache, fresh)
}

fn cached_or(
    endpoint: &str,
    cache: &HashMap<String, Ipv4Addr>,
    fresh: Result<Ipv4Addr, String>,
) -> Result<Ipv4Addr, String> {
    match fresh {
        Ok(address) => Ok(address),
        Err(error) => cache.get(endpoint).copied().ok_or(error),
    }
}

fn resolve_v4(host: &str, port: u16) -> Result<Ipv4Addr, String> {
    if let Ok(address) = host.parse::<IpAddr>() {
        return match address {
            IpAddr::V4(address) => Ok(address),
            IpAddr::V6(_) => Err(format!(
                "endpoint {host} is IPv6; transparent redirect on this router is IPv4 only"
            )),
        };
    }
    let address = (host, port)
        .to_socket_addrs()
        .map_err(|error| format!("resolve xray endpoint {host}: {error}"))?
        .find_map(|address| match address.ip() {
            IpAddr::V4(address) => Some(address),
            IpAddr::V6(_) => None,
        });
    address.ok_or_else(|| format!("xray endpoint {host} returned no IPv4 address"))
}

fn find_binary() -> Option<String> {
    if let Ok(path) = std::env::var("ZTE_AGENT_XRAY") {
        if Path::new(&path).is_file() {
            return Some(path);
        }
    }
    BINARY_CANDIDATES
        .iter()
        .find(|path| Path::new(path).is_file())
        .map(|path| (*path).to_string())
}

fn install_redirect(server: Ipv4Addr) -> Result<(), String> {
    ensure_chain()?;
    run("iptables", &["-w", "2", "-t", "nat", "-F", CHAIN])?;
    let server = server.to_string();
    run(
        "iptables",
        &[
            "-w", "2", "-t", "nat", "-A", CHAIN, "-p", "tcp", "-d", &server, "-j", "RETURN",
        ],
    )?;
    for cidr in [
        "10.0.0.0/8",
        "172.16.0.0/12",
        "192.168.0.0/16",
        "127.0.0.0/8",
        "169.254.0.0/16",
    ] {
        run(
            "iptables",
            &[
                "-w", "2", "-t", "nat", "-A", CHAIN, "-p", "tcp", "-d", cidr, "-j", "RETURN",
            ],
        )?;
    }
    let port = REDIRECT_PORT.to_string();
    run(
        "iptables",
        &[
            "-w",
            "2",
            "-t",
            "nat",
            "-A",
            CHAIN,
            "-i",
            LAN_INTERFACE,
            "-p",
            "tcp",
            "-j",
            "REDIRECT",
            "--to-ports",
            &port,
        ],
    )?;
    if !succeeds(
        "iptables",
        &["-w", "2", "-t", "nat", "-C", "PREROUTING", "-j", CHAIN],
    ) {
        run(
            "iptables",
            &["-w", "2", "-t", "nat", "-I", "PREROUTING", "1", "-j", CHAIN],
        )?;
    }
    Ok(())
}

fn clear_redirect() {
    if succeeds(
        "iptables",
        &["-w", "2", "-t", "nat", "-C", "PREROUTING", "-j", CHAIN],
    ) {
        let _ = run(
            "iptables",
            &["-w", "2", "-t", "nat", "-D", "PREROUTING", "-j", CHAIN],
        );
    }
    if succeeds("iptables", &["-w", "2", "-t", "nat", "-S", CHAIN]) {
        let _ = run("iptables", &["-w", "2", "-t", "nat", "-F", CHAIN]);
        let _ = run("iptables", &["-w", "2", "-t", "nat", "-X", CHAIN]);
    }
}

fn ensure_chain() -> Result<(), String> {
    if succeeds("iptables", &["-w", "2", "-t", "nat", "-S", CHAIN]) {
        Ok(())
    } else {
        run("iptables", &["-w", "2", "-t", "nat", "-N", CHAIN])
    }
}

fn succeeds(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .output()
        .is_ok_and(|output| output.status.success())
}

fn run(program: &str, args: &[&str]) -> Result<(), String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("run {program}: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if detail.is_empty() {
            Err(format!("{program} exited with {}", output.status))
        } else {
            Err(format!("{program}: {detail}"))
        }
    }
}

fn load_profile() -> (Profile, Option<String>) {
    let Ok(text) = fs::read_to_string(PROFILE_PATH) else {
        return (Profile::default(), None);
    };
    match serde_json::from_str::<Profile>(&text) {
        Ok(profile) => match prepare(&profile.source) {
            Ok(_) => (profile, None),
            Err(error) => (profile, Some(error)),
        },
        Err(error) => (
            Profile::default(),
            Some(format!("saved Xray profile is unreadable: {error}")),
        ),
    }
}

fn save_profile(profile: &Profile) -> Result<(), String> {
    let bytes =
        serde_json::to_vec(profile).map_err(|error| format!("save Xray profile: {error}"))?;
    write_private(PROFILE_TEMP, &bytes)?;
    fs::rename(PROFILE_TEMP, PROFILE_PATH).map_err(|error| format!("commit Xray profile: {error}"))
}

fn write_private(path: &str, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = Path::new(path).parent() {
        fs::create_dir_all(parent).map_err(|error| format!("create {parent:?}: {error}"))?;
        let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
    }
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| format!("open {path}: {error}"))?;
    file.set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("protect {path}: {error}"))?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|error| format!("write {path}: {error}"))
}

fn wan_connected(event: &Value) -> bool {
    let value = event
        .get("status")
        .or_else(|| event.get("connect_status"))
        .or_else(|| event.get("data").and_then(|data| data.get("status")));
    match value {
        Some(Value::Bool(value)) => *value,
        Some(Value::Number(value)) => value.as_i64().is_some_and(|value| value != 0),
        Some(Value::String(value)) => {
            matches!(
                value.to_ascii_lowercase().as_str(),
                "1" | "up" | "connected" | "connect"
            )
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UUID: &str = "11111111-1111-1111-1111-111111111111";

    #[test]
    fn vless_reality_link_routes_private_ranges_direct_and_hides_the_id() {
        let link = format!(
            "vless://{UUID}@vpn.example.com:443?encryption=none&flow=xtls-rprx-vision&security=reality&sni=www.example.com&fp=chrome&pbk=PUBLICKEY&sid=abcd&type=tcp#Office"
        );
        let prepared = prepare(&link).unwrap();
        assert_eq!(prepared.summary.protocol, "vless");
        assert_eq!(prepared.summary.endpoint, "vpn.example.com:443");
        assert_eq!(prepared.summary.remark, "Office");
        assert!(prepared.summary.redirect);
        let text = prepared.runtime.to_string();
        assert!(text.contains(UUID));
        assert!(
            text.contains("\"protocol\":\"vless\"") || text.contains("\"protocol\": \"vless\"")
        );
        assert!(text.contains("10.0.0.0/8"));
        assert!(text.contains("xtls-rprx-vision"));
        assert!(text.contains("PUBLICKEY"));
        let public = json!({
            "protocol": prepared.summary.protocol,
            "endpoint": prepared.summary.endpoint,
            "remark": prepared.summary.remark,
        })
        .to_string();
        assert!(!public.contains(UUID), "{public}");
    }

    #[test]
    fn vmess_trojan_and_shadowsocks_links_parse() {
        let vmess = serde_json::json!({
            "v": "2",
            "ps": "home",
            "add": "vmess.example.com",
            "port": "443",
            "id": UUID,
            "aid": "0",
            "scy": "auto",
            "net": "ws",
            "path": "/ray",
            "host": "vmess.example.com",
            "tls": "tls"
        });
        use base64::Engine;
        let encoded = base64::engine::general_purpose::STANDARD.encode(vmess.to_string());
        let prepared = prepare(&format!("vmess://{encoded}")).unwrap();
        assert_eq!(prepared.summary.protocol, "vmess");
        assert_eq!(prepared.summary.endpoint, "vmess.example.com:443");
        assert_eq!(prepared.summary.remark, "home");
        assert!(
            prepared.runtime.to_string().contains("\"network\":\"ws\"")
                || prepared.runtime.to_string().contains("/ray")
        );

        let trojan = prepare(
            "trojan://secret@trojan.example.com:443?security=tls&sni=trojan.example.com#gate",
        )
        .unwrap();
        assert_eq!(trojan.summary.protocol, "trojan");
        assert_eq!(trojan.summary.endpoint, "trojan.example.com:443");
        assert!(!json!(trojan.summary.remark).to_string().contains("secret"));

        let user = base64::engine::general_purpose::STANDARD.encode("aes-256-gcm:secret");
        let shadowsocks = prepare(&format!("ss://{user}@ss.example.com:8388#box")).unwrap();
        assert_eq!(shadowsocks.summary.protocol, "shadowsocks");
        assert_eq!(shadowsocks.summary.endpoint, "ss.example.com:8388");
        let legacy = base64::engine::general_purpose::STANDARD
            .encode("aes-256-gcm:secret@ss.example.com:8388");
        let legacy = prepare(&format!("ss://{legacy}#box")).unwrap();
        assert_eq!(legacy.summary.endpoint, "ss.example.com:8388");
    }

    #[test]
    fn raw_json_is_accepted_and_external_is_refused() {
        let raw = r#"{"outbounds":[{"protocol":"freedom","settings":{}}]}"#;
        let prepared = prepare(raw).unwrap();
        assert!(!prepared.summary.redirect);
        assert_eq!(prepared.summary.protocol, "freedom");
        let external = r#"{"outbounds":[{"protocol":"external","settings":{"command":"reboot"}}]}"#;
        let error = prepare(external).unwrap_err();
        assert!(error.contains("external"), "{error}");
    }

    #[test]
    fn literal_endpoint_and_cache_do_not_need_dns() {
        assert_eq!(
            resolve_v4("203.0.113.9", 443).unwrap(),
            "203.0.113.9".parse::<Ipv4Addr>().unwrap()
        );
        let mut cache = HashMap::new();
        let endpoint = "vpn.example.com:443";
        let fresh: Result<Ipv4Addr, String> =
            Err("resolve xray endpoint vpn.example.com: Try again".into());
        assert!(cached_or(endpoint, &cache, fresh.clone()).is_err());
        cache.insert(endpoint.into(), "203.0.113.9".parse().unwrap());
        assert_eq!(
            cached_or(endpoint, &cache, fresh).unwrap(),
            "203.0.113.9".parse::<Ipv4Addr>().unwrap()
        );
    }
}
