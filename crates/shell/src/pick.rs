//! Picking a file, and picking a colour from the screen.
use crate::jobs::{Link, Msg};
use smooth_core::color::Color;
use smooth_core::i18n::tr;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU8, Ordering::SeqCst};
use std::sync::OnceLock;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_ESCAPE};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Blocks, so call it on its own thread.
pub fn file() -> Option<String> {
    unsafe {
        CoUninitialize();
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        let name = HSTRING::from(tr("Picture"));
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: w!("*.png;*.ico;*.jpg;*.jpeg;*.webp;*.bmp") }]).ok()?;
        d.Show(None).ok()?;
        d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok().map(smooth_platform::util::take)
    }
}

/// Blocks on a native Windows Save dialog for exporting `settings.toml`. Call on a worker thread.
pub fn save_settings() -> Option<String> {
    unsafe {
        CoUninitialize();
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL).ok()?;
        let name = HSTRING::from(tr("Settings file"));
        let _ = d.SetOptions(FOS_OVERWRITEPROMPT | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST);
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: w!("*.toml") }]).ok()?;
        let _ = d.SetDefaultExtension(w!("toml"));
        let _ = d.SetFileName(w!("smooth-settings.toml"));
        d.Show(None).ok()?;
        d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok().map(smooth_platform::util::take)
    }
}

/// Blocks on a native Windows Open dialog for importing a saved `settings.toml`. Call on a worker thread.
pub fn open_settings() -> Option<String> {
    unsafe {
        CoUninitialize();
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        let name = HSTRING::from(tr("Settings file"));
        let _ = d.SetOptions(FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_FILEMUSTEXIST);
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: w!("*.toml") }]).ok()?;
        d.Show(None).ok()?;
        d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok().map(smooth_platform::util::take)
    }
}

/// Where the pointer is while a colour is being picked: x above, y below.
static AT: AtomicI64 = AtomicI64::new(0);
static STATE: AtomicU8 = AtomicU8::new(IDLE);
const IDLE: u8 = 0;
const LOOKING: u8 = 1;
const TAKEN: u8 = 2;
const DROPPED: u8 = 3;

fn under(x: i32, y: i32) -> Color {
    unsafe {
        let dc = GetDC(None);
        let c = GetPixel(dc, x, y).0;
        ReleaseDC(None, dc);
        smooth_core::color::rgb((c & 0xff) << 16 | (c & 0xff00) | (c >> 16 & 0xff))
    }
}
fn finish(state: u8) -> LRESULT {
    STATE.store(state, SeqCst);
    unsafe { PostQuitMessage(0) };
    LRESULT(1)
}
// Reading a pixel can take a whole frame, and every movement of the mouse waits for this
// function. So it only writes down where the pointer is.
unsafe extern "system" fn mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && STATE.load(SeqCst) == LOOKING {
            let p = (*(l.0 as *const MSLLHOOKSTRUCT)).pt;
            AT.store((p.x as i64) << 32 | p.y as u32 as i64, SeqCst);
            match w.0 as u32 {
                // Both the press and the release are ours, so nothing under the pointer is clicked.
                WM_LBUTTONDOWN | WM_RBUTTONDOWN => return LRESULT(1),
                WM_LBUTTONUP => return finish(TAKEN),
                WM_RBUTTONUP => return finish(DROPPED),
                _ => {}
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}
unsafe extern "system" fn keys(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 && (*(l.0 as *const KBDLLHOOKSTRUCT)).vkCode == VK_ESCAPE.0 as u32 {
            return finish(DROPPED);
        }
        CallNextHookEx(None, code, w, l)
    }
}

