//! Instant, zero-dependency, offline unit and colour conversions (`HEX <-> RGB`, length, weight,
//! temperature, volume, speed, data, time) shared by Start search and the offline Companion agent.

/// Result of an instant offline conversion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conversion {
    /// Concise output value ready to display as the headline and copy to the clipboard.
    pub value: String,
    /// Full human-readable equation or breakdown.
    pub summary: String,
    /// `true` when this conversion is a colour format conversion (`HEX <-> RGB`).
    pub is_color: bool,
}

/// Evaluates an offline unit or colour conversion query (English & Arabic, including Arabic-Indic digits).
pub fn eval(raw: &str) -> Option<Conversion> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    try_color(trimmed).or_else(|| try_unit(trimmed))
}

fn fmt_num(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    if (v - v.round()).abs() < 1e-6 && v.abs() < 1e15 {
        let r = v.round() as i64;
        return r.to_string();
    }
    let abs = v.abs();
    let s = if abs >= 1.0 { format!("{v:.2}") } else { format!("{v:.4}") };
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0" } else { s }.to_string()
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (u16, u8, u8) {
    let (rf, gf, bf) = (r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0);
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) * 0.5;
    let d = max - min;
    if d.abs() < 1e-9 {
        return (0, 0, (l * 100.0).round() as u8);
    }
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let mut h = if (max - rf).abs() < 1e-9 {
        (gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }
    } else if (max - gf).abs() < 1e-9 {
        (bf - rf) / d + 2.0
    } else {
        (rf - gf) / d + 4.0
    };
    h *= 60.0;
    ((h.round() as i32).rem_euclid(360) as u16, (s * 100.0).round() as u8, (l * 100.0).round() as u8)
}

fn parse_hex_color(token: &str) -> Option<(u8, u8, u8)> {
    let hex = token.strip_prefix('#').unwrap_or(token);
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    match hex.len() {
        3 => {
            let b = hex.as_bytes();
            let dup = |c: u8| -> Option<u8> {
                let d = (c as char).to_digit(16)? as u8;
                Some((d << 4) | d)
            };
            Some((dup(b[0])?, dup(b[1])?, dup(b[2])?))
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some((r, g, b))
        }
        _ => None,
    }
}

fn normalize_digits_only(raw: &str) -> String {
    raw.chars()
        .map(|ch| match ch {
            '٠' | '۰' => '0',
            '١' | '۱' => '1',
            '٢' | '۲' => '2',
            '٣' | '۳' => '3',
            '٤' | '۴' => '4',
            '٥' | '۵' => '5',
            '٦' | '۶' => '6',
            '٧' | '۷' => '7',
            '٨' | '۸' => '8',
            '٩' | '۹' => '9',
            c => c,
        })
        .collect()
}

