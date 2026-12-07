# ZTE U60 Pro panel inventory (stock :80 + zte-agent :9090)

Read-only snapshot for feature-parity work. No Wi-Fi keys, passwords, tokens, or the agent password are included. UCI is listed as package and option **names only**. TR-069 stays out of the app.

## Sources

- Modem stock UI: `uhttpd` docroot `/usr/zte_web/web` (also listens on 443). Version file: `WEB_XCBZHKU60PROV1.0.0B04`. Front-end: `index.html` + AMD JS (`js/`, 115 files) + HTML templates (`tmpl/`, 75). Talks to firmware via `POST /ubus/` JSON-RPC. Left nav: `js/config/ufi/U60Pro/menu.js`.
- Agent UI: HTTP `http://192.168.0.1:9090/` (HTTPS 9443). Routes in `zte-agent/src/server.rs`, pages in `zte-agent/src/web/`.
- Live `ubus list` / `uci show` key names from the connected U60 Pro. Product type is UFI.

## Counts

- Stock menu.js routes: **56**. Stock page JS under `js/auth`: **70**.
- Unique ubus object+method pairs referenced from `service_rpc.js`: **225**. Exported helpers: **429**.
- Live ubus objects: **132**. `zwrt_*` / `zte_*` objects: **72**. UCI packages: **76**.
- Agent API routes at the time of the snapshot: about **209** `METHOD /api/...` lines. The stock-panel routes added after this snapshot are listed under "Wrapped in the agent" below.

Stock menu vs agent at snapshot time: full=9, none=25, partial=16, unknown=6.

## Biggest gaps

1. Stock VPN client (L2TP / PPTP / GRE / IPsec / L2TPv3) via `zwrt_tunnel.*.config.set` and `handle`. `/api/router/vpn` is only SIP ALG. WireGuard and Xray stay agent-side, in the same VPN section.
2. Parental controls (`zwrt_smart_mng`, `zwrt_jwxk`).
3. WPS, channel optimization, NFC Wi-Fi sync, MAC filter.
4. DDNS, IP–MAC bind, port mapping, ping/traceroute.
5. Firmware FOTA (`zwrt_zte_dm` / `zwrt_fota_res.api`), not agent self-update.
6. SNTP/timezone, IMS/VoLTE, stock web admin password, config backup/restore, traffic-alert thresholds, dual-SIM slot switch.
7. Mesh (`wireless.zte_mbb.mesh_onoff`, `ezmesh`, `repacd`).
8. VoIP (`zwrt_voip_api`) when the firmware exposes it.
9. Agent-only features stay: WireGuard, Xray, eSIM, band/cell lock, SMS forwarding, speed tests, process list, HTTPS CA, telemetry block, USB/ADB. Merged by topic, not a separate 9090 tab.

TR-069 (`zwrt_tr069.api`) and developer tcpdump/tracing are not exposed.

## Stock left menu

| Group | Item | Hash | Coverage then | Notes |
|---|---|---|---|---|
| Home | Home | `#home` | partial | Signal, Wi-Fi, clients |
| Dashboard | Dashboard | `#dash_board` | partial | Usage board |
| Network | Mobile network | `#mobile_network` | full | |
| Network | Dual SIM | `#dual_sim_switch` | none | `zwrt_zte_mdm_activate_sim` |
| Network | APN | `#apn_setting` | full | |
| Wi-Fi | Basic | `#wifi_main` | partial | SSID, key, encryption |
| Wi-Fi | Guest | `#wifi_guest` | partial | Plus agent split SSID |
| Wi-Fi | WPS | `#wps` | none | `zwrt_wlan.get_wps_status` / `set` |
| Wi-Fi | Optimization | `#wifiChannel` | none | `start_ap_scan`, `get_current_channel` |
| Wi-Fi | Advanced | `#wifi_advance` | partial | `PUT /api/wifi/settings` |
| Wi-Fi | NFC | `#nfc_setting` | none | `zwrt_nfc.zwrt_nfc_wifi_set` |
| Devices | Connected | `#station_info` | partial | Clients; stock also block/bind |
| Devices | Wireless filter | `#wireless_filter` | none | MAC allow/deny |
| Devices | Child guardian | `#intelligent_guardianship` | none | `zwrt_smart_mng.api` |
| Devices | Offline | `#offline_info` | none | `router_offline_list` |
| Usage | Traffic alert | `#traffic_alert` | partial | `/api/data-usage` plus month limit |
| Router | DHCP | `#router_setting` | full | |
| Router | MAC-IP bind | `#bind_addr_lan` | none | `router_set_mac_ip_bind` |
| Router | DDNS | `#ddns_settings` | none | `router_get_ddns` / `router_set_ddns` |
| Router | VPN client | `#vpn_client` | none | `zwrt_tunnel` |
| Router | Ping log | `#ping_log` | none | ping / traceroute diagnose |
| SMS | SMS | `#sms` | full | |
| Security | Port filter | `#port_filter` | partial | filter-rules |
| Security | Port mapping | `#port_map` | none | `router_set_portmapping` |
| Security | Port forward | `#port_forward` | full | |
| Security | System security | `#system_security` | partial | WAN ping, remote access |
| Security | More | `#firewall_more` | partial | NAT, DMZ, ALG; UPnP/QoS unsupported |
| Update | FOTA | `#ota_update` | none | `zwrt_zte_dm`, not `/api/update` |
| System | Device info | `#network_info` | partial | |
| System | SIM | `#pin_management` | full | |
| System | Diagnosis | `#diagnosis` | none | |
| System | Web password | `#password_management` | none | `zwrt_web.web_change_password` |
| System | Sleep | `#sleep_mode` | full | `/api/device/auto-sleep` |
| System | Backup | `#configuration` | none | `device_backup_proc` / `device_restore_proc` |
| System | SNTP | `#SNTP` | none | `zwrt_sntp` |
| System | Fast boot | `#fastboot` | full | |
| System | Power-save | `#power_save` | partial | `POST/PUT /api/device/power-save` |
| System | IMS | `#ims_settings` | none | `zwrt_wms_set_ims_switch` |
| System | TR-069 | `#tr069config` | excluded | Hidden. Not in the app. |
| System | WAN DNS | `#dns_settings` | full | |
| System | System settings | `#system_setting` | partial | Scheduled reboot exists on the agent now |
| System | Developer | `#developer_options` | excluded | Syslog, tcpdump, tracing |

