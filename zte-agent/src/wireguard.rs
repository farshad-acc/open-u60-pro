//! Native WireGuard split-tunnel management for the U60 Linux kernel.
//!
//! The agent owns one fixed interface and two firewall chains. Imported
//! configurations never execute `wg-quick` hooks or shell fragments.

use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::process::Command;
use std::str::FromStr;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ipnet::IpNet;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use wireguard_control::{Backend, Device, DeviceUpdate, InterfaceName, Key, PeerConfigBuilder};

#[cfg(target_os = "linux")]
const BACKEND: Backend = Backend::Kernel;
#[cfg(not(target_os = "linux"))]
const BACKEND: Backend = Backend::Userspace;

const CONFIG_PATH: &str = "/data/local/tmp/wireguard_config.json";
const CONFIG_TEMP_PATH: &str = "/data/local/tmp/wireguard_config.json.tmp";
const INTERFACE: &str = "wg-u60";
const LAN_INTERFACE: &str = "br-lan";
const FORWARD_CHAIN: &str = "OPENU60_WG_FORWARD";
const NAT_CHAIN: &str = "OPENU60_WG_NAT";
const MSS_CHAIN: &str = "OPENU60_WG_MSS";
const MAX_CONFIG_BYTES: usize = 64 * 1024;
const MAX_PEERS: usize = 16;
const MAX_ALLOWED_IPS: usize = 64;
const RUNTIME_PATH: &str = "/data/local/tmp/wireguard_runtime.json";
const RUNTIME_TEMP_PATH: &str = "/data/local/tmp/wireguard_runtime.json.tmp";
const WG_DNS_PATH: &str = "/tmp/dnsmasq.d/wireguard-dns.conf";
const DOH_DNS_PATH: &str = "/tmp/dnsmasq.d/doh.conf";
const RETRY_MIN: Duration = Duration::from_secs(2);
const RETRY_MAX: Duration = Duration::from_secs(60);
/// RFC1918 blocks a broad AllowedIP can swallow. Carrier DNS on this
/// firmware lives in 10.0.0.0/8 (10.255.255.254, 10.10.10.10).
const PRIVATE_V4: [&str; 3] = ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"];

