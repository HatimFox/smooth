//! Pure selection rules, security/radio formatting, and safe Wi-Fi UI state transitions.

/// Minimal adapter state needed to choose which Wi-Fi adapter to inspect and control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdapterChoice {
    pub id: u128,
    pub connected: bool,
    pub radio_on: bool,
    pub ready: bool,
}

/// Chooses the active Wi-Fi adapter: keeps the user's explicit choice while that adapter is still
/// present, otherwise prefers a connected adapter, then an enabled ready adapter, then any ready
/// adapter, and finally the first available adapter.
pub fn pick_adapter(adapters: &[AdapterChoice], preferred: Option<u128>) -> Option<u128> {
    if let Some(id) = preferred.filter(|id| adapters.iter().any(|a| a.id == *id)) {
        return Some(id);
    }
    adapters.iter().find(|a| a.connected).or_else(|| adapters.iter().find(|a| a.radio_on && a.ready)).or_else(|| adapters.iter().find(|a| a.ready)).or_else(|| adapters.first()).map(|a| a.id)
}

/// Security protocol of an advertised or connected Wi-Fi network.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Security {
    #[default]
    Open,
    Owe,
    Wep,
    Wpa,
    Wpa2,
    Wpa3,
    Enterprise,
}

impl Security {
    /// Short protocol badge shown beside networks and in connected-network details.
    pub fn label(self) -> &'static str {
        match self {
            Security::Open => "",
            Security::Owe => "OWE",
            Security::Wep => "WEP",
            Security::Wpa => "WPA",
            Security::Wpa2 => "WPA2",
            Security::Wpa3 => "WPA3",
            Security::Enterprise => "Enterprise",
        }
    }

    pub fn is_enterprise(self) -> bool {
        self == Security::Enterprise
    }

    pub fn needs_password(self) -> bool {
        matches!(self, Security::Wep | Security::Wpa | Security::Wpa2 | Security::Wpa3)
    }
}

/// Converts a BSS center frequency in kHz (from Windows `WLAN_BSS_ENTRY::ulChCenterFrequency`)
/// into `(channel_number, band_label)` across 2.4 GHz, 5 GHz, and 6 GHz.
pub fn channel_and_band(freq_khz: u32) -> Option<(u16, &'static str)> {
    match freq_khz {
        2_412_000..=2_472_000 => Some((((freq_khz - 2_407_000) / 5_000) as u16, "2.4 GHz")),
        2_484_000 => Some((14, "2.4 GHz")),
        5_160_000..=5_885_000 => Some((((freq_khz - 5_000_000) / 5_000) as u16, "5 GHz")),
        5_955_000..=7_115_000 => Some((((freq_khz - 5_950_000) / 5_000) as u16, "6 GHz")),
        _ => None,
    }
}

/// Formats a Windows WLAN link rate in kbps into a compact human-readable speed (`866 Mbps`, `1.2 Gbps`).
pub fn format_link_speed(kbps: u32) -> Option<String> {
    if kbps < 1_000 {
        return None;
    }
    let mbps = kbps / 1_000;
    if mbps >= 1_000 {
        let gbps = (kbps as f32) / 1_000_000.0;
        let rounded = (gbps * 10.0).round() / 10.0;
        if (rounded - rounded.round()).abs() < 0.05 {
            Some(format!("{:.0} Gbps", rounded))
        } else {
            Some(format!("{rounded:.1} Gbps"))
        }
    } else {
        Some(format!("{mbps} Mbps"))
    }
}

/// Pure UI state machine for the Wi-Fi password card and two-step Forget-network guardrail.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WifiUi {
    /// SSID whose password card is currently open.
    pub ask: Option<String>,
    /// Whether the Wi-Fi password input is temporarily revealed in plain text.
    pub show_password: bool,
    /// Profile/SSID currently armed for two-step "Forget network" confirmation.
    pub confirm_forget: Option<String>,
}

/// Result of clicking a secured network row that requires a password.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenPassword {
    /// Same network was clicked again: keep any typed password and focus.
    KeptExisting,
    /// Switched to a new network: reset password draft text and hide password.
    ResetDraft,
}

/// Result of clicking the Forget-network button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ForgetStep {
    /// First click armed confirmation for this network (do not delete yet).
    Armed,
    /// Second click confirmed deletion of this exact profile/SSID.
    Confirmed(String),
}

impl WifiUi {
    /// Opens the password card for `ssid`. Re-clicking the same SSID preserves typed text;
    /// switching to another SSID resets the draft and hides the password. Always clears forget-confirmation.
    pub fn open_password(&mut self, ssid: &str) -> OpenPassword {
        self.confirm_forget = None;
        if self.ask.as_deref() == Some(ssid) {
            OpenPassword::KeptExisting
        } else {
            self.ask = Some(ssid.to_string());
            self.show_password = false;
            OpenPassword::ResetDraft
        }
    }

    /// Toggles plain-text password visibility without closing the card.
    pub fn toggle_password(&mut self) {
        self.show_password ^= true;
    }

    /// Cancels the password card and resets visibility.
    pub fn cancel_password(&mut self) {
        self.ask = None;
        self.show_password = false;
    }

    /// Validates a password submission; returns `Some(ssid)` only when the password is non-empty.
    pub fn submit_password(&mut self, password: &str) -> Option<String> {
        if password.is_empty() {
            return None;
        }
        self.show_password = false;
        self.confirm_forget = None;
        self.ask.take()
    }

