//! Connection, Wi-Fi networks, Bluetooth.
use crate::Post;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Devices::Bluetooth::*;
use windows::Devices::Enumeration::*;
use windows::Devices::Radios::*;
use windows::Networking::Connectivity::*;
use windows::Networking::NetworkOperators::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::WiFi::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Wifi {
    pub ssid: String,
    /// 0–100.
    pub signal: u32,
    pub secure: bool,
    pub security: smooth_core::net::Security,
    pub known: bool,
    pub connected: bool,
    /// What Windows calls it; not always the name of the network.
    pub profile: String,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Bluetooth {
    pub name: String,
    pub connected: bool,
    pub battery: Option<u8>,
    pub phone: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Adapter {
    pub id: u128,
    pub name: String,
    pub radio_on: bool,
    pub connected: bool,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Net {
    pub online: bool,
    /// Name of the connection; the network's name on Wi-Fi.
    pub name: String,
    pub wireless: bool,
    /// 0–4.
    pub bars: u8,
    /// `None`: this computer has no such radio.
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    /// Mobile hotspot state: `None` when unavailable.
    pub hotspot: Option<bool>,
    /// Connected clients when mobile hotspot is active.
    pub hotspot_clients: u32,
    /// All Wi-Fi adapters on this computer, in Windows order.
    pub adapters: Vec<Adapter>,
    /// Currently selected Wi-Fi adapter GUID (`u128`), when at least one exists.
    pub adapter: Option<u128>,
    pub networks: Vec<Wifi>,
    pub scanning: bool,
    /// True once at least one scan has completed on the current adapter.
    pub scanned_once: bool,
    /// Windows wants the location permission before it lists networks.
    pub blocked: bool,
    /// Network currently being joined.
    pub connecting: Option<String>,
    /// The network that could not be joined last time.
    pub failed: Option<String>,
    /// Live radio metrics of the connected Wi-Fi network, when available.
    pub band: Option<&'static str>,
    pub channel: Option<u16>,
    pub link_kbps: Option<u32>,
    pub devices: Vec<Bluetooth>,
}
#[derive(Clone, Debug)]
pub enum Cmd {
    Refresh,
    /// Look around for Wi-Fi networks.
    Scan,
    Scanned(Instant),
    /// Switch the active Wi-Fi adapter used for scanning, connecting, and power control.
    SelectAdapter(u128),
    /// List paired Bluetooth devices.
    Devices,
    WifiPower(bool),
    BluetoothPower(bool),
    Hotspot(bool),
    Connect(String, Option<String>),
    /// See whether joining this network has worked; carries monotonic attempt id to ignore stale checks.
    Check(String, u8, bool, u64),
    Disconnect,
    /// Delete a saved Windows Wi-Fi profile by profile name (or SSID).
    Forget(String),
}

fn radios(kind: RadioKind) -> Vec<Radio> {
    Radio::GetRadiosAsync().ok().and_then(|a| a.join().ok()).map(|all| all.into_iter().filter(|r| r.Kind().is_ok_and(|k| k == kind)).collect()).unwrap_or_default()
}
fn radio(kind: RadioKind) -> Option<Radio> {
    radios(kind).into_iter().next()
}
fn power(kind: RadioKind, on: bool) {
    let _ = Radio::RequestAccessAsync().and_then(|a| a.join());
    if let Some(r) = radio(kind) {
        let _ = r.SetStateAsync(if on { RadioState::On } else { RadioState::Off }).and_then(|a| a.join());
    }
}

fn tethering_manager() -> Option<NetworkOperatorTetheringManager> {
    let p = NetworkInformation::GetInternetConnectionProfile().ok()?;
    NetworkOperatorTetheringManager::CreateFromConnectionProfile(&p).ok()
}

fn status(n: &mut Net) {
    (n.online, n.name, n.wireless, n.bars, n.hotspot, n.hotspot_clients) = (false, String::new(), false, 0, None, 0);
    let Ok(p) = NetworkInformation::GetInternetConnectionProfile() else { return };
    n.online = p.GetNetworkConnectivityLevel().is_ok_and(|l| l == NetworkConnectivityLevel::InternetAccess);
    n.wireless = p.IsWlanConnectionProfile().unwrap_or(false);
    n.name = p.ProfileName().map(|s| s.to_string()).unwrap_or_default();
    n.bars = p.GetSignalBars().and_then(|b| b.Value()).unwrap_or(4).min(4);
    if let Ok(mgr) = NetworkOperatorTetheringManager::CreateFromConnectionProfile(&p) {
        if let Ok(state) = mgr.TetheringOperationalState() {
            match state {
                TetheringOperationalState::On => {
                    n.hotspot = Some(true);
                    n.hotspot_clients = mgr.ClientCount().unwrap_or(0);
                }
                TetheringOperationalState::Off => n.hotspot = Some(false),
                TetheringOperationalState::InTransition => n.hotspot = Some(true),
                _ => {}
            }
        }
    }
}

fn map_security(auth: DOT11_AUTH_ALGORITHM, cipher: DOT11_CIPHER_ALGORITHM, secure: bool) -> smooth_core::net::Security {
    use smooth_core::net::Security;
    if !secure {
        return Security::Open;
    }
    match auth {
        DOT11_AUTH_ALGO_OWE => Security::Owe,
        DOT11_AUTH_ALGO_WPA3_SAE => Security::Wpa3,
        DOT11_AUTH_ALGO_RSNA_PSK => Security::Wpa2,
        DOT11_AUTH_ALGO_WPA_PSK => Security::Wpa,
        DOT11_AUTH_ALGO_RSNA | DOT11_AUTH_ALGO_WPA | DOT11_AUTH_ALGO_WPA3 | DOT11_AUTH_ALGO_WPA3_ENT => Security::Enterprise,
        DOT11_AUTH_ALGO_80211_SHARED_KEY => Security::Wep,
        DOT11_AUTH_ALGO_80211_OPEN if matches!(cipher, DOT11_CIPHER_ALGO_WEP | DOT11_CIPHER_ALGO_WEP40 | DOT11_CIPHER_ALGO_WEP104) => Security::Wep,
        _ => Security::Wpa2,
    }
}

struct Entry {
    wifi: Wifi,
    auth: DOT11_AUTH_ALGORITHM,
    cipher: DOT11_CIPHER_ALGORITHM,
}
fn query_radio_state(handle: HANDLE, iface: &GUID) -> Option<(bool, u32)> {
    unsafe {
        let (mut size, mut data) = (0u32, std::ptr::null_mut());
        if WlanQueryInterface(handle, iface, wlan_intf_opcode_radio_state, None, &mut size, &mut data, None) != 0 || data.is_null() {
            return None;
        }
        let state = &*(data as *const WLAN_RADIO_STATE);
        let count = (state.dwNumberOfPhys as usize).min(state.PhyRadioState.len());
        let on = state.PhyRadioState[..count].iter().any(|p| p.dot11SoftwareRadioState == dot11_radio_state_on && p.dot11HardwareRadioState == dot11_radio_state_on);
        let phys = state.dwNumberOfPhys.max(1);
        WlanFreeMemory(data);
        Some((on, phys))
    }
}

struct Wlan {
    handle: HANDLE,
    interface: GUID,
    adapters: Vec<Adapter>,
}
impl Wlan {
    fn open(preferred: Option<u128>) -> Option<Wlan> {
        unsafe {
            let (mut v, mut h) = (0, HANDLE::default());
            if WlanOpenHandle(2, None, &mut v, &mut h) != 0 {
                return None;
            }
            let mut l = std::ptr::null_mut();
            let mut w = Wlan { handle: h, interface: GUID::zeroed(), adapters: vec![] };
            if WlanEnumInterfaces(h, None, &mut l) != 0 || l.is_null() {
                return None;
            }
            let ifaces = std::slice::from_raw_parts((*l).InterfaceInfo.as_ptr(), (*l).dwNumberOfItems as usize);
            let mut choices = Vec::with_capacity(ifaces.len());
            let mut adapters = Vec::with_capacity(ifaces.len());
            for (idx, i) in ifaces.iter().enumerate() {
                let id = i.InterfaceGuid.to_u128();
                let connected = i.isState == wlan_interface_state_connected;
                let ready = i.isState != wlan_interface_state_not_ready;
                let radio_on = query_radio_state(h, &i.InterfaceGuid).map_or(ready, |(on, _)| on);
                let desc = crate::util::text(&i.strInterfaceDescription);
                let name = if desc.trim().is_empty() { format!("Wi-Fi {}", idx + 1) } else { desc.trim().to_string() };
                choices.push(smooth_core::net::AdapterChoice { id, connected, radio_on, ready });
                adapters.push(Adapter { id, name, radio_on, connected });
            }
            WlanFreeMemory(l as _);
            let picked = smooth_core::net::pick_adapter(&choices, preferred)?;
            w.interface = GUID::from_u128(picked);
            w.adapters = adapters;
            Some(w)
        }
    }
    fn set_radio(&self, on: bool) -> bool {
        let phys = query_radio_state(self.handle, &self.interface).map_or(1, |(_, n)| n).min(64);
        let state = if on { dot11_radio_state_on } else { dot11_radio_state_off };
        let mut ok = false;
        for phy in 0..phys {
            let req = WLAN_PHY_RADIO_STATE { dwPhyIndex: phy, dot11SoftwareRadioState: state, dot11HardwareRadioState: dot11_radio_state_unknown };
            let r = unsafe { WlanSetInterface(self.handle, &self.interface, wlan_intf_opcode_radio_state, size_of::<WLAN_PHY_RADIO_STATE>() as u32, &req as *const _ as _, None) };
            ok |= r == 0;
        }
        ok
    }
    fn entries(&self) -> std::result::Result<Vec<Entry>, u32> {
        unsafe {
            let mut l = std::ptr::null_mut();
            let r = WlanGetAvailableNetworkList(self.handle, &self.interface, 0, None, &mut l);
            if r != 0 || l.is_null() {
                return Err(r);
            }
            let mut out: Vec<Entry> = vec![];
            for n in std::slice::from_raw_parts((*l).Network.as_ptr(), (*l).dwNumberOfItems as usize) {
                let s = &n.dot11Ssid;
                let ssid = String::from_utf8_lossy(&s.ucSSID[..(s.uSSIDLength as usize).min(32)]).into_owned();
                if ssid.is_empty() {
                    continue;
                }
                let secure = n.bSecurityEnabled.as_bool();
                let security = map_security(n.dot11DefaultAuthAlgorithm, n.dot11DefaultCipherAlgorithm, secure);
                let w = Wifi { ssid, signal: n.wlanSignalQuality, secure, security, known: n.dwFlags & 2 != 0, connected: n.dwFlags & 1 != 0, profile: crate::util::text(&n.strProfileName) };
                match out.iter_mut().find(|o| o.wifi.ssid == w.ssid) {
                    Some(o) => {
                        if (!o.wifi.secure && w.secure) || (w.secure == o.wifi.secure && w.signal > o.wifi.signal) {
                            o.auth = n.dot11DefaultAuthAlgorithm;
                            o.cipher = n.dot11DefaultCipherAlgorithm;
                            o.wifi.security = w.security;
                        }
                        o.wifi.signal = o.wifi.signal.max(w.signal);
                        o.wifi.known |= w.known;
                        // Two different ones can have the same name. Better to ask for a password in vain.
                        o.wifi.secure |= w.secure;
                        if o.wifi.profile.is_empty() {
                            o.wifi.profile = w.profile;
                        }
                        o.wifi.connected |= w.connected;
                    }
                    None => out.push(Entry { wifi: w, auth: n.dot11DefaultAuthAlgorithm, cipher: n.dot11DefaultCipherAlgorithm }),
                }
            }
            WlanFreeMemory(l as _);
            out.sort_by_key(|e| (!e.wifi.connected, !e.wifi.known, std::cmp::Reverse(e.wifi.signal)));
            Ok(out)
        }
    }
    fn read(&self, net: &mut Net) {
        match self.list() {
            Ok(l) => {
                net.networks = l;
                net.blocked = false;
                if net.connecting.as_ref().is_some_and(|s| net.networks.iter().any(|w| w.ssid == *s && w.connected)) {
                    net.connecting = None;
                }
            }
            Err(e) => net.blocked = e == ERROR_ACCESS_DENIED.0,
        }
    }
    /// Queries connected Wi-Fi link speed, band, and channel from the active interface.
    fn connection_metrics(&self) -> (Option<&'static str>, Option<u16>, Option<u32>) {
        unsafe {
            let (mut size, mut data) = (0u32, std::ptr::null_mut());
            if WlanQueryInterface(self.handle, &self.interface, wlan_intf_opcode_current_connection, None, &mut size, &mut data, None) != 0 || data.is_null() {
                return (None, None, None);
            }
            let attrs = &*(data as *const WLAN_CONNECTION_ATTRIBUTES);
            let connected = attrs.isState == wlan_interface_state_connected;
            let assoc = attrs.wlanAssociationAttributes;
            let secure = attrs.wlanSecurityAttributes.bSecurityEnabled.as_bool();
            WlanFreeMemory(data);
            if !connected {
                return (None, None, None);
            }
            let link_kbps = assoc.ulRxRate.max(assoc.ulTxRate);
            let link_kbps = (link_kbps > 0).then_some(link_kbps);

            // Look up exact center frequency from BSS list by connected BSSID so 2.4 / 5 / 6 GHz are exact.
            let mut band = None;
            let mut channel = None;
            let mut bss_ptr = std::ptr::null_mut();
            if WlanGetNetworkBssList(self.handle, &self.interface, Some(&assoc.dot11Ssid), dot11_BSS_type_any, secure, None, &mut bss_ptr) == 0 && !bss_ptr.is_null() {
                let entries = std::slice::from_raw_parts((*bss_ptr).wlanBssEntries.as_ptr(), (*bss_ptr).dwNumberOfItems as usize);
                if let Some(hit) = entries.iter().find(|e| e.dot11Bssid == assoc.dot11Bssid).or_else(|| entries.first()) {
                    if let Some((ch, b)) = smooth_core::net::channel_and_band(hit.ulChCenterFrequency) {
                        channel = Some(ch);
                        band = Some(b);
                    }
                }
                WlanFreeMemory(bss_ptr as _);
            }
            if channel.is_none() {
                let (mut ch_size, mut ch_data) = (0u32, std::ptr::null_mut());
                if WlanQueryInterface(self.handle, &self.interface, wlan_intf_opcode_channel_number, None, &mut ch_size, &mut ch_data, None) == 0 && !ch_data.is_null() {
                    let ch = *(ch_data as *const u32);
                    WlanFreeMemory(ch_data);
                    if ch > 0 && ch <= 233 {
                        channel = Some(ch as u16);
                        band = Some(if ch <= 14 { "2.4 GHz" } else { "5 GHz" });
                    }
                }
            }
            (band, channel, link_kbps)
        }
    }
    fn list(&self) -> std::result::Result<Vec<Wifi>, u32> {
        self.entries().map(|v| v.into_iter().map(|e| e.wifi).collect())
    }
    /// `Some(forget_on_fail)` when a connection attempt started.
    fn connect(&self, ssid: &str, password: Option<&str>) -> Option<bool> {
        let entries = self.entries().unwrap_or_default();
        // Gone since the list was shown.
        let e = entries.iter().find(|e| e.wifi.ssid == ssid)?;
        let save = |xml: String, replace: bool| unsafe {
            let mut why = 0;
            WlanSetProfile(self.handle, &self.interface, 0, &HSTRING::from(xml), None, replace, None, &mut why) == 0
        };
        let (name, forget_on_fail) = match password {
            Some(p) => {
                let xml = profile_for(ssid, p, e.auth, e.cipher)?;
                if !save(xml, true) {
                    return None;
                }
                (ssid, !e.wifi.known)
            }
            None if e.wifi.known => (e.wifi.profile.as_str(), false),
            None if !e.wifi.security.needs_password() && !e.wifi.security.is_enterprise() => {
                let xml = profile_for(ssid, "", e.auth, e.cipher)?;
                if !save(xml, false) {
                    return None;
                }
                (ssid, false)
            }
            None => return None,
        };
        let name = HSTRING::from(name);
        let c = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(name.as_ptr()), dot11BssType: dot11_BSS_type_any, ..Default::default() };
        if unsafe { WlanConnect(self.handle, &self.interface, &c, None) } != 0 {
            if forget_on_fail {
                self.forget(ssid);
            }
            return None;
        }
        Some(forget_on_fail)
    }
    fn forget(&self, profile: &str) {
        unsafe {
            WlanDeleteProfile(self.handle, &self.interface, &HSTRING::from(profile), None);
        }
    }
}
impl Drop for Wlan {
    fn drop(&mut self) {
        unsafe {
            WlanCloseHandle(self.handle, None);
        }
    }
}

// WlanScan returns before Windows has a new list. Keep the handle until the
// answer, without holding up requests to join a network or switch Wi-Fi off.
struct Scan {
    // Dropped first: WlanCloseHandle waits for callbacks using `notice`.
    wlan: Wlan,
    notice: Arc<Notice>,
}
struct Notice {
    interface: GUID,
    until: Instant,
    tx: Sender<Cmd>,
}
unsafe extern "system" fn scanned(data: *mut L2_NOTIFICATION_DATA, context: *mut std::ffi::c_void) {
    let (Some(d), Some(n)) = (unsafe { data.as_ref() }, unsafe { context.cast::<Notice>().as_ref() }) else { return };
    if d.NotificationSource != WLAN_NOTIFICATION_SOURCE_ACM || d.InterfaceGuid != n.interface {
        return;
    }
    let code = WLAN_NOTIFICATION_ACM(d.NotificationCode as i32);
    if code == wlan_notification_acm_scan_complete || code == wlan_notification_acm_scan_fail {
        let _ = n.tx.send(Cmd::Scanned(n.until));
    }
}
impl Scan {
    fn start(wlan: Wlan, tx: Sender<Cmd>) -> Option<Self> {
        let notice = Arc::new(Notice { interface: wlan.interface, until: Instant::now() + Duration::from_secs(4), tx });
        let scan = Self { wlan, notice };
        let w = &scan.wlan;
        unsafe {
            // If notifications are unavailable the deadline still gives us one fresh read.
            WlanRegisterNotification(w.handle, WLAN_NOTIFICATION_SOURCE_ACM, false, Some(scanned), Some(Arc::as_ptr(&scan.notice).cast()), None, None);
            (WlanScan(w.handle, &w.interface, None, None, None) == 0).then_some(scan)
        }
    }
    fn next(rx: &Receiver<Cmd>, until: Option<Instant>) -> Option<Cmd> {
        let Some(until) = until else { return rx.recv().ok() };
        match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(c) => Some(c),
            Err(RecvTimeoutError::Timeout) => Some(Cmd::Scanned(until)),
            Err(RecvTimeoutError::Disconnected) => None,
        }
    }
}

fn profile_for(ssid: &str, password: &str, auth: DOT11_AUTH_ALGORITHM, cipher: DOT11_CIPHER_ALGORITHM) -> Option<String> {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let enc = if cipher == DOT11_CIPHER_ALGO_TKIP { "TKIP" } else { "AES" };
    let is_wep = matches!(cipher, DOT11_CIPHER_ALGO_WEP | DOT11_CIPHER_ALGO_WEP40 | DOT11_CIPHER_ALGO_WEP104);
    let (auth_name, enc_name, mode, key_type) = match auth {
        DOT11_AUTH_ALGO_80211_OPEN if is_wep => ("open", "WEP", "auto", Some("networkKey")),
        DOT11_AUTH_ALGO_80211_SHARED_KEY => ("shared", "WEP", "auto", Some("networkKey")),
        DOT11_AUTH_ALGO_80211_OPEN => ("open", "none", "manual", None),
        DOT11_AUTH_ALGO_OWE => ("OWE", "AES", "auto", None),
        DOT11_AUTH_ALGO_WPA3_SAE => ("WPA3SAE", "AES", "auto", Some("passPhrase")),
        DOT11_AUTH_ALGO_RSNA_PSK => ("WPA2PSK", enc, "auto", Some("passPhrase")),
        DOT11_AUTH_ALGO_WPA_PSK => ("WPAPSK", enc, "auto", Some("passPhrase")),
        _ => return None,
    };
    if key_type.is_some() && password.is_empty() {
        return None;
    }
    let key = match key_type {
        Some(kt) => format!("<sharedKey><keyType>{kt}</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>", esc(password)),
        None => String::new(),
    };
    // Anybody can put up an open network with the same name, so those are never joined unasked.
    let s = esc(ssid);
    Some(format!("<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{s}</name><SSIDConfig><SSID><name>{s}</name></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>{mode}</connectionMode><MSM><security><authEncryption><authentication>{auth_name}</authentication><encryption>{enc_name}</encryption><useOneX>false</useOneX></authEncryption>{key}</security></MSM></WLANProfile>"))
}

pub(crate) const CONNECTED: &HSTRING = h!("System.Devices.Aep.IsConnected");
pub(crate) const BATTERY: &HSTRING = h!("{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2");
/// The devices as their drivers see them.
pub(crate) const DRIVERS: &HSTRING = h!("System.Devices.DeviceInstanceId:~<\"BTH\"");

pub(crate) fn paired() -> Vec<Bluetooth> {
    const CLASS: &HSTRING = h!("System.Devices.Aep.Bluetooth.Cod.Major");
    const PHONE: u16 = 2;
    let ask = |selector: Result<HSTRING>| -> Result<Vec<Bluetooth>> {
        let props: windows_collections::IIterable<HSTRING> = vec![CONNECTED.clone(), CLASS.clone()].into();
        let all = DeviceInformation::FindAllAsyncAqsFilterAndAdditionalProperties(&selector?, &props)?.join()?;
        Ok(all
            .into_iter()
            .filter_map(|d| {
                let on = d.Properties().ok()?.Lookup(CONNECTED).ok().and_then(|v| v.cast::<windows::Foundation::IReference<bool>>().ok()?.Value().ok()).unwrap_or(false);
                let class = d.Properties().ok()?.Lookup(CLASS).ok().and_then(|v| v.cast::<windows::Foundation::IReference<u16>>().ok()?.Value().ok());
                Some(Bluetooth { name: d.Name().ok()?.to_string(), connected: on, battery: None, phone: class == Some(PHONE) })
            })
            .collect())
    };
    let mut out = ask(BluetoothDevice::GetDeviceSelectorFromPairingState(true)).unwrap_or_default();
    for d in ask(BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)).unwrap_or_default() {
        match out.iter_mut().find(|o| o.name == d.name) {
            Some(o) => (o.connected, o.phone) = (o.connected | d.connected, o.phone | d.phone),
            None => out.push(d),
        }
    }
    // Battery levels hang on a driver-level device with a similar name.
    if out.iter().any(|d| d.connected) {
        let levels = || -> Result<Vec<(String, u8)>> {
            let props: windows_collections::IIterable<HSTRING> = vec![BATTERY.clone()].into();
            let all = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(DRIVERS, &props, DeviceInformationKind::Device)?.join()?;
            Ok(all
                .into_iter()
                .filter_map(|d| {
                    let v = d.Properties().ok()?.Lookup(BATTERY).ok()?.cast::<windows::Foundation::IReference<u8>>().ok()?.Value().ok()?;
                    Some((d.Name().ok()?.to_string(), v))
                })
                .collect())
        };
        for (name, v) in levels().unwrap_or_default() {
            if let Some(d) = out.iter_mut().find(|d| d.connected && name.starts_with(&d.name)) {
                d.battery = Some(v.min(100));
            }
        }
    }
    out.retain(|d| !d.name.is_empty());
    out.sort_by_key(|d| (!d.connected, d.name.to_lowercase()));
    out
}