/// Create, inspect and remove an unconfigured interface through the same
/// generic-netlink backend used in production. Existing interfaces are never
/// touched. This is intentionally a CLI-only installation diagnostic.
pub fn cli_smoke() -> i32 {
    const SMOKE_INTERFACE: &str = "wg-u60-smoke";
    let interface = match InterfaceName::from_str(SMOKE_INTERFACE) {
        Ok(interface) => interface,
        Err(error) => {
            eprintln!("wireguard smoke: invalid interface name: {error}");
            return 2;
        }
    };
    if Device::get(&interface, BACKEND).is_ok() {
        eprintln!("wireguard smoke: {SMOKE_INTERFACE} already exists; nothing changed");
        return 3;
    }
    if let Err(error) = DeviceUpdate::new().apply(&interface, BACKEND) {
        eprintln!("wireguard smoke: create failed: {error}");
        return 4;
    }
    let created = Device::get(&interface, BACKEND);
    let deleted = created
        .as_ref()
        .map_err(ToString::to_string)
        .and_then(|device| device.clone().delete().map_err(|error| error.to_string()));
    match (created, deleted) {
        (Ok(_), Ok(())) => {
            println!("wireguard kernel netlink smoke test passed");
            0
        }
        (Err(error), _) => {
            let _ = Command::new("ip")
                .args(["link", "delete", "dev", SMOKE_INTERFACE])
                .output();
            eprintln!("wireguard smoke: inspect failed: {error}");
            5
        }
        (_, Err(error)) => {
            eprintln!("wireguard smoke: cleanup failed: {error}");
            6
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Config {
    enabled: bool,
    private_key: String,
    addresses: Vec<String>,
    dns: Vec<String>,
    mtu: u16,
    listen_port: Option<u16>,
    peers: Vec<Peer>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Peer {
    name: String,
    public_key: String,
    preshared_key: Option<String>,
    endpoint: String,
    allowed_ips: Vec<String>,
    persistent_keepalive: Option<u16>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: false,
            private_key: String::new(),
            addresses: Vec::new(),
            dns: Vec::new(),
            mtu: 1280,
            listen_port: None,
            peers: Vec::new(),
        }
    }
}

impl Config {
    fn validate(&self) -> Result<(), String> {
        let private = parse_key(&self.private_key, "interface private key")?;
        if private == Key::zero() {
            return Err("interface private key cannot be all zeroes".into());
        }
        if self.addresses.is_empty() {
            return Err("the WireGuard interface needs at least one Address".into());
        }
        if self.addresses.len() > 8 {
            return Err("at most 8 interface addresses are supported".into());
        }
        for address in &self.addresses {
            parse_network(address, "interface address")?;
        }
        if !(1280..=1500).contains(&self.mtu) {
            return Err("MTU must be between 1280 and 1500".into());
        }
        if self.peers.is_empty() {
            return Err("the configuration needs at least one [Peer]".into());
        }
        if self.peers.len() > MAX_PEERS {
            return Err(format!("at most {MAX_PEERS} peers are supported"));
        }

        let local_public = private.get_public();
        let mut public_keys = HashSet::new();
        let mut route_owners: HashMap<IpNet, &str> = HashMap::new();
        for peer in &self.peers {
            let public = parse_key(&peer.public_key, &format!("{} public key", peer.name))?;
            if public == local_public {
                return Err(format!("{} uses the interface's own public key", peer.name));
            }
            if !public_keys.insert(public.to_base64()) {
                return Err(format!("{} repeats a peer public key", peer.name));
            }
            if let Some(key) = peer.preshared_key.as_deref() {
                parse_key(key, &format!("{} preshared key", peer.name))?;
            }
            parse_endpoint(&peer.endpoint)?;
            if peer.allowed_ips.is_empty() {
                return Err(format!("{} needs at least one AllowedIPs route", peer.name));
            }
            if peer.allowed_ips.len() > MAX_ALLOWED_IPS {
                return Err(format!(
                    "{} has more than {MAX_ALLOWED_IPS} AllowedIPs routes",
                    peer.name
                ));
            }
            for route in &peer.allowed_ips {
                let network = parse_network(route, &format!("{} AllowedIPs", peer.name))?;
                reject_unsafe_route(network)?;
                if let Some(owner) = route_owners.insert(network, &peer.name) {
                    return Err(format!(
                        "route {network} is assigned to both {owner} and {}",
                        peer.name
                    ));
                }
            }
        }
        Ok(())
    }

    fn load(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path)
            .map_err(|error| format!("read saved WireGuard configuration: {error}"))?;
        let config: Self = serde_json::from_str(&text)
            .map_err(|error| format!("parse saved WireGuard configuration: {error}"))?;
        config.validate()?;
        Ok(config)
    }

    fn save(&self, path: &Path, temp_path: &Path) -> Result<(), String> {
        let text = serde_json::to_vec(self)
            .map_err(|error| format!("serialize WireGuard configuration: {error}"))?;
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(temp_path)
            .map_err(|error| format!("open temporary WireGuard configuration: {error}"))?;
        file.set_permissions(fs::Permissions::from_mode(0o600))
            .map_err(|error| format!("protect WireGuard configuration: {error}"))?;
        file.write_all(&text)
            .and_then(|()| file.sync_all())
            .map_err(|error| format!("write WireGuard configuration: {error}"))?;
        fs::rename(temp_path, path)
            .map_err(|error| format!("commit WireGuard configuration: {error}"))
    }
}

struct State {
    config: Config,
    active: bool,
    last_error: Option<String>,
    dns_applied: bool,
    dns_note: Option<String>,
    endpoints: HashMap<String, SocketAddr>,
    carrier_dns: Vec<IpAddr>,
    exceptions: Vec<IpNet>,
}

struct ApplyOutcome {
    dns_applied: bool,
    dns_note: Option<String>,
    exceptions: Vec<IpNet>,
}

struct ApplyFailure {
    message: String,
    torn_down: bool,
}

pub struct WireGuardManager {
    state: Mutex<State>,
    /// One apply at a time. The WAN retry thread and an import share it.
    apply_lock: Mutex<()>,
}

impl WireGuardManager {
    pub fn new() -> Self {
        let (config, last_error) = if Path::new(CONFIG_PATH).exists() {
            match Config::load(Path::new(CONFIG_PATH)) {
                Ok(config) => (config, None),
                Err(error) => (Config::default(), Some(error)),
            }
        } else {
            (Config::default(), None)
        };
        let (endpoints, carrier_dns) = load_runtime();
        Self {
            state: Mutex::new(State {
                config,
                active: false,
                last_error,
                dns_applied: false,
                dns_note: None,
                endpoints,
                carrier_dns,
                exceptions: Vec::new(),
            }),
            apply_lock: Mutex::new(()),
        }
    }

    /// Apply the saved state at startup and rebuild it after a WAN event so
    /// endpoint DNS and the carrier route cannot remain tied to an old bearer.
    /// A failed apply retries with backoff instead of waiting for another WAN
    /// event: carrier DNS is unreachable while the tunnel routes are up, so
    /// the next reconnect often never arrives.
    pub fn start(self: &Arc<Self>, wan_events: mpsc::Receiver<Value>) {
        let manager = Arc::clone(self);
        crate::system::spawn_named("wireguard", move || {
            let mut pending = manager.reconcile("startup").is_err() && manager.enabled();
            let mut delay = RETRY_MIN;
            loop {
                let received = if pending {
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
                let run = match &received {
                    Some(event) if !wan_connected(event) => {
                        pending = false;
                        delay = RETRY_MIN;
                        false
                    }
                    Some(_) => manager.enabled(),
                    None => pending && manager.enabled(),
                };
                if !run {
                    continue;
                }
                let reason = if received.is_some() {
                    "WAN reconnect"
                } else {
                    "WAN reconnect retry"
                };
                match manager.reconcile(reason) {
                    Ok(()) => {
                        pending = false;
                        delay = RETRY_MIN;
                    }
                    Err(_) => {
                        pending = manager.enabled();
                        delay = next_backoff(delay);
                    }
                }
            }
        });
    }

    /// Rebuild the tunnel after split-Wi-Fi routing changes. A disabled
    /// tunnel is left down.
    /// Point the first peer at `endpoint` (`host:port`) and bring the tunnel
    /// back up. The private key stays in the config file and is not logged.
    pub fn rotate_endpoint(&self, endpoint: &str) -> Result<(), String> {
        if !endpoint.contains(':') || endpoint.len() > 200 {
            return Err("endpoint must be host:port".into());
        }
        let config = {
            let mut guard = self
                .state
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            if guard.config.peers.is_empty() {
                return Err("no WireGuard peer to rotate".into());
            }
            guard.config.peers[0].endpoint = endpoint.to_string();
            let config = guard.config.clone();
            config
                .save(Path::new(CONFIG_PATH), Path::new(CONFIG_TEMP_PATH))?;
            config
        };
        if config.enabled {
            self.apply_with_cache(&config)?;
        }
        Ok(())
    }

    pub fn reapply(&self) -> Result<(), String> {
        let config = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .config
            .clone();
        if !config.enabled {
            return Ok(());
        }
        self.apply_with_cache(&config)
    }

    fn enabled(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .config
            .enabled
    }

    fn reconcile(&self, reason: &str) -> Result<(), String> {
        let config = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .config
            .clone();
        match self.apply_with_cache(&config) {
            Ok(()) => {
                let mut state = self
                    .state
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner());
                state.active = config.enabled;
                state.last_error = None;
                Ok(())
            }
            Err(error) => {
                eprintln!("[wireguard] {reason} apply failed: {error}");
                Err(error)
            }
        }
    }

    fn replace(&self, next: Config) -> Result<(), UpdateError> {
        next.validate().map_err(UpdateError::Invalid)?;
        let previous = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .config
            .clone();

        if let Err(error) = self.apply_with_cache(&next) {
            let rollback = self.apply_with_cache(&previous).err();
            self.record_failure(&previous, &error, rollback.as_deref());
            return Err(UpdateError::Apply(with_rollback(error, rollback)));
        }
        if let Err(error) = next.save(Path::new(CONFIG_PATH), Path::new(CONFIG_TEMP_PATH)) {
            let rollback = self.apply_with_cache(&previous).err();
            self.record_failure(&previous, &error, rollback.as_deref());
            return Err(UpdateError::Apply(with_rollback(error, rollback)));
        }

        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        state.config = next.clone();
        state.active = next.enabled;
        state.last_error = None;
        Ok(())
    }

    fn set_enabled(&self, enabled: bool) -> Result<(), UpdateError> {
        let mut next = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .config
            .clone();
        if next.private_key.is_empty() {
            return Err(UpdateError::Invalid(
                "import a WireGuard configuration before enabling the tunnel".into(),
            ));
        }
        next.enabled = enabled;
        self.replace(next)
    }

    fn record_failure(&self, previous: &Config, error: &str, rollback: Option<&str>) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        state.active = previous.enabled && rollback.is_none();
        state.last_error = Some(match rollback {
            Some(rollback) => format!("{error}; rollback also failed: {rollback}"),
            None => error.to_string(),
        });
    }

    fn apply_with_cache(&self, config: &Config) -> Result<(), String> {
        let _apply = self
            .apply_lock
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let (mut endpoints, mut carrier_dns, previous) = {
            let state = self
                .state
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            (
                state.endpoints.clone(),
                state.carrier_dns.clone(),
                state.exceptions.clone(),
            )
        };
        let result = apply_tunnel(config, &mut endpoints, &mut carrier_dns, &previous);
        {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            state.endpoints = endpoints.clone();
            state.carrier_dns = carrier_dns.clone();
            match &result {
                Ok(outcome) => {
                    state.dns_applied = outcome.dns_applied;
                    state.dns_note = outcome.dns_note.clone();
                    state.exceptions = outcome.exceptions.clone();
                    if !config.enabled {
                        state.active = false;
                    }
                }
                Err(failure) if failure.torn_down => {
                    state.dns_applied = false;
                    state.dns_note = None;
                    state.exceptions.clear();
                    state.active = false;
                    state.last_error = Some(failure.message.clone());
                }
                Err(failure) => {
                    state.last_error = Some(failure.message.clone());
                }
            }
        }
        persist_runtime(&endpoints, &carrier_dns);
        result.map(|_| ()).map_err(|failure| failure.message)
    }

    fn status(&self) -> Value {
        let state = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        public_status(
            &state.config,
            state.active,
            state.last_error.clone(),
            state.dns_applied,
            state.dns_note.clone(),
            &state.exceptions,
            &state.endpoints,
        )
    }
}

#[derive(Debug)]
enum UpdateError {
    Invalid(String),
    Apply(String),
}

#[derive(Deserialize)]
struct ImportRequest {
    config: String,
    #[serde(default)]
    enabled: bool,
}

pub fn status(manager: &WireGuardManager) -> (u16, Value) {
    (200, json!({"ok": true, "data": manager.status()}))
}

pub fn import(manager: &WireGuardManager, body: &[u8]) -> (u16, Value) {
    let request: ImportRequest = match serde_json::from_slice(body) {
        Ok(request) => request,
        Err(_) => {
            return (
                400,
                json!({"ok": false, "error": "config and enabled are required"}),
            )
        }
    };
    let mut config = match parse_ini(&request.config) {
        Ok(config) => config,
        Err(error) => return (400, json!({"ok": false, "error": error})),
    };
    config.enabled = request.enabled;
    update_response(manager, manager.replace(config))
}

pub fn enable(manager: &WireGuardManager) -> (u16, Value) {
    update_response(manager, manager.set_enabled(true))
}

pub fn disable(manager: &WireGuardManager) -> (u16, Value) {
    update_response(manager, manager.set_enabled(false))
}

