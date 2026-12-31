//! Reads the words in a picture or screen capture with what Windows brings along. Nothing leaves the computer.
use std::collections::HashSet;
use windows::core::*;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::{DataWriter, IRandomAccessStream};
use windows::Win32::Foundation::E_OUTOFMEMORY;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::WinRT::{CreateRandomAccessStreamOverStream, RoInitialize, BSOS_DEFAULT, RO_INIT_MULTITHREADED};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};

/// Top-down 32-bit BGRA capture of the entire virtual desktop.
pub struct ScreenShot {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub bgra: Vec<u8>,
}

/// Captures the entire virtual desktop (all monitors) into a top-down BGRA8 pixel buffer.
pub fn capture_screen() -> Option<ScreenShot> {
    unsafe {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        if w <= 0 || h <= 0 {
            return None;
        }
        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }
        let mem = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let Ok(dib) = CreateDIBSection(Some(mem), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
            return None;
        };
        let old = SelectObject(mem, dib.into());
        let ok = BitBlt(mem, 0, 0, w, h, Some(screen), x, y, SRCCOPY | CAPTUREBLT).is_ok();
        let bgra = if ok && !bits.is_null() { std::slice::from_raw_parts(bits as *const u8, (w as usize) * (h as usize) * 4).to_vec() } else { Vec::new() };
        SelectObject(mem, old);
        let _ = DeleteObject(dib.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        (!bgra.is_empty()).then_some(ScreenShot { x, y, w, h, bgra })
    }
}

fn downsample_half(bgra: &[u8], w: u32, h: u32) -> (Vec<u8>, u32, u32) {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut out = Vec::with_capacity((nw * nh * 4) as usize);
    for y in 0..nh {
        let sy = (y * 2) as usize;
        for x in 0..nw {
            let i = (sy * w as usize + (x * 2) as usize) * 4;
            out.extend_from_slice(&bgra[i..i + 4]);
        }
    }
    (out, nw, nh)
}

/// Runs Windows' built-in OCR on a tightly packed top-down BGRA8 image.
pub fn recognize(bgra: &[u8], w: u32, h: u32, preferred_code: Option<&str>) -> Option<String> {
    if w == 0 || h == 0 || bgra.len() < (w as usize) * (h as usize) * 4 {
        return None;
    }
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let max_dim = OcrEngine::MaxImageDimension().unwrap_or(4096).max(256);
    let mut owned;
    let (mut pixels, mut pw, mut ph) = (bgra, w, h);
    while pw > max_dim || ph > max_dim {
        let (next, nw, nh) = downsample_half(pixels, pw, ph);
        owned = next;
        pixels = &owned;
        pw = nw;
        ph = nh;
    }
    let writer = DataWriter::new().ok()?;
    writer.WriteBytes(pixels).ok()?;
    let buffer = writer.DetachBuffer().ok()?;
    let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(&buffer, BitmapPixelFormat::Bgra8, pw as i32, ph as i32, BitmapAlphaMode::Premultiplied).ok()?;

    let mut engines = Vec::new();
    let mut seen = HashSet::new();
    let mut push_engine = |engine: OcrEngine| {
        if engines.len() >= 4 {
            return;
        }
        let tag = engine.RecognizerLanguage().and_then(|l| l.LanguageTag()).map(|t| t.to_string().to_ascii_lowercase()).unwrap_or_default();
        if tag.is_empty() || seen.insert(tag) {
            engines.push(engine);
        }
    };

    let available: Vec<_> = OcrEngine::AvailableRecognizerLanguages().map(|v| v.into_iter().collect()).unwrap_or_default();
    if let Some(code) = preferred_code.map(str::trim).filter(|s| !s.is_empty()) {
        let prefix = code.to_ascii_lowercase();
        for lang in &available {
            if let Ok(tag) = lang.LanguageTag() {
                let t = tag.to_string().to_ascii_lowercase();
                if t == prefix || t.starts_with(&format!("{prefix}-")) {
                    if let Ok(engine) = OcrEngine::TryCreateFromLanguage(lang) {
                        push_engine(engine);
                    }
                }
            }
        }
    }
    if let Ok(engine) = OcrEngine::TryCreateFromUserProfileLanguages() {
        push_engine(engine);
    }
    for lang in &available {
        if let Ok(engine) = OcrEngine::TryCreateFromLanguage(lang) {
            push_engine(engine);
        }
    }

    let mut candidates = Vec::with_capacity(engines.len());
    for engine in engines {
        if let Ok(op) = engine.RecognizeAsync(&bitmap) {
            if let Ok(res) = op.join() {
                if let Ok(lines) = res.Lines() {
                    let text_lines: Vec<String> = lines.into_iter().filter_map(|l| l.Text().ok().map(|s| s.to_string())).collect();
                    let joined = smooth_core::ocr::join_lines(&text_lines);
                    if !joined.is_empty() {
                        candidates.push(joined);
                    }
                }
            }
        }
    }
    smooth_core::ocr::best_result(&candidates)
}

/// For one of the user's languages, or else for any that is installed. An error if there is none.
fn engine() -> Result<OcrEngine> {
    OcrEngine::TryCreateFromUserProfileLanguages().or_else(|e| {
        let installed = OcrEngine::AvailableRecognizerLanguages()?;
        installed.into_iter().find_map(|l| OcrEngine::TryCreateFromLanguage(&l).ok()).ok_or(e)
    })
}
/// Is there a language Windows can read?
pub fn ready() -> bool {
    engine().is_ok()
}
/// A line of text for each line in the picture; none if there are no words in it. Takes a while.
pub fn read(path: &str) -> Result<Vec<String>> {
    let bytes = crate::vault::read(path)?;
    let stream: IRandomAccessStream = unsafe {
        let s = SHCreateMemStream(Some(&bytes)).ok_or(Error::from(E_OUTOFMEMORY))?;
        CreateRandomAccessStreamOverStream(&s, BSOS_DEFAULT)?
    };
    let picture = BitmapDecoder::CreateAsync(&stream)?.join()?.GetSoftwareBitmapConvertedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied)?.join()?;
    let found = engine()?.RecognizeAsync(&picture)?.join()?;
    Ok(found.Lines()?.into_iter().filter_map(|l| l.Text().ok()).map(|t| t.to_string()).collect())
}
