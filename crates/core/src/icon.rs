//! Pure icon bitmap cleanup helpers (no Windows dependencies).

/// Detects and strips the hollow 1–3 px grey/white rectangular frame that Windows'
/// `IShellItemImageFactory` draws around small legacy icons (such as 32×32 `.exe` icons)
/// when asked for a larger size (64×64 / 96×96). Returns `true` if a frame was removed.
pub fn strip_shell_frame(bgra: &mut [u8], w: usize, h: usize) -> bool {
    if w < 24 || h < 24 || bgra.len() != w * h * 4 {
        return false;
    }
    let px = |x: usize, y: usize| -> [u8; 4] {
        let i = (y * w + x) * 4;
        [bgra[i], bgra[i + 1], bgra[i + 2], bgra[i + 3]]
    };
    let ring_stats = |d: usize| -> (usize, usize, usize, usize) {
        let (mut total, mut opaque, mut trans, mut mono) = (0, 0, 0, 0);
        let mut visit = |x: usize, y: usize| {
            let [b, g, r, a] = px(x, y);
            total += 1;
            if a > 12 {
                opaque += 1;
                let hi = r.max(g).max(b);
                let lo = r.min(g).min(b);
                if hi - lo <= 16 {
                    mono += 1;
                }
            } else {
                trans += 1;
            }
        };
        for x in d..w - d {
            visit(x, d);
            visit(x, h - 1 - d);
        }
        for y in d + 1..h - 1 - d {
            visit(d, y);
            visit(w - 1 - d, y);
        }
        (total, opaque, trans, mono)
    };
    let is_frame_ring = |d: usize| {
        let (tot, opq, _, mono) = ring_stats(d);
        tot > 0 && opq * 100 >= tot * 95 && mono * 100 >= opq * 95
    };
    let is_moat_ring = |d: usize| {
        let (tot, _, trans, _) = ring_stats(d);
        tot > 0 && trans * 100 >= tot * 95
    };

    let Some(thickness) = (1..=3).find(|&t| (0..t).all(&is_frame_ring) && is_moat_ring(t) && (w < 32 || h < 32 || is_moat_ring(t + 1))) else {
        return false;
    };

    // Ensure there is real icon content inside the moat so a frame-only glyph is never erased.
    let inner = thickness + 2;
    let has_inner = (inner..h - inner).any(|y| (inner..w - inner).any(|x| px(x, y)[3] > 12));
    if !has_inner {
        return false;
    }

    for y in 0..h {
        for x in 0..w {
            if x < thickness || x >= w - thickness || y < thickness || y >= h - thickness {
                let i = (y * w + x) * 4;
                bgra[i..i + 4].fill(0);
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw_ring(buf: &mut [u8], w: usize, h: usize, d: usize, color: [u8; 4]) {
        for x in d..w - d {
            for y in [d, h - 1 - d] {
                let i = (y * w + x) * 4;
                buf[i..i + 4].copy_from_slice(&color);
            }
        }
        for y in d + 1..h - 1 - d {
            for x in [d, w - 1 - d] {
                let i = (y * w + x) * 4;
                buf[i..i + 4].copy_from_slice(&color);
            }
        }
    }

    #[test]
    fn strips_windows_shell_small_icon_frame() {
        let (w, h) = (64, 64);
        let mut buf = vec![0u8; w * h * 4];
        // Reproduces Windows IShellItemImageFactory's 2px grey+white box around a centered 48x48 icon.
        draw_ring(&mut buf, w, h, 0, [160, 160, 160, 255]);
        draw_ring(&mut buf, w, h, 1, [255, 255, 255, 255]);
        for y in 8..56 {
            for x in 8..56 {
                let i = (y * w + x) * 4;
                buf[i..i + 4].copy_from_slice(&[20, 120, 240, 255]);
            }
        }
        assert!(strip_shell_frame(&mut buf, w, h));
        // Outer 2px frame is completely cleared.
        assert_eq!(&buf[0..4], &[0, 0, 0, 0]);
        assert_eq!(&buf[(w + 1) * 4..(w + 1) * 4 + 4], &[0, 0, 0, 0]);
        // Inner icon stays untouched.
        let center = (32 * w + 32) * 4;
        assert_eq!(&buf[center..center + 4], &[20, 120, 240, 255]);
    }

    #[test]
    fn keeps_solid_square_app_icons() {
        let (w, h) = (64, 64);
        let mut buf = vec![240u8; w * h * 4];
        assert!(!strip_shell_frame(&mut buf, w, h));
        assert_eq!(&buf[0..4], &[240, 240, 240, 240]);
    }

    #[test]
    fn keeps_colored_hollow_borders_and_empty_frames() {
        let (w, h) = (64, 64);
        let mut colored = vec![0u8; w * h * 4];
        draw_ring(&mut colored, w, h, 0, [255, 80, 20, 255]);
        for y in 16..48 {
            for x in 16..48 {
                let i = (y * w + x) * 4;
                colored[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        assert!(!strip_shell_frame(&mut colored, w, h));

        let mut empty = vec![0u8; w * h * 4];
        draw_ring(&mut empty, w, h, 0, [255, 255, 255, 255]);
        assert!(!strip_shell_frame(&mut empty, w, h));
    }
}
