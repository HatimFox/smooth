//! Pure parser and toggler for Windows' CloudStore Night Light (`bluelightreductionstate`) binary blob.

const HEADER: [u8; 4] = [0x43, 0x42, 0x01, 0x00];
const ON_FLAG: [u8; 2] = [0x10, 0x00];

/// Locates the inner `"CB\x01\x00"` payload header inside the CloudStore envelope.
fn inner_header(data: &[u8]) -> Option<usize> {
    if data.len() < 25 || !data.starts_with(&HEADER) {
        return None;
    }
    let off = data[4..].windows(HEADER.len()).position(|w| w == HEADER)?;
    Some(4 + off)
}

/// Returns whether Night Light is currently active from its `bluelightreductionstate` `Data` bytes.
pub fn is_enabled(data: &[u8]) -> Option<bool> {
    let inner = inner_header(data)?;
    let flag = data.get(inner + HEADER.len()..inner + HEADER.len() + ON_FLAG.len())?;
    Some(flag == ON_FLAG)
}

/// Flips the Night Light active flag inside `data`, updates the inner Bond blob length, and
/// increments the envelope LEB128 timestamp so Windows applies the change immediately.
pub fn toggle(data: &[u8]) -> Option<(Vec<u8>, bool)> {
    let inner = inner_header(data)?;
    if inner < 19 || data.get(inner - 3..inner - 1) != Some(&[0x2B, 0x0E]) {
        return None;
    }
    let len_idx = inner - 1;
    let flag_idx = inner + HEADER.len();
    let was_on = is_enabled(data)?;

    let mut out = data.to_vec();
    if was_on {
        out[len_idx] = out[len_idx].checked_sub(2)?;
        out.drain(flag_idx..flag_idx + ON_FLAG.len());
    } else {
        out[len_idx] = out[len_idx].checked_add(2)?;
        out.splice(flag_idx..flag_idx, ON_FLAG);
    }

    // Increment the envelope LEB128 sequence/timestamp starting at byte 10 (`2A 06 <varint>`).
    if out.get(8..10) == Some(&[0x2A, 0x06]) {
        for b in &mut out[10..inner - 4] {
            if *b == 0xFF {
                *b = 0x80;
            } else if *b < 0x80 {
                if *b < 0x7F {
                    *b += 1;
                }
                break;
            } else {
                *b += 1;
                break;
            }
        }
    }

    Some((out, !was_on))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_ON: [u8; 43] = [
        0x43, 0x42, 0x01, 0x00, 0x0A, 0x02, 0x01, 0x00, 0x2A, 0x06, 0x8E, 0xA2, 0x97, 0xD5, 0x06, 0x2A, 0x2B, 0x0E, 0x15, 0x43, 0x42, 0x01, 0x00, 0x10, 0x00, 0xD0, 0x0A, 0x02, 0xC6, 0x14, 0xD4, 0xC2,
        0xD7, 0x88, 0xD7, 0xE0, 0xD0, 0xEE, 0x01, 0x00, 0x00, 0x00, 0x00,
    ];

    #[test]
    fn reads_and_round_trips_windows_night_light_state() {
        assert_eq!(is_enabled(&SAMPLE_ON), Some(true));

        let (off, now) = toggle(&SAMPLE_ON).unwrap();
        assert!(!now);
        assert_eq!(off.len(), 41);
        assert_eq!(off[18], 0x13);
        assert_eq!(off[10], 0x8F);
        assert_eq!(is_enabled(&off), Some(false));

        let (on, now) = toggle(&off).unwrap();
        assert!(now);
        assert_eq!(on.len(), 43);
        assert_eq!(on[18], 0x15);
        assert_eq!(on[10], 0x90);
        assert_eq!(&on[23..25], &[0x10, 0x00]);
        assert_eq!(is_enabled(&on), Some(true));
    }

    #[test]
    fn carries_leb128_timestamp_without_clearing_continuation_bits() {
        let mut blob = SAMPLE_ON;
        blob[10] = 0xFF;
        blob[11] = 0xA2;
        let (toggled, _) = toggle(&blob).unwrap();
        assert_eq!(toggled[10], 0x80);
        assert_eq!(toggled[11], 0xA3);
    }

    #[test]
    fn rejects_empty_or_malformed_blobs() {
        assert_eq!(is_enabled(&[]), None);
        assert_eq!(is_enabled(&[0x43, 0x42, 0x01, 0x00]), None);
        assert_eq!(toggle(&[0; 43]), None);
    }
}
