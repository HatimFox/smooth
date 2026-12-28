//! Virtual desktop GUID parsing and index stepping.

/// Formats a Windows 16-byte little-endian GUID as `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}`.
pub fn format_guid(b: &[u8; 16]) -> String {
    let d1 = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let d2 = u16::from_le_bytes([b[4], b[5]]);
    let d3 = u16::from_le_bytes([b[6], b[7]]);
    format!("{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}", d1, d2, d3, b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15])
}

/// Parses a single 16-byte GUID value from the Windows registry.
pub fn parse_guid(b: &[u8]) -> Option<String> {
    let arr: &[u8; 16] = b.try_into().ok()?;
    Some(format_guid(arr))
}

/// Parses a concatenated `VirtualDesktopIDs` byte array into formatted GUID strings.
pub fn parse_ids(raw: &[u8]) -> Vec<String> {
    raw.as_chunks::<16>().0.iter().map(format_guid).collect()
}

/// Direction (`true` = right) and step count to move from desktop `from` to `to`.
pub fn switch_plan(from: usize, to: usize) -> Option<(bool, usize)> {
    let diff = to as isize - from as isize;
    (diff != 0).then_some((diff > 0, diff.unsigned_abs()))
}

/// Whether stepping one desktop left (`false`) or right (`true`) stays within bounds.
pub fn can_step(active: usize, total: usize, right: bool) -> bool {
    if right {
        active + 1 < total
    } else {
        active > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows_guid_bytes() {
        let bytes: [u8; 16] = [0x59, 0x55, 0x16, 0x40, 0xB7, 0xC1, 0xC0, 0x45, 0x81, 0xC3, 0x75, 0x97, 0x6B, 0x6D, 0x60, 0xA2];
        assert_eq!(parse_guid(&bytes).as_deref(), Some("{40165559-C1B7-45C0-81C3-75976B6D60A2}"));
        assert_eq!(parse_guid(&bytes[..8]), None);
        let mut two = Vec::from(bytes);
        two.extend_from_slice(&bytes);
        two.extend_from_slice(&[0xFF; 3]);
        assert_eq!(parse_ids(&two).len(), 2);
    }

    #[test]
    fn plans_steps_and_respects_bounds() {
        assert_eq!(switch_plan(1, 1), None);
        assert_eq!(switch_plan(0, 2), Some((true, 2)));
        assert_eq!(switch_plan(3, 1), Some((false, 2)));
        assert!(!can_step(0, 3, false));
        assert!(can_step(0, 3, true));
        assert!(can_step(2, 3, false));
        assert!(!can_step(2, 3, true));
        assert!(!can_step(0, 1, true));
    }
}