fn update_response(manager: &WireGuardManager, result: Result<(), UpdateError>) -> (u16, Value) {
    match result {
        Ok(()) => status(manager),
        Err(UpdateError::Invalid(error)) => (400, json!({"ok": false, "error": error})),
        Err(UpdateError::Apply(error)) => (503, json!({"ok": false, "error": error})),
    }
}

fn parse_ini(text: &str) -> Result<Config, String> {
    if text.len() > MAX_CONFIG_BYTES {
        return Err(format!(
            "WireGuard configuration exceeds {MAX_CONFIG_BYTES} bytes"
        ));
    }
    let mut config = Config::default();
    let mut section = Section::None;
    for (line_index, raw) in text.lines().enumerate() {
        let line_number = line_index + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.eq_ignore_ascii_case("[Interface]") {
            if !matches!(section, Section::None) {
                return Err(format!(
                    "line {line_number}: [Interface] must appear once and first"
                ));
            }
            section = Section::Interface;
            continue;
        }
        if line.eq_ignore_ascii_case("[Peer]") {
            if matches!(section, Section::None) {
                return Err(format!(
                    "line {line_number}: [Interface] must appear before [Peer]"
                ));
            }
            if config.peers.len() >= MAX_PEERS {
                return Err(format!("at most {MAX_PEERS} peers are supported"));
            }
            config.peers.push(Peer {
                name: format!("Peer {}", config.peers.len() + 1),
                public_key: String::new(),
                preshared_key: None,
                endpoint: String::new(),
                allowed_ips: Vec::new(),
                persistent_keepalive: None,
            });
            section = Section::Peer(config.peers.len() - 1);
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .map(|(key, value)| (key.trim(), value.trim()))
            .ok_or_else(|| format!("line {line_number}: expected Key = value"))?;
        if value.is_empty() {
            return Err(format!("line {line_number}: {key} cannot be empty"));
        }
        match section {
            Section::None => return Err(format!("line {line_number}: add [Interface] first")),
            Section::Interface => parse_interface_line(&mut config, key, value, line_number)?,
            Section::Peer(index) => {
                parse_peer_line(&mut config.peers[index], key, value, line_number)?
            }
        }
    }
    if matches!(section, Section::None) {
        return Err("configuration is missing [Interface]".into());
    }
    config.validate()?;
    for peer in &mut config.peers {
        if peer.persistent_keepalive.is_none() {
            peer.persistent_keepalive = Some(25);
        }
    }
    Ok(config)
}

#[derive(Clone, Copy)]
enum Section {
    None,
    Interface,
    Peer(usize),
}

fn parse_interface_line(
    config: &mut Config,
    key: &str,
    value: &str,
    line: usize,
) -> Result<(), String> {
    match key.to_ascii_lowercase().as_str() {
        "privatekey" => set_once(&mut config.private_key, value, "PrivateKey", line),
        "address" => {
            config.addresses.extend(split_list(value));
            Ok(())
        }
        "dns" => {
            config.dns.extend(split_list(value));
            Ok(())
        }
        "mtu" => {
            config.mtu = value
                .parse()
                .map_err(|_| format!("line {line}: MTU must be a number"))?;
            Ok(())
        }
        "listenport" => {
            config.listen_port = Some(
                value
                    .parse::<u16>()
                    .ok()
                    .filter(|port| *port != 0)
                    .ok_or_else(|| format!("line {line}: ListenPort must be 1-65535"))?,
            );
            Ok(())
        }
        "table" | "preup" | "postup" | "predown" | "postdown" | "saveconfig" => Err(format!(
            "line {line}: {key} is not accepted; the U60 agent owns routes and never executes hook commands"
        )),
        _ => Err(format!("line {line}: unsupported [Interface] key {key}")),
    }
}

fn parse_peer_line(peer: &mut Peer, key: &str, value: &str, line: usize) -> Result<(), String> {
    match key.to_ascii_lowercase().as_str() {
        "publickey" => set_once(&mut peer.public_key, value, "PublicKey", line),
        "presharedkey" => {
            if peer.preshared_key.is_some() {
                return Err(format!("line {line}: PresharedKey appears more than once"));
            }
            peer.preshared_key = Some(value.to_string());
            Ok(())
        }
        "endpoint" => set_once(&mut peer.endpoint, value, "Endpoint", line),
        "allowedips" => {
            peer.allowed_ips.extend(split_list(value));
            Ok(())
        }
        "persistentkeepalive" => {
            peer.persistent_keepalive = Some(
                value
                    .parse()
                    .map_err(|_| format!("line {line}: PersistentKeepalive must be 0-65535"))?,
            );
            Ok(())
        }
        _ => Err(format!("line {line}: unsupported [Peer] key {key}")),
    }
}

fn set_once(target: &mut String, value: &str, key: &str, line: usize) -> Result<(), String> {
    if !target.is_empty() {
        return Err(format!("line {line}: {key} appears more than once"));
    }
    *target = value.to_string();
    Ok(())
}

fn split_list(value: &str) -> impl Iterator<Item = String> + '_ {
    value
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
}

fn parse_key(value: &str, label: &str) -> Result<Key, String> {
    Key::from_base64(value.trim())
        .map_err(|_| format!("{label} must be a 32-byte base64 WireGuard key"))
}

fn parse_network(value: &str, label: &str) -> Result<IpNet, String> {
    value
        .trim()
        .parse()
        .map_err(|_| format!("invalid {label}: {value}"))
}

fn parse_endpoint(value: &str) -> Result<(), String> {
    let (host, port) = endpoint_parts(value)?;
    if host.is_empty() || port.parse::<u16>().ok().filter(|port| *port != 0).is_none() {
        return Err(format!("invalid WireGuard endpoint: {value}"));
    }
    Ok(())
}

fn endpoint_parts(value: &str) -> Result<(&str, &str), String> {
    if let Some(rest) = value.strip_prefix('[') {
        let (host, rest) = rest
            .split_once(']')
            .ok_or_else(|| format!("invalid WireGuard endpoint: {value}"))?;
        let port = rest
            .strip_prefix(':')
            .ok_or_else(|| format!("invalid WireGuard endpoint: {value}"))?;
        return Ok((host, port));
    }
    value
        .rsplit_once(':')
        .ok_or_else(|| format!("WireGuard endpoint needs host:port: {value}"))
}

fn reject_unsafe_route(network: IpNet) -> Result<(), String> {
    if network.prefix_len() == 0 {
        return Err(format!(
            "default route {network} is blocked in the safe split-tunnel release"
        ));
    }
    match network.network() {
        IpAddr::V4(address)
            if address.is_loopback() || address.is_multicast() || address.is_link_local() =>
        {
            Err(format!("unsafe WireGuard route: {network}"))
        }
        IpAddr::V6(address)
            if address.is_loopback()
                || address.is_multicast()
                || address.is_unicast_link_local() =>
        {
            Err(format!("unsafe WireGuard route: {network}"))
        }
        _ => Ok(()),
    }
}

fn resolve_endpoint(endpoint: &str) -> Result<SocketAddr, String> {
    let resolved = endpoint
        .to_socket_addrs()
        .map_err(|error| format!("resolve WireGuard endpoint {endpoint}: {error}"))?
        .collect::<Vec<_>>();
    resolved
        .iter()
        .copied()
        .find(SocketAddr::is_ipv4)
        .or_else(|| resolved.first().copied())
        .ok_or_else(|| format!("WireGuard endpoint {endpoint} returned no address"))
}

fn resolve_with_cache(
    endpoint: &str,
    cache: &mut HashMap<String, SocketAddr>,
) -> Result<SocketAddr, String> {
    resolve_with(endpoint, cache, resolve_endpoint)
}

fn resolve_with<F>(
    endpoint: &str,
    cache: &mut HashMap<String, SocketAddr>,
    resolve: F,
) -> Result<SocketAddr, String>
where
    F: FnOnce(&str) -> Result<SocketAddr, String>,
{
    match resolve(endpoint) {
        Ok(address) => {
            cache.insert(endpoint.to_string(), address);
            Ok(address)
        }
        Err(error) => match cache.get(endpoint).copied() {
            Some(cached) => {
                eprintln!("[wireguard] resolve {endpoint} failed ({error}); using cached {cached}");
                Ok(cached)
            }
            None => Err(error),
        },
    }
}

