//! Pure screen-region geometry, pixel cropping, and OCR text ranking helpers.

/// A clamped, non-empty selection rectangle in virtual-screen pixel coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Minimum side length (in pixels) for a drag to count as a text selection instead of a stray click.
pub const MIN_SIDE: i32 = 8;

/// Normalizes two drag endpoints against a surface of `(max_w, max_h)` pixels.
/// Returns `None` when the resulting region is smaller than `MIN_SIDE` on either axis.
pub fn normalize_selection(x0: i32, y0: i32, x1: i32, y1: i32, max_w: i32, max_h: i32) -> Option<Selection> {
    if max_w < MIN_SIDE || max_h < MIN_SIDE {
        return None;
    }
    let ax = x0.clamp(0, max_w);
    let bx = x1.clamp(0, max_w);
    let ay = y0.clamp(0, max_h);
    let by = y1.clamp(0, max_h);
    let x = ax.min(bx);
    let y = ay.min(by);
    let w = (ax - bx).abs();
    let h = (ay - by).abs();
    (w >= MIN_SIDE && h >= MIN_SIDE).then_some(Selection { x, y, w, h })
}

/// Crops `sel` from a top-down tightly packed BGRA8 buffer of `(src_w, src_h)` pixels,
/// forcing alpha to `0xFF` so GDI captures stay opaque for OCR.
pub fn crop_bgra(src: &[u8], src_w: usize, src_h: usize, sel: Selection) -> Vec<u8> {
    if sel.x < 0 || sel.y < 0 || sel.w <= 0 || sel.h <= 0 {
        return Vec::new();
    }
    let (x, y, w, h) = (sel.x as usize, sel.y as usize, sel.w as usize, sel.h as usize);
    if x + w > src_w || y + h > src_h || src.len() < src_w * src_h * 4 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(w * h * 4);
    for row in y..y + h {
        let start = (row * src_w + x) * 4;
        for px in src[start..start + w * 4].as_chunks::<4>().0 {
            out.extend_from_slice(&[px[0], px[1], px[2], 0xFF]);
        }
    }
    out
}

/// Joins recognized OCR lines into clean multi-line clipboard text.
pub fn join_lines(lines: &[String]) -> String {
    lines.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n")
}

/// Scores an OCR candidate by meaningful alphanumeric characters (works across Latin, Arabic, CJK, etc.).
fn score(text: &str) -> usize {
    text.chars().filter(|c| c.is_alphanumeric()).count()
}

/// Picks the best non-empty OCR result across tried recognizer languages, preserving priority on ties.
pub fn best_result(candidates: &[String]) -> Option<String> {
    let mut best: Option<(&str, usize)> = None;
    for raw in candidates {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let s = score(trimmed);
        let better = match best {
            None => true,
            Some((_, prev)) => s > prev,
        };
        if better {
            best = Some((trimmed, s));
        }
    }
    best.map(|(t, _)| t.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_clamps_and_rejects_tiny_drags() {
        assert_eq!(normalize_selection(100, 80, 20, 10, 200, 100), Some(Selection { x: 20, y: 10, w: 80, h: 70 }));
        assert_eq!(normalize_selection(-20, 5, 250, 150, 200, 100), Some(Selection { x: 0, y: 5, w: 200, h: 95 }));
        assert_eq!(normalize_selection(10, 10, 15, 50, 200, 100), None);
        assert_eq!(normalize_selection(10, 10, 50, 14, 200, 100), None);
    }

    #[test]
    fn crops_bgra_and_forces_opaque_alpha() {
        // 3x2 image; each pixel encodes (x, y, 99, 0)
        let mut src = Vec::new();
        for y in 0..2u8 {
            for x in 0..3u8 {
                src.extend_from_slice(&[x, y, 99, 0]);
            }
        }
        let cropped = crop_bgra(&src, 3, 2, Selection { x: 1, y: 0, w: 2, h: 2 });
        assert_eq!(cropped, vec![1, 0, 99, 255, 2, 0, 99, 255, 1, 1, 99, 255, 2, 1, 99, 255]);
    }

    #[test]
    fn joins_lines_and_picks_strongest_multilingual_candidate() {
        assert_eq!(join_lines(&["  Hello  ".into(), "".into(), "World".into()]), "Hello\nWorld");
        // English engine returns punctuation noise on Arabic text; Arabic engine wins.
        let candidates = vec![",,, .".into(), "مرحبا بالعالم".into()];
        assert_eq!(best_result(&candidates).as_deref(), Some("مرحبا بالعالم"));
        // On equal scores, earlier (higher-priority) candidate is kept.
        let tied = vec!["Smooth 0.6".into(), "Smooth 0.6".into()];
        assert_eq!(best_result(&tied).as_deref(), Some("Smooth 0.6"));
        assert_eq!(best_result(&["   ".into(), "".into()]), None);
    }
}