Pages on disk but not in the default nav: VoIP (`zwrt_voip_api`), mesh (`ezmesh` / `repacd`), plugins, gear-up, key log, power supply, a second SIM switch, QoS (firmware method missing).

## Topic map

- **VPN:** WireGuard, Xray, firmware L2TP/PPTP/GRE/IPsec/L2TPv3. SIP ALG stays a passthrough, not a client. Subscription, failover, and kill switch are not on this firmware.
- **Wi-Fi:** main/guest, split SSID, WPS, channel, NFC, MAC filter, mesh.
- **Mobile:** mode, APN, data, scan, SIM PIN, eSIM, band/cell lock, dual-SIM slot, IMS.
- **Internet:** LAN, DNS/DoH, TTL, DDNS, IP-MAC bind, ping/traceroute, port mapping.
- **Security:** firewall, NAT, DMZ, port forward, filters, domain filter. UPnP and QoS report unsupported.
- **Devices:** clients, child guardian.
- **Messages:** SMS, USSD, forwarding.
- **Usage:** counters and monthly cap.
- **System:** battery, sleep, fast boot, FOTA, SNTP, web password, backup/restore, VoIP status, USB. No TR-069.

## Wrapped in the agent

| App control | Route | Firmware |
|---|---|---|
| Tunnel status | `GET /api/vpn/tunnels` | `zwrt_tunnel.config.get` |
| L2TP / PPTP / GRE / IPsec / L2TPv3 | `PUT /api/vpn/tunnels/{proto}` and `POST .../connect` or `disconnect` | `zwrt_tunnel.{proto}.config.set`, `zwrt_tunnel.{proto}.handle` |
| One-tap list | `GET /api/vpn/catalog`, `POST /api/vpn/select` | agent plus the firmware tunnels |
| Parental | `GET /api/parental/devices`, `PUT /api/parental` | `zwrt_smart_mng.api` cutoff, domain, time, allow |
| WPS | `GET/POST /api/wifi/wps` | `zwrt_wlan.get_wps_status`, `zwrt_wlan.set` |
| Channel | `GET/POST /api/wifi/channel` | `get_current_channel`, `start_ap_scan`, `set` |
| NFC | `GET/PUT /api/wifi/nfc` | `zwrt_nfc.zwrt_nfc_wifi_get`, `zwrt_nfc_wifi_set` |
| MAC filter | `GET/PUT /api/wifi/mac-filter` | `wireless.main_2g.macfilter`; `router_wireless_access_list` with `start_id` 1 and `end_id` 10 |
| Mesh | `GET/PUT /api/wifi/mesh` | `wireless.zte_mbb.mesh_onoff` |
| DDNS | `GET/PUT /api/router/ddns` | `router_get_ddns`, `router_set_ddns` |
| IP-MAC bind | `GET/PUT /api/router/bind` | `router_get_arptable`, `router_set_mac_ip_bind` |
| Port mapping | `GET/POST /api/router/port-mapping`, `PUT .../switch` | `router_get_portmapping_rule`, `router_set_portmapping` |
| Ping / traceroute | `POST /api/router/diagnose` | `router_set_ping_diagnose`, `router_set_traceroute_diagnose` |
| FOTA | `GET/POST /api/device/fota` | `zwrt_zte_dm` check, download, cancel |
| SNTP | `GET/PUT /api/device/sntp` | `zwrt_sntp.get_systime`, `set_auto_time` |
| IMS | `GET/PUT /api/device/ims` | `zwrt_wms.zwrt_wms_set_ims_switch` |
| Web password | `POST /api/device/web-password` | `zwrt_web.web_change_password` |
| Config backup | `POST /api/device/config` | `device_backup_proc`, `device_restore_proc` |
| Dual SIM | `GET/PUT /api/sim/slots` | `get_sim_info_before`, `zwrt_zte_mdm_activate_sim` |
| VoIP | `GET /api/voip/status` | `zwrt_voip_api.voip_get_reg_status` |
| Traffic cap | `PUT /api/data-usage/limit` | `zwrt_data.set_wwandst_monthlimit` |

Password, key, and certificate fields are allowlisted into the ubus call and stripped from every response. A missing ubus method returns `supported: false`, not a crash.

UCI packages seen on the modem include `wireless`, `network`, `dhcp`, `firewall`, `zwrt_router`, `zwrt_tunnel`, `zwrt_zte_sntp`, `zwrt_zte_dm`, `zwrt_wms`, `zwrt_zte_nfc`, `zwrt_web`, `zwrt_sleep`, `ezmesh`, `repacd`, `mwan3`. Option values are not stored here.
