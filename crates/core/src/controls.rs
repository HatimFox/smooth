//! Small pure calculations shared by Quick settings, Start, and wheel controls.

/// Mean brightness across all connected displays, or `None` if no controllable displays exist.
pub fn average_brightness(levels: &[f32]) -> Option<f32> {
    (!levels.is_empty()).then(|| levels.iter().sum::<f32>() / levels.len() as f32)
}

/// Accumulates mouse wheel deltas and returns whole steps of `notch`, resetting on direction reversal.
pub fn wheel_steps(accum: &mut i32, delta: i32, notch: i32) -> i32 {
    if notch <= 0 || delta == 0 {
        return 0;
    }
    if *accum != 0 && accum.signum() != delta.signum() {
        *accum = 0;
    }
    *accum += delta;
    let steps = *accum / notch;
    *accum -= steps * notch;
    steps
}

/// Applies `steps` increments of `step` to a normalized `[0.0, 1.0]` slider value.
pub fn step_value(current: f32, steps: i32, step: f32) -> f32 {
    (current + steps as f32 * step).clamp(0.0, 1.0)
}

/// Prefers the user's configured display name from settings, falling back to the system account name.
pub fn display_name<'a>(configured: &'a str, system_user: &'a str) -> &'a str {
    let trimmed = configured.trim();
    if !trimmed.is_empty() {
        trimmed
    } else {
        system_user
    }
}

/// Windows Nearby Sharing mode (`NearShareChannelUserAuthzPolicy`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NearbySharing {
    #[default]
    Off,
    MyDevices,
    Everyone,
}

impl NearbySharing {
    pub fn from_policy(value: u32) -> Self {
        match value {
            1 => Self::MyDevices,
            2 => Self::Everyone,
            _ => Self::Off,
        }
    }

    pub fn policy(self) -> u32 {
        match self {
            Self::Off => 0,
            Self::MyDevices => 1,
            Self::Everyone => 2,
        }
    }

    pub fn active(self) -> bool {
        self != Self::Off
    }

    /// Cycles through Nearby Sharing modes: Off → My devices → Everyone → Off.
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::MyDevices,
            Self::MyDevices => Self::Everyone,
            Self::Everyone => Self::Off,
        }
    }
}

/// Windows display projection topology (`DISPLAYCONFIG_TOPOLOGY_*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Projection {
    Internal,
    Clone,
    Extend,
    External,
}

impl Projection {
    pub const ALL: [Self; 4] = [Self::Internal, Self::Clone, Self::Extend, Self::External];

    pub fn from_topology(bits: i32) -> Option<Self> {
        match bits {
            1 => Some(Self::Internal),
            2 => Some(Self::Clone),
            4 => Some(Self::Extend),
            8 => Some(Self::External),
            _ => None,
        }
    }

    pub fn is_multi(self) -> bool {
        matches!(self, Self::Clone | Self::Extend | Self::External)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn averages_brightness_across_multiple_displays() {
        assert_eq!(average_brightness(&[]), None);
        assert_eq!(average_brightness(&[0.5]), Some(0.5));
        assert!((average_brightness(&[0.5, 0.3]).unwrap() - 0.4).abs() < 1e-6);
        assert!((average_brightness(&[0.2, 0.6, 1.0]).unwrap() - 0.6).abs() < 1e-6);
    }

    #[test]
    fn wheel_steps_handle_fine_scroll_and_direction_reversal() {
        let mut acc = 0;
        assert_eq!(wheel_steps(&mut acc, 30, 60), 0);
        assert_eq!(wheel_steps(&mut acc, 30, 60), 1);
        assert_eq!(acc, 0);
        // Reversing direction discards stale partial scroll in the old direction.
        assert_eq!(wheel_steps(&mut acc, 45, 60), 0);
        assert_eq!(wheel_steps(&mut acc, -60, 60), -1);
        assert_eq!(acc, 0);
        assert_eq!(wheel_steps(&mut acc, 120, 60), 2);
        assert!((step_value(0.98, 2, 0.025) - 1.0).abs() < 1e-6);
        assert!((step_value(0.01, -2, 0.025) - 0.0).abs() < 1e-6);
    }

    #[test]
    fn configured_name_takes_priority_over_system_username() {
        assert_eq!(display_name("Hatim Taalaby", "hatim"), "Hatim Taalaby");
        assert_eq!(display_name("  Hatim  ", "hatim"), "Hatim");
        assert_eq!(display_name("   ", "hatim"), "hatim");
        assert_eq!(display_name("", "Hatim Taalaby"), "Hatim Taalaby");
    }

    #[test]
    fn nearby_sharing_cycles_and_maps_policy_values() {
        assert_eq!(NearbySharing::from_policy(0), NearbySharing::Off);
        assert_eq!(NearbySharing::from_policy(1), NearbySharing::MyDevices);
        assert_eq!(NearbySharing::from_policy(2), NearbySharing::Everyone);
        assert_eq!(NearbySharing::from_policy(99), NearbySharing::Off);

        assert!(!NearbySharing::Off.active());
        assert!(NearbySharing::MyDevices.active());
        assert!(NearbySharing::Everyone.active());

        let mut mode = NearbySharing::Off;
        mode = mode.next();
        assert_eq!((mode, mode.policy()), (NearbySharing::MyDevices, 1));
        mode = mode.next();
        assert_eq!((mode, mode.policy()), (NearbySharing::Everyone, 2));
        mode = mode.next();
        assert_eq!((mode, mode.policy()), (NearbySharing::Off, 0));
    }

    #[test]
    fn projection_maps_display_config_topology_bits() {
        assert_eq!(Projection::from_topology(1), Some(Projection::Internal));
        assert_eq!(Projection::from_topology(2), Some(Projection::Clone));
        assert_eq!(Projection::from_topology(4), Some(Projection::Extend));
        assert_eq!(Projection::from_topology(8), Some(Projection::External));
        assert_eq!(Projection::from_topology(0), None);
        assert!(!Projection::Internal.is_multi());
        assert!(Projection::Clone.is_multi());
        assert!(Projection::Extend.is_multi());
        assert!(Projection::External.is_multi());
    }
}