fn next_backoff(current: Duration) -> Duration {
    current.saturating_mul(2).clamp(RETRY_MIN, RETRY_MAX)
}

/// Hot restart leaves the previous process's kernel routes in place. Those
/// routes still point carrier DNS into `wg-u60` after the process is gone, so
/// the endpoint lookup must not run until that tunnel is gone and the bypass
/// routes are installed. A cached address covers a lookup that still fails.
fn apply_tunnel(
    config: &Config,
    endpoints: &mut HashMap<String, SocketAddr>,
    carrier_dns: &mut Vec<IpAddr>,
    previous: &[IpNet],
) -> Result<ApplyOutcome, ApplyFailure> {
    if !config.enabled {
        clear_owned_state().map_err(|message| ApplyFailure {
            message,
            torn_down: true,
        })?;
        delete_routes(previous);
        remove_dns_snippet_best_effort();
        release_lan_ipv6("wg");
        crate::sleep_hold::sync(crate::sleep_hold::xray_config_enabled());
        return Ok(ApplyOutcome {
            dns_applied: false,
            dns_note: None,
            exceptions: Vec::new(),
        });
    }
    config.validate().map_err(|message| ApplyFailure {
        message,
        torn_down: false,
    })?;
    // Learn resolvers while the old routes are still visible, then drop the
    // tunnel before asking DNS for the endpoint. The WAN gateway is read
    // after that drop, because a live tunnel hides the carrier default route.
    observe_carrier_dns(carrier_dns);
    let lan = read_lan_prefix();
    let plan = bypass_plan(config, carrier_dns, lan);
    clear_owned_state().map_err(|message| ApplyFailure {
        message,
        torn_down: true,
    })?;
    delete_routes(previous);
    // ifup after auto-sleep often installs the default route a moment later.
    // Poll here so this attempt can continue, and leave torn_down set so the
    // wireguard thread retries at 2s (doubling up to 60s) instead of waiting
    // for another WAN event.
    let wan = if plan.wan.is_empty() {
        read_wan_path()
    } else {
        read_wan_path().or_else(poll_wan_path)
    };
    if !plan.wan.is_empty() && wan.is_none() {
        return Err(ApplyFailure {
            message: "WAN gateway is not known yet; carrier DNS would be unreachable through the tunnel. Try again".into(),
            torn_down: true,
        });
    }
    let mut installed = Vec::new();
    if let Err(error) = install_bypass(&plan, wan.as_ref(), &mut installed) {
        delete_routes(&installed);
        return Err(ApplyFailure {
            message: error,
            torn_down: true,
        });
    }
    let mut resolved = Vec::with_capacity(config.peers.len());
    for peer in &config.peers {
        match resolve_with_cache(&peer.endpoint, endpoints) {
            Ok(address) => resolved.push(address),
            Err(message) => {
                return Err(ApplyFailure {
                    message,
                    torn_down: true,
                });
            }
        }
    }
    if let Err(error) = bring_up(config, &resolved) {
        let _ = clear_owned_state();
        return Err(ApplyFailure {
            message: error,
            torn_down: true,
        });
    }
    // Tunnel routes are broader. Refresh the bypasses so carrier DNS and the
    // LAN stay on the WAN after `bring_up`.
    if let Err(error) = install_bypass(&plan, wan.as_ref(), &mut Vec::new()) {
        eprintln!("[wireguard] carrier DNS bypass refresh failed: {error}");
    }
    hold_lan_ipv6("wg");
    crate::sleep_hold::sync(true);
    crate::wifi_split::refresh();
    match apply_dns_snippet(&config.dns) {
        Ok(DnsApply::Applied) => Ok(ApplyOutcome {
            dns_applied: true,
            dns_note: None,
            exceptions: installed,
        }),
        Ok(DnsApply::Skipped) => Ok(ApplyOutcome {
            dns_applied: false,
            dns_note: None,
            exceptions: installed,
        }),
        Ok(DnsApply::Blocked(note)) => Ok(ApplyOutcome {
            dns_applied: false,
            dns_note: Some(note),
            exceptions: installed,
        }),
        Err(error) => {
            // The tunnel and the carrier-DNS exceptions are already in place,
            // so LAN clients can still resolve. Flapping the tunnel to retry
            // a dnsmasq reload would drop that path.
            eprintln!("[wireguard] DNS apply failed: {error}");
            Ok(ApplyOutcome {
                dns_applied: false,
                dns_note: Some(error),
                exceptions: installed,
            })
        }
    }
}

fn bring_up(config: &Config, resolved: &[SocketAddr]) -> Result<(), String> {
    let interface = InterfaceName::from_str(INTERFACE)
        .map_err(|error| format!("invalid WireGuard interface name: {error}"))?;
    let private = parse_key(&config.private_key, "interface private key")?;
    let mut update = DeviceUpdate::new().set_private_key(private).replace_peers();
    update = match config.listen_port {
        Some(port) => update.set_listen_port(port),
        None => update.randomize_listen_port(),
    };
    let lan_address = crate::ubus::uci_get("network.lan.ipaddr")
        .ok()
        .and_then(|value| value.parse::<IpAddr>().ok());
    for (peer, endpoint) in config.peers.iter().zip(resolved.iter().copied()) {
        let public = parse_key(&peer.public_key, &format!("{} public key", peer.name))?;
        let mut builder = PeerConfigBuilder::new(&public)
            .set_endpoint(endpoint)
            .replace_allowed_ips();
        if let Some(key) = peer.preshared_key.as_deref() {
            builder =
                builder.set_preshared_key(parse_key(key, &format!("{} preshared key", peer.name))?);
        }
        if let Some(interval) = peer.persistent_keepalive.filter(|value| *value != 0) {
            builder = builder.set_persistent_keepalive_interval(interval);
        }
        for route in &peer.allowed_ips {
            let network = parse_network(route, &format!("{} AllowedIPs", peer.name))?;
            if network.contains(&endpoint.ip()) {
                return Err(format!(
                    "{} route {network} contains its own endpoint {}; this would loop the tunnel",
                    peer.name,
                    endpoint.ip()
                ));
            }
            if lan_address.is_some_and(|address| network.contains(&address)) {
                return Err(format!(
                    "{} route {network} contains the U60 LAN address; this would make the console unreachable",
                    peer.name
                ));
            }
            builder = builder.add_allowed_ip(network.network(), network.prefix_len());
        }
        update = update.add_peer(builder);
    }
    update
        .apply(&interface, BACKEND)
        .map_err(|error| format!("configure kernel WireGuard interface: {error}"))?;
    configure_interface(config)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct WanPath {
    gateway: Option<String>,
    device: Option<String>,
}

struct BypassPlan {
    wan: Vec<IpNet>,
    lan: Vec<IpNet>,
}

enum DnsApply {
    Applied,
    Skipped,
    Blocked(String),
}

fn bypass_plan(config: &Config, carrier_dns: &[IpAddr], lan: Option<IpNet>) -> BypassPlan {
    let mut wan = Vec::new();
    for address in carrier_dns {
        if address.is_loopback() || address.is_unspecified() {
            continue;
        }
        let host = IpNet::from(*address);
        if allowed_contains(config, host) {
            wan.push(host);
        }
    }
    for block in PRIVATE_V4 {
        let Ok(block) = block.parse::<IpNet>() else {
            continue;
        };
        if allowed_strictly_covers(config, block) && !tunnel_needs(config, block) {
            wan.push(block);
        }
    }
    wan = dedup_broader(wan);
    let mut lan_routes = Vec::new();
    if let Some(lan) = lan {
        let swallowed = wan.iter().any(|net| *net != lan && net.contains(&lan))
            || allowed_strictly_covers(config, lan);
        if swallowed {
            lan_routes.push(lan);
        }
    }
    BypassPlan {
        wan,
        lan: lan_routes,
    }
}

fn allowed_contains(config: &Config, network: IpNet) -> bool {
    allowed_networks(config).any(|route| route.contains(&network))
}

fn allowed_strictly_covers(config: &Config, network: IpNet) -> bool {
    allowed_networks(config)
        .any(|route| route.prefix_len() < network.prefix_len() && route.contains(&network))
}

fn allowed_networks(config: &Config) -> impl Iterator<Item = IpNet> + '_ {
    config.peers.iter().flat_map(|peer| {
        peer.allowed_ips
            .iter()
            .filter_map(|route| parse_network(route, "AllowedIPs").ok())
    })
}