    /// Two-step Forget-network guardrail scoped strictly to `target`.
    pub fn click_forget(&mut self, target: &str) -> ForgetStep {
        if self.confirm_forget.as_deref() == Some(target) {
            self.confirm_forget = None;
            ForgetStep::Confirmed(target.to_string())
        } else {
            self.confirm_forget = Some(target.to_string());
            ForgetStep::Armed
        }
    }

    pub fn cancel_forget(&mut self) {
        self.confirm_forget = None;
    }

    /// Clears forget confirmation whenever the connected network changes or disconnects.
    pub fn on_network_change(&mut self, connected_target: Option<&str>) {
        if self.confirm_forget.as_deref() != connected_target {
            self.confirm_forget = None;
        }
    }

    /// Clears all transient Wi-Fi UI state (panel close, adapter switch, disconnect).
    pub fn clear(&mut self) {
        self.ask = None;
        self.show_password = false;
        self.confirm_forget = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_enabled_adapter_over_first_software_off_adapter() {
        let list = [AdapterChoice { id: 1, connected: false, radio_on: false, ready: true }, AdapterChoice { id: 2, connected: false, radio_on: true, ready: true }];
        // Automatic selection must not get stuck on a disabled first adapter.
        assert_eq!(pick_adapter(&list, None), Some(2));
        // Explicit user selection stays on the chosen adapter even if its radio is off.
        assert_eq!(pick_adapter(&list, Some(1)), Some(1));
        // Unplugging the preferred adapter falls back cleanly to the remaining active adapter.
        assert_eq!(pick_adapter(&list, Some(99)), Some(2));
    }

    #[test]
    fn connected_adapter_takes_priority_when_no_preference_is_set() {
        let list = [AdapterChoice { id: 1, connected: false, radio_on: true, ready: true }, AdapterChoice { id: 2, connected: true, radio_on: true, ready: true }];
        assert_eq!(pick_adapter(&list, None), Some(2));
        assert_eq!(pick_adapter(&[], None), None);
    }

    #[test]
    fn maps_frequencies_and_link_speeds_cleanly() {
        assert_eq!(channel_and_band(2_412_000), Some((1, "2.4 GHz")));
        assert_eq!(channel_and_band(2_462_000), Some((11, "2.4 GHz")));
        assert_eq!(channel_and_band(2_484_000), Some((14, "2.4 GHz")));
        assert_eq!(channel_and_band(5_180_000), Some((36, "5 GHz")));
        assert_eq!(channel_and_band(5_745_000), Some((149, "5 GHz")));
        assert_eq!(channel_and_band(5_955_000), Some((1, "6 GHz")));
        assert_eq!(channel_and_band(0), None);

        assert_eq!(format_link_speed(0), None);
        assert_eq!(format_link_speed(866_700), Some("866 Mbps".into()));
        assert_eq!(format_link_speed(1_201_000), Some("1.2 Gbps".into()));
        assert_eq!(format_link_speed(2_400_000), Some("2.4 Gbps".into()));
    }

    #[test]
    fn password_card_preserves_text_rejects_empty_and_guards_two_step_forget() {
        let mut ui = WifiUi::default();

        // Opening password card for Library resets draft; clicking Library again keeps typed text.
        assert_eq!(ui.open_password("Library"), OpenPassword::ResetDraft);
        assert_eq!(ui.ask.as_deref(), Some("Library"));
        assert!(!ui.show_password);
        ui.toggle_password();
        assert!(ui.show_password);
        assert_eq!(ui.open_password("Library"), OpenPassword::KeptExisting);
        assert!(ui.show_password);

        // Submitting an empty password is ignored and keeps the card open.
        assert_eq!(ui.submit_password(""), None);
        assert_eq!(ui.ask.as_deref(), Some("Library"));

        // Switching to another network resets the draft and re-hides the password.
        assert_eq!(ui.open_password("Cafe"), OpenPassword::ResetDraft);
        assert_eq!(ui.ask.as_deref(), Some("Cafe"));
        assert!(!ui.show_password);

        // Cancelling clears card and visibility.
        ui.toggle_password();
        ui.cancel_password();
        assert_eq!(ui.ask, None);
        assert!(!ui.show_password);

        // Two-step Forget network guardrail: first click only arms; cancel disarms; different network clears.
        assert_eq!(ui.click_forget("Lighthouse"), ForgetStep::Armed);
        assert_eq!(ui.confirm_forget.as_deref(), Some("Lighthouse"));
        ui.cancel_forget();
        assert_eq!(ui.confirm_forget, None);

        assert_eq!(ui.click_forget("Lighthouse"), ForgetStep::Armed);
        // Opening a password card clears forget confirmation.
        ui.open_password("Library");
        assert_eq!(ui.confirm_forget, None);

        // Network change clears forget confirmation.
        assert_eq!(ui.click_forget("Lighthouse"), ForgetStep::Armed);
        ui.on_network_change(Some("OtherNet"));
        assert_eq!(ui.confirm_forget, None);

        // Clicking Forget twice on the same network confirms deletion.
        assert_eq!(ui.click_forget("Lighthouse"), ForgetStep::Armed);
        assert_eq!(ui.click_forget("Lighthouse"), ForgetStep::Confirmed("Lighthouse".into()));
        assert_eq!(ui.confirm_forget, None);
    }
}
