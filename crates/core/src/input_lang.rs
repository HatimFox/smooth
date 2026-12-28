//! Keyboard input language codes and layout cycling.

/// Primary language subtag from a Windows locale name such as `en-US` or `ar-MA`, uppercased.
pub fn short_code(locale: &str) -> String {
    locale.split(['-', '_']).next().unwrap_or("").trim().to_ascii_uppercase()
}

/// Whether two Windows keyboard layout handles (`HKL`) refer to the same layout or primary language.
pub fn same_layout(a: isize, b: isize) -> bool {
    a != 0 && (a == b || (a as u16) == (b as u16))
}

/// The next layout after `current` in Windows order, or `None` when fewer than two layouts exist.
pub fn next_layout(all: &[isize], current: isize) -> Option<isize> {
    if all.len() < 2 {
        return None;
    }
    let pos = all.iter().position(|&h| h == current).or_else(|| all.iter().position(|&h| same_layout(h, current)));
    Some(all[pos.map_or(0, |i| (i + 1) % all.len())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_uppercase_short_codes() {
        assert_eq!(short_code("en-US"), "EN");
        assert_eq!(short_code("ar-MA"), "AR");
        assert_eq!(short_code("zh_Hans_CN"), "ZH");
        assert_eq!(short_code(" fr "), "FR");
        assert_eq!(short_code(""), "");
    }

    #[test]
    fn cycles_layouts_with_langid_fallback() {
        assert_eq!(next_layout(&[], 0), None);
        assert_eq!(next_layout(&[0x0409_0409], 0x0409_0409), None);
        let layouts = [0x0409_0409, 0x0401_1801, 0x040C_040C];
        assert_eq!(next_layout(&layouts, 0x0409_0409), Some(0x0401_1801));
        assert_eq!(next_layout(&layouts, 0x0401_1801), Some(0x040C_040C));
        assert_eq!(next_layout(&layouts, 0x040C_040C), Some(0x0409_0409));
        // Falls back to matching the low 16-bit language identifier when the upper device bits differ.
        assert_eq!(next_layout(&layouts, 0xF001_1801), Some(0x040C_040C));
        assert!(!same_layout(0, 0));
        assert!(same_layout(0x0401_1801, 0xF001_1801));
    }
}