/// Follow the pointer until a click, Esc or the right button.
pub fn colour(link: &Link) {
    if STATE.compare_exchange(IDLE, LOOKING, SeqCst, SeqCst).is_err() {
        return;
    }
    let (x, y) = smooth_platform::util::cursor();
    AT.store((x as i64) << 32 | y as u32 as i64, SeqCst);
    smooth_platform::util::thread("colour hook", || unsafe {
        let hooks = [SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), None, 0), SetWindowsHookExW(WH_KEYBOARD_LL, Some(keys), None, 0)];
        if hooks.iter().all(|h| h.is_ok()) {
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {}
        } else {
            STATE.store(DROPPED, SeqCst);
        }
        for h in hooks.into_iter().flatten() {
            let _ = UnhookWindowsHookEx(h);
        }
    });
    let link = link.clone();
    smooth_platform::util::thread("colour", move || {
        let mut last = None;
        loop {
            let state = STATE.load(SeqCst);
            let at = AT.load(SeqCst);
            let (x, y) = ((at >> 32) as i32, at as i32);
            if state == DROPPED {
                link.send(Msg::Picked(None));
                break;
            }
            // What is under a resting pointer may change as well.
            let now = (under(x, y), x, y, state == TAKEN);
            if last != Some(now) {
                last = Some(now);
                link.send(Msg::Picked(last));
            }
            if state == TAKEN {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        STATE.store(IDLE, SeqCst);
    });
}

static OCR_ACTIVE: AtomicBool = AtomicBool::new(false);
static OCR_CLASS: OnceLock<bool> = OnceLock::new();

struct Dib {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
}
impl Dib {
    unsafe fn new(screen: HDC, w: i32, h: i32, src: Option<&[u8]>) -> Option<Self> {
        let dc = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let Ok(bmp) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(dc);
            return None;
        };
        if let Some(src) = src {
            if !bits.is_null() && src.len() >= (w as usize) * (h as usize) * 4 {
                std::ptr::copy_nonoverlapping(src.as_ptr(), bits as *mut u8, (w as usize) * (h as usize) * 4);
            }
        }
        let old = SelectObject(dc, bmp.into());
        Some(Self { dc, bmp, old })
    }
}
impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

struct OcrOverlay {
    w: i32,
    h: i32,
    orig: Dib,
    dim: Dib,
    back: Dib,
    border: HBRUSH,
    dragging: bool,
    accepted: bool,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}
impl Drop for OcrOverlay {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.border.into());
        }
    }
}

