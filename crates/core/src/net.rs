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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_enabled_adapter_over_first_software_off_adapter() {
        let list = [AdapterChoice { id: 1, connected: false, radio_on: false, ready: true }, AdapterChoice { id: 2, connected: false, radio_on: true, ready: true }];
        assert_eq!(pick_adapter(&list, None), Some(2));
        assert_eq!(pick_adapter(&list, Some(1)), Some(1));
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
}