fn try_color(raw: &str) -> Option<Conversion> {
    let s = normalize_digits_only(raw);
    let lower = s.trim().to_lowercase();

    // 1. HEX -> RGB: `#3b82f6`, `#fff`, `#3b82f6 to rgb`, `3b82f6 to rgb`, `hex #3b82f6 to rgb`.
    let has_rgb_hint = lower.contains("rgb") || lower.contains("hsl");
    let has_hex_hint = lower.contains("hex") || lower.contains("لون") || lower.contains("color") || lower.contains("colour");
    for tok in s.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')')) {
        if tok.is_empty() {
            continue;
        }
        let explicit_hash = tok.starts_with('#');
        if !explicit_hash && !(has_rgb_hint && tok.len() == 6 && tok.bytes().any(|b| b.is_ascii_alphabetic())) {
            continue;
        }
        // Only treat `#xxx`/`#xxxxxx` as a colour conversion when it stands alone or is paired with a colour/conversion word.
        let non_empty_tokens = s.split_whitespace().count();
        if explicit_hash && non_empty_tokens > 1 && !(has_rgb_hint || has_hex_hint || lower.contains("to ") || lower.contains("إلى") || lower.contains("الى")) {
            continue;
        }
        if let Some((r, g, b)) = parse_hex_color(tok) {
            let hex = format!("#{r:02X}{g:02X}{b:02X}");
            let rgb = format!("rgb({r}, {g}, {b})");
            let (h, sat, lit) = rgb_to_hsl(r, g, b);
            let hsl = format!("hsl({h}°, {sat}%, {lit}%)");
            let value = if lower.contains("hsl") && !lower.contains("rgb") { hsl.clone() } else { rgb.clone() };
            return Some(Conversion { value, summary: format!("{hex} = {rgb} · {hsl}"), is_color: true });
        }
    }

    // 2. RGB -> HEX: `rgb(59, 130, 246)`, `rgb 59 130 246`, `59, 130, 246 to hex`, `59 130 246 إلى hex`.
    let explicit_rgb = lower.starts_with("rgb(") || lower.starts_with("rgb ");
    let wants_hex = lower.contains("hex") || lower.contains("هيكس") || lower.contains("هكس");
    if explicit_rgb || wants_hex {
        let nums: Vec<u16> = lower.split(|c: char| !c.is_ascii_digit()).filter(|t| !t.is_empty()).filter_map(|t| t.parse::<u16>().ok()).collect();
        if nums.len() == 3 && nums.iter().all(|&n| n <= 255) {
            let (r, g, b) = (nums[0] as u8, nums[1] as u8, nums[2] as u8);
            let hex = format!("#{r:02X}{g:02X}{b:02X}");
            let rgb = format!("rgb({r}, {g}, {b})");
            let (h, sat, lit) = rgb_to_hsl(r, g, b);
            let hsl = format!("hsl({h}°, {sat}%, {lit}%)");
            return Some(Conversion { value: hex.clone(), summary: format!("{rgb} = {hex} · {hsl}"), is_color: true });
        }
    }
    None
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dim {
    Length,
    Mass,
    Temp,
    Volume,
    Speed,
    Data,
    Time,
}

#[derive(Clone, Copy)]
struct Unit {
    dim: Dim,
    /// Factor to the dimension's base unit (unused for `Dim::Temp`).
    factor: f64,
    label: &'static str,
    temp_kind: u8,
}