pub fn start(post: Post<Net>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("network", move || {
        let send = own.clone();
        let _ = NetworkInformation::NetworkStatusChanged(&NetworkStatusChangedEventHandler::new(move |_| {
            let _ = send.send(Cmd::Refresh);
            Ok(())
        }));
        for kind in [RadioKind::WiFi, RadioKind::Bluetooth] {
            for r in radios(kind) {
                let send = own.clone();
                let _ = r.StateChanged(&windows::Foundation::TypedEventHandler::new(move |_, _| {
                    let _ = send.send(Cmd::Refresh);
                    Ok(())
                }));
                // Keep it: the event dies with the object.
                std::mem::forget(r);
            }
        }
        let mut net = Net::default();
        let mut selected: Option<u128> = None;
        let mut pending: Option<Scan> = None;
        let mut attempt = 0u64;
        let mut last = None;
        let mut cmd = Cmd::Refresh;
        loop {
            let mut scan = matches!(cmd, Cmd::Scan);
            let devices = matches!(cmd, Cmd::Devices);
            match cmd {
                Cmd::Scanned(until) => {
                    // An answer can arrive just after its timeout, even during another scan.
                    if let Some(done) = pending.take_if(|s| s.notice.until == until) {
                        done.wlan.read(&mut net);
                        net.scanned_once = true;
                    }
                }
                Cmd::SelectAdapter(id) => {
                    selected = Some(id);
                    pending = None;
                    attempt = attempt.wrapping_add(1);
                    net.networks.clear();
                    net.connecting = None;
                    net.failed = None;
                    net.blocked = false;
                    net.scanned_once = false;
                    scan = true;
                }
                Cmd::WifiPower(on) => {
                    pending = None;
                    attempt = attempt.wrapping_add(1);
                    let set = Wlan::open(selected).is_some_and(|w| w.set_radio(on));
                    if !set {
                        power(RadioKind::WiFi, on);
                    }
                    if on {
                        net.scanned_once = false;
                        later(&own, 500, Cmd::Scan);
                    } else {
                        net.networks.clear();
                        net.connecting = None;
                        net.failed = None;
                        net.scanned_once = false;
                    }
                }
                Cmd::BluetoothPower(on) => power(RadioKind::Bluetooth, on),
                Cmd::Hotspot(on) => {
                    if let Some(mgr) = tethering_manager() {
                        let op = if on { mgr.StartTetheringAsync() } else { mgr.StopTetheringAsync() };
                        let _ = op.and_then(|a| a.join());
                        later(&own, 500, Cmd::Refresh);
                    }
                }
                Cmd::Connect(ssid, pw) => {
                    net.failed = None;
                    attempt = attempt.wrapping_add(1);
                    let my_attempt = attempt;
                    match Wlan::open(selected).and_then(|w| w.connect(&ssid, pw.as_deref())) {
                        Some(forget_on_fail) => {
                            net.connecting = Some(ssid.clone());
                            later(&own, 1500, Cmd::Check(ssid, 10, forget_on_fail, my_attempt));
                        }
                        None => {
                            net.connecting = None;
                            net.failed = Some(ssid);
                        }
                    }
                    later(&own, 2500, Cmd::Scan);
                }
                Cmd::Check(ssid, left, forget_on_fail, check_attempt) => {
                    if check_attempt != attempt {
                        // Ignore stale connection checks from earlier attempts, disconnects, or adapter switches.
                    } else if let Some(w) = Wlan::open(selected) {
                        let on = w.list().is_ok_and(|l| l.iter().any(|w| w.ssid == ssid && w.connected));
                        if on {
                            net.connecting = None;
                            later(&own, 0, Cmd::Scan);
                        } else if left > 0 {
                            later(&own, 1500, Cmd::Check(ssid, left - 1, forget_on_fail, check_attempt));
                        } else {
                            // A wrong password must not stay, or nobody would be asked for the right one.
                            if forget_on_fail {
                                w.forget(&ssid);
                            }
                            net.connecting = None;
                            net.failed = Some(ssid);
                            later(&own, 0, Cmd::Scan);
                        }
                    }
                }
                Cmd::Disconnect => unsafe {
                    attempt = attempt.wrapping_add(1);
                    net.connecting = None;
                    if let Some(w) = Wlan::open(selected) {
                        WlanDisconnect(w.handle, &w.interface, None);
                    }
                    later(&own, 400, Cmd::Scan);
                },
                Cmd::Forget(profile) => {
                    attempt = attempt.wrapping_add(1);
                    net.connecting = None;
                    net.failed = None;
                    if let Some(w) = Wlan::open(selected) {
                        w.forget(&profile);
                    }
                    later(&own, 400, Cmd::Scan);
                }
                _ => {}
            }
            status(&mut net);
            let bt_on = radio(RadioKind::Bluetooth).map(|r| r.State().is_ok_and(|s| s == RadioState::On));
            let wlan = Wlan::open(selected);
            if let Some(w) = &wlan {
                let id = w.interface.to_u128();
                net.adapters.clone_from(&w.adapters);
                net.adapter = Some(id);
                if selected.is_some_and(|s| !w.adapters.iter().any(|a| a.id == s)) {
                    selected = Some(id);
                }
                net.wifi = w.adapters.iter().find(|a| a.id == id).map(|a| a.radio_on);
                (net.band, net.channel, net.link_kbps) = w.connection_metrics();
            } else {
                net.adapters.clear();
                net.adapter = None;
                net.wifi = radio(RadioKind::WiFi).map(|r| r.State().is_ok_and(|s| s == RadioState::On));
                (net.band, net.channel, net.link_kbps) = (None, None, None);
            }
            net.bluetooth = bt_on;
            if net.wifi != Some(true) {
                pending = None;
                net.networks.clear();
                net.connecting = None;
                (net.band, net.channel, net.link_kbps) = (None, None, None);
            } else if scan && pending.is_none() {
                if let Some(w) = wlan {
                    w.read(&mut net);
                    if !net.blocked {
                        pending = Scan::start(w, own.clone());
                        if pending.is_none() {
                            net.scanned_once = true;
                        }
                    }
                }
            }
            net.scanning = pending.is_some();
            if devices {
                net.devices = if net.bluetooth == Some(true) { paired() } else { vec![] };
            }
            if last.as_ref() != Some(&net) {
                last = Some(net.clone());
                post(net.clone());
            }
            let Some(c) = Scan::next(&rx, pending.as_ref().map(|s| s.notice.until)) else { break };
            cmd = c;
        }
    });
    tx
}
fn later(tx: &Sender<Cmd>, ms: u64, c: Cmd) {
    let tx = tx.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(ms));
        let _ = tx.send(c);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_again_only_when_our_adapter_finishes_scanning() {
        let (tx, rx) = channel();
        let n = Notice { interface: GUID::from_u128(1), until: Instant::now(), tx };
        let notify = |interface, code: WLAN_NOTIFICATION_ACM| {
            let mut data = L2_NOTIFICATION_DATA { NotificationSource: WLAN_NOTIFICATION_SOURCE_ACM, NotificationCode: code.0 as u32, InterfaceGuid: interface, ..Default::default() };
            unsafe { scanned(&mut data, std::ptr::from_ref(&n).cast_mut().cast()) };
        };
        notify(GUID::from_u128(2), wlan_notification_acm_scan_complete);
        notify(n.interface, wlan_notification_acm_connection_complete);
        assert!(rx.try_recv().is_err());
        for code in [wlan_notification_acm_scan_complete, wlan_notification_acm_scan_fail] {
            notify(n.interface, code);
            assert!(matches!(rx.try_recv(), Ok(Cmd::Scanned(t)) if t == n.until));
        }
    }

    #[test]
    fn a_missing_notification_leaves_other_requests_free_and_still_updates_the_list() {
        let (tx, rx) = channel();
        tx.send(Cmd::Disconnect).unwrap();
        assert!(matches!(Scan::next(&rx, Some(Instant::now() + Duration::from_secs(4))), Some(Cmd::Disconnect)));
        let until = Instant::now();
        assert!(matches!(Scan::next(&rx, Some(until)), Some(Cmd::Scanned(t)) if t == until));
    }
    #[test]
    fn open_profile() {
        let p = profile_for("open", "", DOT11_AUTH_ALGO_80211_OPEN, DOT11_CIPHER_ALGO_NONE).unwrap();
        assert!(
            p.contains("<authentication>open</authentication>") && p.contains("<encryption>none</encryption>") && p.contains("<connectionMode>manual</connectionMode>") && !p.contains("sharedKey")
        );
    }
    #[test]
    fn wpa2_and_wpa_profiles() {
        let wpa2_aes = profile_for("home", "secret", DOT11_AUTH_ALGO_RSNA_PSK, DOT11_CIPHER_ALGO_CCMP).unwrap();
        assert!(
            wpa2_aes.contains("<authentication>WPA2PSK</authentication>")
                && wpa2_aes.contains("<encryption>AES</encryption>")
                && wpa2_aes.contains("<connectionMode>auto</connectionMode>")
                && wpa2_aes.contains("<keyMaterial>secret</keyMaterial>")
        );
        let wpa2_tkip = profile_for("home", "secret", DOT11_AUTH_ALGO_RSNA_PSK, DOT11_CIPHER_ALGO_TKIP).unwrap();
        assert!(wpa2_tkip.contains("<authentication>WPA2PSK</authentication>") && wpa2_tkip.contains("<encryption>TKIP</encryption>"));
        let wpa_aes = profile_for("old", "secret", DOT11_AUTH_ALGO_WPA_PSK, DOT11_CIPHER_ALGO_CCMP).unwrap();
        assert!(wpa_aes.contains("<authentication>WPAPSK</authentication>") && wpa_aes.contains("<encryption>AES</encryption>"));
        let wpa_tkip = profile_for("old", "secret", DOT11_AUTH_ALGO_WPA_PSK, DOT11_CIPHER_ALGO_TKIP).unwrap();
        assert!(wpa_tkip.contains("<authentication>WPAPSK</authentication>") && wpa_tkip.contains("<encryption>TKIP</encryption>"));
    }
    #[test]
    fn wpa3_sae_owe_and_wep_profiles() {
        let p = profile_for("modern", "secret", DOT11_AUTH_ALGO_WPA3_SAE, DOT11_CIPHER_ALGO_CCMP).unwrap();
        assert!(
            p.contains("<authentication>WPA3SAE</authentication>") && p.contains("<encryption>AES</encryption>") && p.contains("<connectionMode>auto</connectionMode>") && p.contains("<sharedKey>")
        );
        let owe = profile_for("cafe", "", DOT11_AUTH_ALGO_OWE, DOT11_CIPHER_ALGO_CCMP).unwrap();
        assert!(owe.contains("<authentication>OWE</authentication>") && owe.contains("<encryption>AES</encryption>") && !owe.contains("sharedKey"));
        let wep = profile_for("legacy", "12345", DOT11_AUTH_ALGO_80211_OPEN, DOT11_CIPHER_ALGO_WEP40).unwrap();
        assert!(wep.contains("<encryption>WEP</encryption>") && wep.contains("<keyType>networkKey</keyType>"));
    }
    #[test]
    fn names_cannot_break_the_profile() {
        let p = profile_for("a<b>&\"c", "p&<w\">", DOT11_AUTH_ALGO_RSNA_PSK, DOT11_CIPHER_ALGO_CCMP).unwrap();
        assert!(p.contains("<name>a&lt;b&gt;&amp;&quot;c</name>") && p.contains("<keyMaterial>p&amp;&lt;w&quot;&gt;</keyMaterial>"));
    }
    #[test]
    fn enterprise_and_empty_password_rejected() {
        for auth in [DOT11_AUTH_ALGO_RSNA, DOT11_AUTH_ALGO_WPA, DOT11_AUTH_ALGO_WPA3, DOT11_AUTH_ALGO_WPA3_ENT, DOT11_AUTH_ALGO_WPA3_ENT_192] {
            assert!(profile_for("corp", "secret", auth, DOT11_CIPHER_ALGO_CCMP).is_none());
        }
        for auth in [DOT11_AUTH_ALGO_RSNA_PSK, DOT11_AUTH_ALGO_WPA_PSK, DOT11_AUTH_ALGO_WPA3_SAE] {
            assert!(profile_for("home", "", auth, DOT11_CIPHER_ALGO_CCMP).is_none());
        }
    }
}