/// A private block stays inside the tunnel when the profile needs an address
/// in it (the DNS= server, or a narrower AllowedIP). The interface address is
/// a connected /32 and does not by itself keep the whole block.
fn tunnel_needs(config: &Config, block: IpNet) -> bool {
    let dns_inside = config.dns.iter().any(|server| {
        server
            .parse::<IpAddr>()
            .is_ok_and(|address| block.contains(&address))
    });
    if dns_inside {
        return true;
    }
    allowed_networks(config).any(|route| route != block && block.contains(&route))
}

fn dedup_broader(mut networks: Vec<IpNet>) -> Vec<IpNet> {
    networks.sort_by_key(|network| network.prefix_len());
    let mut kept = Vec::new();
    for network in networks {
        if kept
            .iter()
            .any(|broader: &IpNet| broader.contains(&network))
        {
            continue;
        }
        kept.push(network);
    }
    kept
}

fn nameservers_in(text: &str) -> Vec<IpAddr> {
    let mut found = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.trim().strip_prefix("nameserver") else {
            continue;
        };
        push_ip_words(&mut found, rest);
    }
    found
}

fn push_ip_words(found: &mut Vec<IpAddr>, text: &str) {
    for word in text.split(|c: char| c.is_whitespace() || c == ',') {
        let Ok(address) = word.parse::<IpAddr>() else {
            continue;
        };
        if address.is_loopback() || address.is_unspecified() || found.contains(&address) {
            continue;
        }
        found.push(address);
    }
}

fn observe_carrier_dns(cache: &mut Vec<IpAddr>) {
    for path in [
        "/etc/resolv.conf",
        "/tmp/resolv.conf.auto",
        "/tmp/resolv.conf.d/resolv.conf.auto",
        "/var/resolv.conf.auto",
    ] {
        if let Ok(text) = fs::read_to_string(path) {
            for address in nameservers_in(&text) {
                if !cache.contains(&address) {
                    cache.push(address);
                }
            }
        }
    }
    if let Ok(value) = crate::ubus::uci_get("network.wan.dns") {
        push_ip_words(cache, &value);
    }
}