fn lookup_unit(u: &str) -> Option<Unit> {
    let unit = |dim, factor, label| Some(Unit { dim, factor, label, temp_kind: 0 });
    match u {
        // Length (base: meter)
        "mm" | "millimeter" | "millimeters" | "millimetre" | "millimetres" | "مم" | "ملم" | "مليمتر" => unit(Dim::Length, 0.001, " mm"),
        "cm" | "centimeter" | "centimeters" | "centimetre" | "centimetres" | "سم" | "سنتيمتر" => unit(Dim::Length, 0.01, " cm"),
        "m" | "meter" | "meters" | "metre" | "metres" | "متر" | "امتار" => unit(Dim::Length, 1.0, " m"),
        "km" | "kilometer" | "kilometers" | "kilometre" | "kilometres" | "كم" | "كيلومتر" => unit(Dim::Length, 1000.0, " km"),
        "in" | "inch" | "inches" | "بوصه" | "انش" => unit(Dim::Length, 0.0254, " in"),
        "ft" | "foot" | "feet" | "قدم" | "اقدام" => unit(Dim::Length, 0.3048, " ft"),
        "yd" | "yard" | "yards" | "يارده" => unit(Dim::Length, 0.9144, " yd"),
        "mi" | "mile" | "miles" | "ميل" | "اميال" => unit(Dim::Length, 1609.344, " mi"),

        // Mass / Weight (base: gram)
        "mg" | "milligram" | "milligrams" | "مغ" | "ملغ" | "مليغرام" => unit(Dim::Mass, 0.001, " mg"),
        "g" | "gm" | "gram" | "grams" | "غ" | "غرام" | "جم" | "جرام" => unit(Dim::Mass, 1.0, " g"),
        "kg" | "kilogram" | "kilograms" | "كغ" | "كجم" | "كيلو" | "كيلوغرام" | "كيلوجرام" => unit(Dim::Mass, 1000.0, " kg"),
        "oz" | "ounce" | "ounces" | "اونصه" | "اوقيه" => unit(Dim::Mass, 28.349523125, " oz"),
        "lb" | "lbs" | "pound" | "pounds" | "رطل" | "باوند" => unit(Dim::Mass, 453.59237, " lb"),
        "t" | "ton" | "tons" | "tonne" | "tonnes" | "طن" => unit(Dim::Mass, 1_000_000.0, " t"),

        // Temperature
        "c" | "celsius" | "centigrade" | "مئويه" | "مئوي" | "سيلسيوس" => Some(Unit { dim: Dim::Temp, factor: 1.0, label: "°C", temp_kind: 1 }),
        "f" | "fahrenheit" | "فهرنهايت" => Some(Unit { dim: Dim::Temp, factor: 1.0, label: "°F", temp_kind: 2 }),
        "k" | "kelvin" | "كلفن" => Some(Unit { dim: Dim::Temp, factor: 1.0, label: " K", temp_kind: 3 }),

        // Volume (base: milliliter)
        "ml" | "milliliter" | "milliliters" | "millilitre" | "millilitres" | "مل" => unit(Dim::Volume, 1.0, " mL"),
        "l" | "liter" | "liters" | "litre" | "litres" | "لتر" => unit(Dim::Volume, 1000.0, " L"),
        "gal" | "gallon" | "gallons" | "غالون" | "جالون" => unit(Dim::Volume, 3785.411784, " gal"),

        // Speed (base: m/s)
        "mps" | "ms" => unit(Dim::Speed, 1.0, " m/s"),
        "kmh" | "kph" => unit(Dim::Speed, 1.0 / 3.6, " km/h"),
        "mph" => unit(Dim::Speed, 0.44704, " mph"),

        // Data storage (base: byte, binary 1024)
        "b" | "byte" | "bytes" | "بايت" => unit(Dim::Data, 1.0, " B"),
        "kb" | "kilobyte" | "kilobytes" | "كيلوبايت" => unit(Dim::Data, 1024.0, " KB"),
        "mb" | "megabyte" | "megabytes" | "ميغابايت" | "ميجابايت" => unit(Dim::Data, 1024.0 * 1024.0, " MB"),
        "gb" | "gigabyte" | "gigabytes" | "غيغابايت" | "جيجابايت" => unit(Dim::Data, 1024.0 * 1024.0 * 1024.0, " GB"),
        "tb" | "terabyte" | "terabytes" | "تيرابايت" => unit(Dim::Data, 1024.0 * 1024.0 * 1024.0 * 1024.0, " TB"),

        // Time (base: second)
        "s" | "sec" | "secs" | "second" | "seconds" | "ثانيه" | "ثواني" => unit(Dim::Time, 1.0, " s"),
        "min" | "mins" | "minute" | "minutes" | "دقيقه" | "دقائق" => unit(Dim::Time, 60.0, " min"),
        "h" | "hr" | "hrs" | "hour" | "hours" | "ساعه" | "ساعات" => unit(Dim::Time, 3600.0, " h"),
        "d" | "day" | "days" | "يوم" | "ايام" => unit(Dim::Time, 86400.0, " days"),

        _ => None,
    }
}

fn convert_value(val: f64, from: Unit, to: Unit) -> Option<f64> {
    if from.dim != to.dim {
        return None;
    }
    if from.dim == Dim::Temp {
        if from.temp_kind == to.temp_kind {
            return None;
        }
        let c = match from.temp_kind {
            1 => val,
            2 => (val - 32.0) * 5.0 / 9.0,
            3 => val - 273.15,
            _ => return None,
        };
        let out = match to.temp_kind {
            1 => c,
            2 => c * 9.0 / 5.0 + 32.0,
            3 => c + 273.15,
            _ => return None,
        };
        return Some(out);
    }
    if (from.factor - to.factor).abs() < 1e-12 && from.label == to.label {
        return None;
    }
    Some(val * from.factor / to.factor)
}