unsafe extern "system" fn ocr_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut OcrOverlay;
        let pt = |lp: LPARAM| ((lp.0 & 0xFFFF) as i16 as i32, ((lp.0 >> 16) & 0xFFFF) as i16 as i32);
        match msg {
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                if let Some(ui) = ptr.as_ref() {
                    let _ = BitBlt(ui.back.dc, 0, 0, ui.w, ui.h, Some(ui.dim.dc), 0, 0, SRCCOPY);
                    if ui.dragging {
                        if let Some(sel) = smooth_core::ocr::normalize_selection(ui.x0, ui.y0, ui.x1, ui.y1, ui.w, ui.h) {
                            let _ = BitBlt(ui.back.dc, sel.x, sel.y, sel.w, sel.h, Some(ui.orig.dc), sel.x, sel.y, SRCCOPY);
                            let outer = RECT { left: sel.x, top: sel.y, right: sel.x + sel.w, bottom: sel.y + sel.h };
                            let inner = RECT { left: sel.x + 1, top: sel.y + 1, right: sel.x + sel.w - 1, bottom: sel.y + sel.h - 1 };
                            let _ = FrameRect(ui.back.dc, &outer, ui.border);
                            let _ = FrameRect(ui.back.dc, &inner, ui.border);
                        }
                    }
                    let _ = BitBlt(hdc, 0, 0, ui.w, ui.h, Some(ui.back.dc), 0, 0, SRCCOPY);
                }
                let _ = EndPaint(hwnd, &ps);
                return LRESULT(0);
            }
            WM_LBUTTONDOWN => {
                if let Some(ui) = ptr.as_mut() {
                    let (x, y) = pt(l);
                    ui.dragging = true;
                    (ui.x0, ui.y0, ui.x1, ui.y1) = (x, y, x, y);
                    SetCapture(hwnd);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                return LRESULT(0);
            }
            WM_MOUSEMOVE => {
                if let Some(ui) = ptr.as_mut() {
                    if ui.dragging {
                        (ui.x1, ui.y1) = pt(l);
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
                return LRESULT(0);
            }
            WM_LBUTTONUP => {
                if let Some(ui) = ptr.as_mut() {
                    if ui.dragging {
                        ui.dragging = false;
                        (ui.x1, ui.y1) = pt(l);
                        ui.accepted = true;
                        let _ = ReleaseCapture();
                        let _ = DestroyWindow(hwnd);
                    }
                }
                return LRESULT(0);
            }
            WM_RBUTTONUP | WM_CANCELMODE => {
                if let Some(ui) = ptr.as_mut() {
                    ui.dragging = false;
                    ui.accepted = false;
                }
                let _ = ReleaseCapture();
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            WM_KEYDOWN if w.0 as u16 == VK_ESCAPE.0 => {
                if let Some(ui) = ptr.as_mut() {
                    ui.dragging = false;
                    ui.accepted = false;
                }
                let _ = ReleaseCapture();
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            WM_DESTROY => {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                PostQuitMessage(0);
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, w, l)
    }
}

/// Freezes the virtual screen, lets the user drag a box over any text, and runs Windows OCR on it.
pub fn text_region(link: &Link, preferred_lang: String, accent: Color) {
    if OCR_ACTIVE.compare_exchange(false, true, SeqCst, SeqCst).is_err() {
        return;
    }
    let link = link.clone();
    smooth_platform::util::thread("copy text", move || {
        // Wait for our own panel to fade away before capturing the screen.
        std::thread::sleep(std::time::Duration::from_millis(240));
        let result = (|| -> Option<String> {
            let shot = smooth_platform::ocr::capture_virtual_screen()?;
            let mut dimmed = shot.bgra.clone();
            for px in dimmed.as_chunks_mut::<4>().0 {
                px[0] = ((px[0] as u16 * 140) >> 8) as u8;
                px[1] = ((px[1] as u16 * 140) >> 8) as u8;
                px[2] = ((px[2] as u16 * 140) >> 8) as u8;
                px[3] = 0xFF;
            }
            let selection = unsafe {
                let screen = GetDC(None);
                if screen.is_invalid() {
                    return None;
                }
                let orig = Dib::new(screen, shot.w, shot.h, Some(&shot.bgra));
                let dim = Dib::new(screen, shot.w, shot.h, Some(&dimmed));
                let back = Dib::new(screen, shot.w, shot.h, None);
                ReleaseDC(None, screen);
                let (Some(orig), Some(dim), Some(back)) = (orig, dim, back) else { return None };

                let class = w!("SmoothOcrCapture");
                let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
                OCR_CLASS.get_or_init(|| {
                    let wc = WNDCLASSW { lpfnWndProc: Some(ocr_proc), hInstance: hinst, hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(), lpszClassName: class, ..Default::default() };
                    RegisterClassW(&wc) != 0
                });

                let color_ref = COLORREF(((accent.b * 255.0).round() as u32) << 16 | ((accent.g * 255.0).round() as u32) << 8 | ((accent.r * 255.0).round() as u32));
                let mut ui = OcrOverlay { w: shot.w, h: shot.h, orig, dim, back, border: CreateSolidBrush(color_ref), dragging: false, accepted: false, x0: 0, y0: 0, x1: 0, y1: 0 };

                let Ok(hwnd) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, class, w!(""), WS_POPUP | WS_VISIBLE, shot.x, shot.y, shot.w, shot.h, None, None, Some(hinst), None) else {
                    return None;
                };
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, &mut ui as *mut OcrOverlay as isize);
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = SetForegroundWindow(hwnd);
                let _ = InvalidateRect(Some(hwnd), None, false);

                let mut m = MSG::default();
                while GetMessageW(&mut m, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                ui.accepted.then(|| smooth_core::ocr::normalize_selection(ui.x0, ui.y0, ui.x1, ui.y1, ui.w, ui.h)).flatten()
            };
            let sel = selection?;
            let cropped = smooth_core::ocr::crop_bgra(&shot.bgra, shot.w as usize, shot.h as usize, sel);
            let text = smooth_platform::ocr::recognize(&cropped, sel.w as u32, sel.h as u32, Some(&preferred_lang)).unwrap_or_default();
            Some(text)
        })();
        OCR_ACTIVE.store(false, SeqCst);
        link.send(Msg::OcrText(result));
    });
}