fn read_wan_path() -> Option<WanPath> {
    let output = Command::new("ip")
        .args(["route", "show", "default"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_default_route(&String::from_utf8_lossy(&output.stdout))
}

fn parse_default_route(text: &str) -> Option<WanPath> {
    for line in text.lines() {
        let line = line.trim();
        if !line.starts_with("default") {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        let mut gateway = None;
        let mut device = None;
        let mut index = 0;
        while index < parts.len() {
            match parts[index] {
                "via" if index + 1 < parts.len() => {
                    gateway = Some(parts[index + 1].to_string());
                    index += 2;
                }
                "dev" if index + 1 < parts.len() => {
                    device = Some(parts[index + 1].to_string());
                    index += 2;
                }
                _ => index += 1,
            }
        }
        if device.as_deref() == Some(INTERFACE) {
            continue;
        }
        if gateway.is_some() || device.is_some() {
            return Some(WanPath { gateway, device });
        }
    }
    None
}

fn read_lan_prefix() -> Option<IpNet> {
    let address = crate::ubus::uci_get("network.lan.ipaddr").ok()?;
    let mask = crate::ubus::uci_get("network.lan.netmask").ok()?;
    let address: IpAddr = address.parse().ok()?;
    let mask: IpAddr = mask.parse().ok()?;
    IpNet::with_netmask(address, mask)
        .ok()
        .map(|network| network.trunc())
}

fn install_bypass(
    plan: &BypassPlan,
    wan: Option<&WanPath>,
    installed: &mut Vec<IpNet>,
) -> Result<(), String> {
    for prefix in &plan.lan {
        let dest = prefix.to_string();
        run_required(
            "ip",
            &[
                "route",
                "replace",
                &dest,
                "dev",
                LAN_INTERFACE,
                "metric",
                "10",
            ],
        )?;
        installed.push(*prefix);
    }
    if plan.wan.is_empty() {
        return Ok(());
    }
    let wan = wan.ok_or_else(|| {
        "WAN gateway is not known yet; carrier DNS would be unreachable through the tunnel. Try again"
            .to_string()
    })?;
    if wan.gateway.is_none() && wan.device.is_none() {
        return Err(
            "WAN gateway is not known yet; carrier DNS would be unreachable through the tunnel. Try again"
                .into(),
        );
    }
    for prefix in &plan.wan {
        let dest = prefix.to_string();
        let mut args = vec!["route".to_string(), "replace".to_string(), dest];
        if let Some(gateway) = &wan.gateway {
            args.push("via".into());
            args.push(gateway.clone());
        }
        if let Some(device) = &wan.device {
            args.push("dev".into());
            args.push(device.clone());
        }
        args.push("metric".into());
        args.push("10".into());
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        run_required("ip", &refs)?;
        installed.push(*prefix);
    }
    Ok(())
}

fn delete_routes(prefixes: &[IpNet]) {
    for prefix in prefixes {
        let dest = prefix.to_string();
        let _ = Command::new("ip").args(["route", "del", &dest]).output();
    }
}

fn valid_dns_server(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty()
        && value.len() <= 253
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-' | '%'))
}

fn dnsmasq_server(server: &str) -> String {
    if server.contains(':') && !server.starts_with('[') {
        format!("[{server}]")
    } else {
        server.to_string()
    }
}

fn dnsmasq_snippet(servers: &[String]) -> String {
    let mut body = String::from("# managed by zte-agent wireguard\nfilter-AAAA\n");
    if servers.is_empty() {
        return body;
    }
    for server in servers {
        body.push_str("server=");
        body.push_str(&dnsmasq_server(server.trim()));
        body.push('\n');
    }
    body.push_str("no-resolv\n");
    body
}

fn apply_dns_snippet(dns: &[String]) -> Result<DnsApply, String> {
    if dns.is_empty() {
        if let Some(parent) = Path::new(WG_DNS_PATH).parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::write(WG_DNS_PATH, dnsmasq_snippet(dns))
            .map_err(|error| format!("write WireGuard DNS: {error}"))?;
        let _ = reload_dnsmasq();
        return Ok(DnsApply::Skipped);
    }
    if Path::new(DOH_DNS_PATH).exists() {
        return Ok(DnsApply::Blocked(
            "encrypted DNS is already managing dnsmasq; WireGuard DNS= was left unchanged".into(),
        ));
    }
    for server in dns {
        if !valid_dns_server(server) {
            return Err(format!("DNS server {server} is not a plain address"));
        }
    }
    if let Some(parent) = Path::new(WG_DNS_PATH).parent() {
        fs::create_dir_all(parent).map_err(|error| format!("create dnsmasq.d: {error}"))?;
    }
    fs::write(WG_DNS_PATH, dnsmasq_snippet(dns))
        .map_err(|error| format!("write WireGuard DNS: {error}"))?;
    reload_dnsmasq()?;
    Ok(DnsApply::Applied)
}

const IPV6_STATE: &str = "/data/local/tmp/wireguard_ipv6.json";

/// Disable LAN RA and DHCPv6 while any holder (the tunnel, or the WireGuard
/// SSID) is active. The saved switch is restored only when the last holder
/// releases it, so one path cannot turn IPv6 back on under the other.
pub fn hold_lan_ipv6(holder: &str) {
    let mut value = read_ipv6_state();
    let mut holders = holders_of(&value);
    if holders.iter().any(|item| item == holder) {
        return;
    }
    if holders.is_empty() {
        value["ra"] = Value::String(crate::ubus::uci_get("dhcp.lan.ra").unwrap_or_default());
        value["dhcpv6"] = Value::String(crate::ubus::uci_get("dhcp.lan.dhcpv6").unwrap_or_default());
    }
    holders.push(holder.to_string());
    value["holders"] = Value::Array(holders.into_iter().map(Value::String).collect());
    if fs::write(IPV6_STATE, value.to_string()).is_err() {
        return;
    }
    let _ = crate::ubus::uci_set_no_commit("dhcp.lan.ra", "disabled");
    let _ = crate::ubus::uci_set_no_commit("dhcp.lan.dhcpv6", "disabled");
    let _ = crate::ubus::uci_commit("dhcp");
}

pub fn release_lan_ipv6(holder: &str) {
    let mut value = read_ipv6_state();
    let holders: Vec<String> = holders_of(&value)
        .into_iter()
        .filter(|item| item != holder)
        .collect();
    if !holders.is_empty() {
        value["holders"] = Value::Array(holders.into_iter().map(Value::String).collect());
        let _ = fs::write(IPV6_STATE, value.to_string());
        return;
    }
    if let Some(ra) = value.get("ra").and_then(Value::as_str) {
        if !ra.is_empty() {
            let _ = crate::ubus::uci_set_no_commit("dhcp.lan.ra", ra);
        }
    }
    if let Some(dhcpv6) = value.get("dhcpv6").and_then(Value::as_str) {
        if !dhcpv6.is_empty() {
            let _ = crate::ubus::uci_set_no_commit("dhcp.lan.dhcpv6", dhcpv6);
        }
    }
    let _ = crate::ubus::uci_commit("dhcp");
    let _ = fs::remove_file(IPV6_STATE);
}

fn read_ipv6_state() -> Value {
    fs::read_to_string(IPV6_STATE)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

fn holders_of(value: &Value) -> Vec<String> {
    value
        .get("holders")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

const WAN_POLLS: [Duration; 4] = [Duration::from_secs(2); 4];

fn poll_wan_path() -> Option<WanPath> {
    for delay in WAN_POLLS {
        eprintln!(
            "[wireguard] WAN gateway is not known yet; retrying in {}s",
            delay.as_secs()
        );
        std::thread::sleep(delay);
        if let Some(path) = read_wan_path() {
            eprintln!("[wireguard] WAN gateway appeared; continuing");
            return Some(path);
        }
    }
    None
}

fn remove_dns_snippet_best_effort() {
    match fs::remove_file(WG_DNS_PATH) {
        Ok(()) => {
            if let Err(error) = reload_dnsmasq() {
                eprintln!("[wireguard] DNS snippet removed but reload failed: {error}");
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => eprintln!("[wireguard] remove WireGuard DNS: {error}"),
    }
}

/// SIGHUP (`reload`) does not pick up a new file under dnsmasq's conf-dir.
/// Restart is what actually loads `wireguard-dns.conf`.
fn reload_dnsmasq() -> Result<(), String> {
    let restart = Command::new("/etc/init.d/dnsmasq")
        .arg("restart")
        .output()
        .map_err(|error| format!("restart DNS: {error}"))?;
    if restart.status.success() {
        Ok(())
    } else {
        Err(format!(
            "restart DNS failed: {}",
            String::from_utf8_lossy(&restart.stderr).trim()
        ))
    }
}

/// After boot, dnsmasq may already be running without the snippet that was
/// written on the previous life of the agent.
pub fn restart_dns_if_snippet_present() {
    if Path::new(WG_DNS_PATH).exists() {
        if let Err(error) = reload_dnsmasq() {
            eprintln!("[wireguard] DNS snippet is present but dnsmasq did not restart: {error}");
        }
    }
}

/// 1420 is larger than this modem's cellular MTU (1358). Anything still stored
/// as that old default is brought up at 1280. An owner-chosen value is kept.
pub fn choose_tunnel_mtu(configured: u16) -> u16 {
    if configured == 0 || configured == 1420 {
        1280
    } else {
        configured.clamp(1280, 1500)
    }
}

pub fn tunnel_mss(mtu: u16) -> u16 {
    choose_tunnel_mtu(mtu).saturating_sub(40)
}

/// DNS addresses and the tunnel's own host addresses, for policy routing.
/// The config file holds the private key; this returns only those addresses.
pub fn split_route_targets() -> (Vec<String>, Vec<String>) {
    let Ok(text) = fs::read_to_string(CONFIG_PATH) else {
        return (Vec::new(), Vec::new());
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return (Vec::new(), Vec::new());
    };
    let dns = string_list(value.get("dns"));
    let sources = string_list(value.get("addresses"))
        .into_iter()
        .filter_map(|item| item.split('/').next().map(str::to_string))
        .filter(|item| !item.is_empty())
        .collect();
    (dns, sources)
}

fn string_list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::trim))
                .filter(|item| !item.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn load_runtime() -> (HashMap<String, SocketAddr>, Vec<IpAddr>) {
    let Ok(text) = fs::read_to_string(RUNTIME_PATH) else {
        return (HashMap::new(), Vec::new());
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return (HashMap::new(), Vec::new());
    };
    let mut endpoints = HashMap::new();
    if let Some(map) = value.get("endpoints").and_then(Value::as_object) {
        for (endpoint, address) in map {
            if let Some(address) = address.as_str().and_then(|text| text.parse().ok()) {
                endpoints.insert(endpoint.clone(), address);
            }
        }
    }
    let mut carrier_dns = Vec::new();
    if let Some(list) = value.get("carrier_dns").and_then(Value::as_array) {
        for item in list {
            if let Some(address) = item.as_str().and_then(|text| text.parse::<IpAddr>().ok()) {
                push_ip_words(&mut carrier_dns, &address.to_string());
            }
        }
    }
    (endpoints, carrier_dns)
}

fn persist_runtime(endpoints: &HashMap<String, SocketAddr>, carrier_dns: &[IpAddr]) {
    let mut endpoint_map = serde_json::Map::new();
    for (endpoint, address) in endpoints {
        endpoint_map.insert(endpoint.clone(), Value::String(address.to_string()));
    }
    let body = serde_json::json!({
        "endpoints": endpoint_map,
        "carrier_dns": carrier_dns.iter().map(ToString::to_string).collect::<Vec<_>>(),
    });
    if let Err(error) = write_private(RUNTIME_TEMP_PATH, RUNTIME_PATH, body.to_string().as_bytes())
    {
        eprintln!("[wireguard] could not save endpoint cache: {error}");
    }
}

fn write_private(temp_path: &str, path: &str, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = Path::new(path).parent() {
        fs::create_dir_all(parent).map_err(|error| format!("create {parent:?}: {error}"))?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(temp_path)
        .map_err(|error| format!("open {temp_path}: {error}"))?;
    file.set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("protect {temp_path}: {error}"))?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|error| format!("write {temp_path}: {error}"))?;
    fs::rename(temp_path, path).map_err(|error| format!("commit {path}: {error}"))
}

fn configure_interface(config: &Config) -> Result<(), String> {
    run_required("ip", &["address", "flush", "dev", INTERFACE])?;
    for address in &config.addresses {
        let family = if matches!(parse_network(address, "interface address")?, IpNet::V4(_)) {
            "-4"
        } else {
            "-6"
        };
        run_required("ip", &[family, "address", "add", address, "dev", INTERFACE])?;
    }
    let mtu = choose_tunnel_mtu(config.mtu).to_string();
    run_required("ip", &["link", "set", "dev", INTERFACE, "mtu", &mtu, "up"])?;
    for peer in &config.peers {
        for route in &peer.allowed_ips {
            let family = if matches!(parse_network(route, "AllowedIPs")?, IpNet::V4(_)) {
                "-4"
            } else {
                "-6"
            };
            let mut args = vec![family, "route", "replace", route];
            if let Some(table) = crate::wifi_split::tunnel_table() {
                args.extend(["table", table]);
            }
            args.extend(["dev", INTERFACE, "metric", "50"]);
            run_required("ip", &args)?;
        }
    }
    pin_captive_portal_checks()?;
    install_firewall_rules(choose_tunnel_mtu(config.mtu))
}

fn pin_captive_portal_checks() -> Result<(), String> {
    for host in ["connectivitycheck.gstatic.com", "www.google.com"] {
        let Ok(addresses) = (host, 80).to_socket_addrs() else {
            continue;
        };
        for address in addresses.filter(|address| address.is_ipv4()) {
            let dest = format!("{}/32", address.ip());
            let mut args = vec!["-4", "route", "replace", dest.as_str()];
            if let Some(table) = crate::wifi_split::tunnel_table() {
                args.extend(["table", table]);
            }
            args.extend(["dev", INTERFACE, "metric", "40"]);
            let _ = run_required("ip", &args);
        }
    }
    Ok(())
}

fn install_firewall_rules(mtu: u16) -> Result<(), String> {
    ensure_chain("iptables", "filter", FORWARD_CHAIN)?;
    run_required(
        "iptables",
        &["-w", "2", "-t", "filter", "-F", FORWARD_CHAIN],
    )?;
    run_required(
        "iptables",
        &[
            "-w",
            "2",
            "-t",
            "filter",
            "-A",
            FORWARD_CHAIN,
            "-i",
            LAN_INTERFACE,
            "-o",
            INTERFACE,
            "-j",
            "ACCEPT",
        ],
    )?;
    run_required(
        "iptables",
        &[
            "-w",
            "2",
            "-t",
            "filter",
            "-A",
            FORWARD_CHAIN,
            "-i",
            INTERFACE,
            "-o",
            LAN_INTERFACE,
            "-m",
            "conntrack",
            "--ctstate",
            "RELATED,ESTABLISHED",
            "-j",
            "ACCEPT",
        ],
    )?;
    ensure_jump("iptables", "filter", "FORWARD", FORWARD_CHAIN)?;

    ensure_chain("iptables", "nat", NAT_CHAIN)?;
    run_required("iptables", &["-w", "2", "-t", "nat", "-F", NAT_CHAIN])?;
    run_required(
        "iptables",
        &[
            "-w",
            "2",
            "-t",
            "nat",
            "-A",
            NAT_CHAIN,
            "-o",
            INTERFACE,
            "-j",
            "MASQUERADE",
        ],
    )?;
    ensure_jump("iptables", "nat", "POSTROUTING", NAT_CHAIN)?;
    install_mss_clamp(mtu)
}

fn install_mss_clamp(mtu: u16) -> Result<(), String> {
    let mss = tunnel_mss(mtu).to_string();
    ensure_chain("iptables", "mangle", MSS_CHAIN)?;
    run_required("iptables", &["-w", "2", "-t", "mangle", "-F", MSS_CHAIN])?;
    for direction in ["-o", "-i"] {
        run_required(
            "iptables",
            &[
                "-w",
                "2",
                "-t",
                "mangle",
                "-A",
                MSS_CHAIN,
                direction,
                INTERFACE,
                "-p",
                "tcp",
                "--tcp-flags",
                "SYN,RST",
                "SYN",
                "-j",
                "TCPMSS",
                "--set-mss",
                &mss,
            ],
        )?;
    }
    ensure_jump("iptables", "mangle", "FORWARD", MSS_CHAIN)
}

fn clear_owned_state() -> Result<(), String> {
    let mut errors = Vec::new();
    for (table, parent, chain) in [
        ("filter", "FORWARD", FORWARD_CHAIN),
        ("nat", "POSTROUTING", NAT_CHAIN),
        ("mangle", "FORWARD", MSS_CHAIN),
    ] {
        if succeeds(
            "iptables",
            &["-w", "2", "-t", table, "-C", parent, "-j", chain],
        ) {
            if let Err(error) = run_required(
                "iptables",
                &["-w", "2", "-t", table, "-D", parent, "-j", chain],
            ) {
                errors.push(error);
            }
        }
        if succeeds("iptables", &["-w", "2", "-t", table, "-S", chain]) {
            if let Err(error) = run_required("iptables", &["-w", "2", "-t", table, "-F", chain]) {
                errors.push(error);
            }
            if let Err(error) = run_required("iptables", &["-w", "2", "-t", table, "-X", chain]) {
                errors.push(error);
            }
        }
    }
    let _ = Command::new("ip")
        .args(["link", "delete", "dev", INTERFACE])
        .output();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

fn ensure_chain(program: &str, table: &str, chain: &str) -> Result<(), String> {
    if succeeds(program, &["-w", "2", "-t", table, "-S", chain]) {
        Ok(())
    } else {
        run_required(program, &["-w", "2", "-t", table, "-N", chain])
    }
}

fn ensure_jump(program: &str, table: &str, parent: &str, chain: &str) -> Result<(), String> {
    if succeeds(
        program,
        &["-w", "2", "-t", table, "-C", parent, "-j", chain],
    ) {
        Ok(())
    } else {
        run_required(
            program,
            &["-w", "2", "-t", table, "-I", parent, "1", "-j", chain],
        )
    }
}

fn succeeds(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .output()
        .is_ok_and(|output| output.status.success())
}

fn run_required(program: &str, args: &[&str]) -> Result<(), String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("run {program}: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if detail.is_empty() {
        Err(format!("{program} exited with {}", output.status))
    } else {
        Err(format!("{program}: {detail}"))
    }
}

fn public_status(
    config: &Config,
    remembered_active: bool,
    last_error: Option<String>,
    dns_applied: bool,
    dns_note: Option<String>,
    exceptions: &[IpNet],
    endpoints: &HashMap<String, SocketAddr>,
) -> Value {
    let interface = InterfaceName::from_str(INTERFACE).ok();
    let device = interface.and_then(|name| Device::get(&name, BACKEND).ok());
    let runtime_peers = device
        .as_ref()
        .map(|device| {
            device
                .peers
                .iter()
                .map(|peer| (peer.config.public_key.to_base64(), peer))
                .collect::<HashMap<_, _>>()
        })
        .unwrap_or_default();
    let public_key = Key::from_base64(&config.private_key)
        .ok()
        .map(|key| key.get_public().to_base64());
    let peers = config
        .peers
        .iter()
        .map(|peer| {
            let runtime = runtime_peers.get(&peer.public_key);
            json!({
                "name": peer.name,
                "public_key": peer.public_key,
                "preshared_key_configured": peer.preshared_key.is_some(),
                "endpoint": peer.endpoint,
                "resolved_endpoint": endpoints.get(&peer.endpoint).map(ToString::to_string),
                "allowed_ips": peer.allowed_ips,
                "persistent_keepalive": peer.persistent_keepalive,
                "last_handshake_at": runtime.and_then(|peer| peer.stats.last_handshake_time).and_then(system_time_secs),
                "rx_bytes": runtime.map_or(0, |peer| peer.stats.rx_bytes),
                "tx_bytes": runtime.map_or(0, |peer| peer.stats.tx_bytes)
            })
        })
        .collect::<Vec<_>>();
    json!({
        "supported": cfg!(target_os = "linux"),
        "mode": "split_tunnel",
        "interface": INTERFACE,
        "configured": !config.private_key.is_empty(),
        "enabled": config.enabled,
        "active": config.enabled && remembered_active && device.is_some(),
        "public_key": public_key,
        "addresses": config.addresses,
        "dns": config.dns,
        "dns_applied": dns_applied,
        "dns_note": dns_note,
        "carrier_dns_bypassed": exceptions.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "mtu": config.mtu,
        "listen_port": device.as_ref().and_then(|device| device.listen_port).or(config.listen_port),
        "peers": peers,
        "last_error": last_error
    })
}

fn system_time_secs(time: SystemTime) -> Option<u64> {
    time.duration_since(UNIX_EPOCH)
        .ok()
        .map(|duration| duration.as_secs())
}

fn with_rollback(error: String, rollback: Option<String>) -> String {
    match rollback {
        Some(rollback) => format!("{error}; rollback also failed: {rollback}"),
        None => error,
    }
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

    const PRIVATE: &str = "SGb+ojrRNDuMePufwtIYhXzA//k6wF3R21tEBgKlzlM=";
    const PUBLIC: &str = "Y/NG0R2i1Gtvollv5o/U3YaOlewG6HeyTLIUlrTrKg4=";

    fn valid_config(allowed: &str) -> String {
        format!(
            "[Interface]\nPrivateKey = {PRIVATE}\nAddress = 10.8.0.2/32\nDNS = 10.8.0.1\n\n[Peer]\nPublicKey = {PUBLIC}\nEndpoint = vpn.example.com:51820\nAllowedIPs = {allowed}\nPersistentKeepalive = 25\n"
        )
    }

    #[test]
    fn old_default_mtu_is_replaced_and_mss_is_forty_less() {
        assert_eq!(choose_tunnel_mtu(1420), 1280);
        assert_eq!(choose_tunnel_mtu(0), 1280);
        assert_eq!(choose_tunnel_mtu(1360), 1360);
        assert_eq!(tunnel_mss(1280), 1240);
        assert_eq!(tunnel_mss(1420), 1240);
    }

    #[test]
    fn missing_keepalive_defaults_to_25_seconds() {
        let input = valid_config("10.8.0.0/24").replace("PersistentKeepalive = 25\n", "");
        let config = parse_ini(&input).unwrap();
        assert_eq!(config.peers[0].persistent_keepalive, Some(25));
    }

    #[test]
    fn parser_accepts_standard_split_tunnel_config() {
        let config = parse_ini(&valid_config("10.8.0.0/24")).unwrap();
        assert_eq!(config.peers[0].allowed_ips, ["10.8.0.0/24"]);
    }

    #[test]
    fn parser_rejects_default_route() {
        let error = parse_ini(&valid_config("0.0.0.0/0")).err().unwrap();
        assert!(error.contains("safe split-tunnel"), "{error}");
    }

    #[test]
    fn parser_rejects_shell_hooks() {
        let input = valid_config("10.8.0.0/24").replace(
            "Address = 10.8.0.2/32",
            "Address = 10.8.0.2/32\nPostUp = reboot",
        );
        let error = parse_ini(&input).err().unwrap();
        assert!(error.contains("never executes hook commands"), "{error}");
    }

    #[test]
    fn public_status_never_contains_private_or_preshared_key() {
        let mut config = parse_ini(&valid_config("10.8.0.0/24")).unwrap();
        config.peers[0].preshared_key = Some(PRIVATE.to_string());
        let body =
            public_status(&config, false, None, false, None, &[], &HashMap::new()).to_string();
        assert!(!body.contains(PRIVATE), "secret leaked in status: {body}");
    }

    #[test]
    fn wan_event_recognizes_disconnect() {
        assert!(!wan_connected(&json!({"status": "disconnected"})));
    }

    #[test]
    fn cached_endpoint_is_reused_when_resolve_fails() {
        let mut cache = HashMap::new();
        let endpoint = "vpn.example.com:51820";
        let address: SocketAddr = "203.0.113.10:51820".parse().unwrap();
        let resolved = resolve_with(endpoint, &mut cache, |_| Ok(address)).unwrap();
        assert_eq!(resolved, address);
        let again = resolve_with(endpoint, &mut cache, |_| {
            Err("resolve WireGuard endpoint vpn.example.com:51820: Try again".into())
        })
        .unwrap();
        assert_eq!(again, address);
        let missing = resolve_with("other.example:51820", &mut HashMap::new(), |_| {
            Err("resolve WireGuard endpoint other.example:51820: Try again".into())
        });
        assert!(missing.is_err());
    }

    #[test]
    fn wan_gateway_poll_is_a_short_backoff() {
        assert_eq!(WAN_POLLS, [Duration::from_secs(2); 4]);
    }

    #[test]
    fn reconnect_backoff_doubles_and_caps() {
        assert_eq!(next_backoff(Duration::from_secs(2)), Duration::from_secs(4));
        assert_eq!(
            next_backoff(Duration::from_secs(32)),
            Duration::from_secs(60)
        );
        assert_eq!(
            next_backoff(Duration::from_secs(60)),
            Duration::from_secs(60)
        );
    }

    #[test]
    fn broad_allowed_ips_keep_carrier_dns_and_the_lan() {
        let mut config = parse_ini(&valid_config("0.0.0.0/4")).unwrap();
        config.dns = vec!["1.1.1.1".into()];
        let carrier = vec![
            "10.255.255.254".parse().unwrap(),
            "10.10.10.10".parse().unwrap(),
            "127.0.0.1".parse().unwrap(),
        ];
        let lan = "192.168.0.0/24".parse().unwrap();
        let plan = bypass_plan(&config, &carrier, Some(lan));
        let wan: Vec<_> = plan.wan.iter().map(ToString::to_string).collect();
        // 0.0.0.0/4 is 0.0.0.0–63.255.255.255, so it swallows 10/8 and not 172.16/12.
        assert!(wan.contains(&"10.0.0.0/8".to_string()), "{wan:?}");
        assert!(
            !wan.iter()
                .any(|net| net.starts_with("10.255") || net.starts_with("10.10")),
            "{wan:?}"
        );
        assert!(plan.lan.is_empty(), "192.168.0.0/24 is outside 0.0.0.0/4");
    }

    #[test]
    fn tunnel_dns_inside_10_8_keeps_that_block_and_punches_carrier_hosts() {
        let config = parse_ini(&valid_config("0.0.0.0/4")).unwrap();
        assert_eq!(config.dns, ["10.8.0.1"]);
        let carrier = vec![
            "10.255.255.254".parse().unwrap(),
            "10.10.10.10".parse().unwrap(),
        ];
        let plan = bypass_plan(&config, &carrier, Some("192.168.0.0/24".parse().unwrap()));
        let wan: Vec<_> = plan.wan.iter().map(ToString::to_string).collect();
        assert!(wan.contains(&"10.255.255.254/32".to_string()), "{wan:?}");
        assert!(wan.contains(&"10.10.10.10/32".to_string()), "{wan:?}");
        assert!(!wan.iter().any(|net| net == "10.0.0.0/8"), "{wan:?}");
    }

    #[test]
    fn half_internet_route_excludes_the_lan_prefix() {
        let mut config = parse_ini(&valid_config("128.0.0.0/1")).unwrap();
        config.dns.clear();
        let plan = bypass_plan(&config, &[], Some("192.168.0.0/24".parse().unwrap()));
        assert!(plan
            .lan
            .iter()
            .any(|net| net.to_string() == "192.168.0.0/24"));
        assert!(plan
            .wan
            .iter()
            .any(|net| net.to_string() == "192.168.0.0/16"));
    }

    #[test]
    fn nameservers_and_default_route_parse() {
        let found = nameservers_in(
            "nameserver 10.255.255.254\nnameserver 127.0.0.1\n# skip\nnameserver 10.10.10.10\n",
        );
        assert_eq!(
            found,
            vec![
                "10.255.255.254".parse::<IpAddr>().unwrap(),
                "10.10.10.10".parse().unwrap()
            ]
        );
        let route = parse_default_route(
            "default via 10.64.0.1 dev rmnet_data0 proto static metric 20\ndefault dev wg-u60 metric 50\n",
        )
        .unwrap();
        assert_eq!(route.gateway.as_deref(), Some("10.64.0.1"));
        assert_eq!(route.device.as_deref(), Some("rmnet_data0"));
    }

    #[test]
    fn dnsmasq_snippet_applies_dns_and_rejects_injection() {
        let body = dnsmasq_snippet(&["10.8.0.1".into(), "2001:db8::1".into()]);
        assert!(body.contains("server=10.8.0.1\n"), "{body}");
        assert!(body.contains("server=[2001:db8::1]\n"), "{body}");
        assert!(body.contains("no-resolv\n"), "{body}");
        assert!(!valid_dns_server("10.8.0.1\nserver=1.1.1.1"));
        assert!(valid_dns_server("10.8.0.1"));
    }
}