fn try_unit(raw: &str) -> Option<Conversion> {
    // Normalize Arabic digits, letter variants, °, and `km/h` -> `kmh`, `m/s` -> `mps`.
    let pre = raw.replace("km/h", "kmh").replace("KM/H", "kmh").replace("m/s", "mps").replace("M/S", "mps").replace("->", " to ").replace('=', " to ");
    let mut clean = String::with_capacity(pre.len());
    for ch in pre.chars() {
        match ch {
            '٠' | '۰' => clean.push('0'),
            '١' | '۱' => clean.push('1'),
            '٢' | '۲' => clean.push('2'),
            '٣' | '۳' => clean.push('3'),
            '٤' | '۴' => clean.push('4'),
            '٥' | '۵' => clean.push('5'),
            '٦' | '۶' => clean.push('6'),
            '٧' | '۷' => clean.push('7'),
            '٨' | '۸' => clean.push('8'),
            '٩' | '۹' => clean.push('9'),
            'أ' | 'إ' | 'آ' | 'ٱ' => clean.push('ا'),
            'ة' => clean.push('ه'),
            'ى' => clean.push('ي'),
            '°' | '\u{064B}'..='\u{065F}' | '\u{0670}' | '\u{0640}' => {}
            ',' => clean.push('.'),
            c if c.is_alphanumeric() || c == '.' || c == '-' => {
                for lc in c.to_lowercase() {
                    clean.push(lc);
                }
            }
            _ => clean.push(' '),
        }
    }

    // Split stuck number+unit tokens like `100km`, `-10c`, `70كغ` into `["100", "km"]`.
    let mut parts: Vec<String> = vec![];
    for tok in clean.split_whitespace() {
        let lead_minus = usize::from(tok.starts_with('-'));
        let split_at = tok.char_indices().skip(lead_minus).find(|&(_, c)| !c.is_ascii_digit() && c != '.').map(|(i, _)| i);
        if let Some(i) = split_at {
            if i > lead_minus {
                parts.push(tok[..i].to_string());
                parts.push(tok[i..].to_string());
                continue;
            }
        }
        parts.push(tok.to_string());
    }

    // Match `<num> <from> (to|in|into|as|الي|ل) <to>` (also supporting Arabic prefixed `ل` like `لميل`).
    for i in 0..parts.len() {
        let Ok(val) = parts[i].parse::<f64>() else { continue };
        if !val.is_finite() {
            continue;
        }
        let Some(from) = parts.get(i + 1).and_then(|u| lookup_unit(u)) else { continue };
        let sep = parts.get(i + 2).map(String::as_str);
        let to_unit = if matches!(sep, Some("to" | "in" | "into" | "as" | "الي" | "ل")) {
            parts.get(i + 3).and_then(|u| lookup_unit(u))
        } else if let Some(s) = sep.and_then(|s| s.strip_prefix('ل')) {
            lookup_unit(s)
        } else {
            None
        };
        let Some(to) = to_unit else { continue };
        let Some(out) = convert_value(val, from, to) else { continue };
        let value = format!("{}{}", fmt_num(out), to.label);
        let summary = format!("{}{} = {value}", fmt_num(val), from.label);
        return Some(Conversion { value, summary, is_color: false });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_length_mass_temp_data_and_arabic_units() {
        let r = eval("100 km to mi").unwrap();
        assert_eq!(r.value, "62.14 mi");
        assert!(!r.is_color);

        assert_eq!(eval("50 cm to in").unwrap().value, "19.69 in");
        assert_eq!(eval("2 m to ft").unwrap().value, "6.56 ft");
        assert_eq!(eval("100°C to F").unwrap().value, "212°F");
        assert_eq!(eval("32 f to c").unwrap().value, "0°C");
        assert_eq!(eval("0 c to k").unwrap().value, "273.15 K");
        assert_eq!(eval("70 kg to lb").unwrap().value, "154.32 lb");
        assert_eq!(eval("16 oz to g").unwrap().value, "453.59 g");
        assert_eq!(eval("2 gb to mb").unwrap().value, "2048 MB");
        assert_eq!(eval("١٠٠ كم إلى ميل").unwrap().value, "62.14 mi");
        assert_eq!(eval("70 كغ إلى رطل").unwrap().value, "154.32 lb");
        assert_eq!(eval("10 km to kg"), None);
        assert_eq!(eval("10 km to km"), None);
    }

    #[test]
    fn converts_hex_and_rgb_colours_both_ways() {
        let hex = eval("#3b82f6").unwrap();
        assert!(hex.is_color);
        assert_eq!(hex.value, "rgb(59, 130, 246)");
        assert!(hex.summary.contains("#3B82F6") && hex.summary.contains("hsl("));

        let short = eval("#fff to rgb").unwrap();
        assert_eq!(short.value, "rgb(255, 255, 255)");

        let rgb = eval("rgb(59, 130, 246)").unwrap();
        assert!(rgb.is_color);
        assert_eq!(rgb.value, "#3B82F6");

        let plain_rgb = eval("59, 130, 246 to hex").unwrap();
        assert_eq!(plain_rgb.value, "#3B82F6");

        assert_eq!(eval("rgb(300, 0, 0)"), None);
        assert_eq!(eval("notepad"), None);
    }
}
