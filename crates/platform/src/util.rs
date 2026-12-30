//! Small helpers shared by the other modules.
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Time::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn hwnd(h: isize) -> HWND {
    HWND(h as _)
}
pub fn id(h: HWND) -> isize {
    h.0 as isize
}
/// Text of a fixed-size, zero-terminated buffer.
pub fn text(buf: &[u16]) -> String {
    String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())])
}
/// Take over a string allocated by COM.
pub fn take(p: PWSTR) -> String {
    unsafe {
        if p.is_null() {
            return String::new();
        }
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

/// `%LOCALAPPDATA%\Smooth`, or `SMOOTH_HOME` for tests and portable use.
pub fn data_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("SMOOTH_HOME") {
        return p.into();
    }
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join(smooth_core::APP)
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
const EPOCH: i64 = 11_644_473_600;
/// Seconds of local time for a moment in UTC, daylight saving included.
pub fn to_local(utc: i64) -> i64 {
    unsafe {
        let t = ((utc + EPOCH) * 10_000_000) as u64;
        let ft = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
        let (mut s, mut l, mut out) = (SYSTEMTIME::default(), SYSTEMTIME::default(), FILETIME::default());
        if FileTimeToSystemTime(&ft, &mut s).is_err() || SystemTimeToTzSpecificLocalTime(None, &s, &mut l).is_err() || SystemTimeToFileTime(&l, &mut out).is_err() {
            return utc;
        }
        ((out.dwHighDateTime as u64) << 32 | out.dwLowDateTime as u64) as i64 / 10_000_000 - EPOCH
    }
}
pub fn local_now() -> i64 {
    to_local(now())
}

pub fn reg_u32(root: HKEY, path: &str, name: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(root, &HSTRING::from(path), &HSTRING::from(name), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) }.is_ok().then_some(v)
}
pub fn reg_bytes(root: HKEY, path: &str, name: &str) -> Option<Vec<u8>> {
    let (path, name) = (HSTRING::from(path), HSTRING::from(name));
    unsafe {
        let mut n = 0u32;
        RegGetValueW(root, &path, &name, RRF_RT_ANY, None, None, Some(&mut n)).ok().ok()?;
        let mut v = vec![0u8; n as usize];
        RegGetValueW(root, &path, &name, RRF_RT_ANY, None, Some(v.as_mut_ptr() as _), Some(&mut n)).ok().ok()?;
        v.truncate(n as usize);
        Some(v)
    }
}
/// The names of the keys under a key.
pub fn reg_keys(root: HKEY, path: &str) -> Vec<String> {
    let mut out = vec![];
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(root, &HSTRING::from(path), None, KEY_READ, &mut k).is_ok() {
            // No key has a longer name.
            let (mut b, mut n) = ([0u16; 256], 256);
            while RegEnumKeyExW(k, out.len() as u32, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_ok() {
                out.push(String::from_utf16_lossy(&b[..n as usize]));
                n = 256;
            }
            let _ = RegCloseKey(k);
        }
    }
    out
}
pub fn reg_text(root: HKEY, path: &str, name: &str) -> Option<String> {
    let b = reg_bytes(root, path, name)?;
    Some(text(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()))
}
/// Live host backdrop blur requires Windows 11 (build 22000+).
pub fn win11() -> bool {
    reg_text(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber").and_then(|s| s.parse::<u32>().ok()).is_some_and(|b| b >= 22000)
}
pub fn reg_set_text(root: HKEY, path: &str, name: &str, value: &str) -> Result<()> {
    let v: Vec<u16> = value.encode_utf16().chain([0]).collect();
    unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2).ok() }
}
pub fn reg_set_u32(root: HKEY, path: &str, name: &str, value: u32) -> Result<()> {
    unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), REG_DWORD.0, Some(&value as *const _ as _), 4).ok() }
}
pub fn reg_set_bytes(root: HKEY, path: &str, name: &str, value: &[u8]) -> Result<()> {
    unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), REG_BINARY.0, Some(value.as_ptr() as _), value.len() as u32).ok() }
}
pub fn reg_delete(root: HKEY, path: &str, name: &str) {
    unsafe {
        let _ = RegDeleteKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name));
    }
}

/// Removes a key and everything in it.
pub fn reg_delete_tree(root: HKEY, path: &str) {
    unsafe {
        let _ = RegDeleteTreeW(root, &HSTRING::from(path));
    }
}
/// The old eight-letter form of a path, which has no spaces; the path itself where there is none.
pub fn short_path(p: &std::path::Path) -> String {
    let mut b = [0u16; 1024];
    let n = unsafe { windows::Win32::Storage::FileSystem::GetShortPathNameW(&HSTRING::from(p.as_os_str()), Some(&mut b)) } as usize;
    let long = p.to_string_lossy();
    if n == 0 || n >= b.len() || !long.contains(' ') {
        long.into_owned()
    } else {
        text(&b[..n])
    }
}

const NIGHT_LIGHT_KEYS: [&str; 2] = [
    r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\DefaultAccount\Current\default$windows.data.bluelightreduction.bluelightreductionstate\windows.data.bluelightreduction.bluelightreductionstate",
    r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\Cache\DefaultAccount\$$windows.data.bluelightreduction.bluelightreductionstate\Current",
];

fn night_light_blob() -> Option<(&'static str, Vec<u8>)> {
    NIGHT_LIGHT_KEYS.into_iter().find_map(|key| Some((key, reg_bytes(HKEY_CURRENT_USER, key, "Data")?)))
}

/// Whether Windows Night Light is currently active, or `None` if unavailable.
pub fn night_light() -> Option<bool> {
    let (_, data) = night_light_blob()?;
    smooth_core::night_light::is_enabled(&data)
}

/// Toggle Windows Night Light via its CloudStore state key; returns the new state when changed.
pub fn toggle_night_light() -> Option<bool> {
    let (key, data) = night_light_blob()?;
    let (next, on) = smooth_core::night_light::toggle(&data)?;
    reg_set_bytes(HKEY_CURRENT_USER, key, "Data", &next).ok()?;
    Some(on)
}

const CDP_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\CDP";

/// Current Windows Nearby Sharing mode.
pub fn nearby_sharing() -> smooth_core::controls::NearbySharing {
    let policy = reg_u32(HKEY_CURRENT_USER, CDP_KEY, "NearShareChannelUserAuthzPolicy").unwrap_or(0);
    smooth_core::controls::NearbySharing::from_policy(policy)
}

/// Updates Windows Nearby Sharing mode in the user's CDP registry settings.
pub fn set_nearby_sharing(mode: smooth_core::controls::NearbySharing) -> Option<smooth_core::controls::NearbySharing> {
    let policy = mode.policy();
    reg_set_u32(HKEY_CURRENT_USER, CDP_KEY, "NearShareChannelUserAuthzPolicy", policy).ok()?;
    if mode.active() && reg_u32(HKEY_CURRENT_USER, CDP_KEY, "RomeSdkChannelUserAuthzPolicy") == Some(0) {
        let _ = reg_set_u32(HKEY_CURRENT_USER, CDP_KEY, "RomeSdkChannelUserAuthzPolicy", 1);
    }
    if mode.active() || reg_u32(HKEY_CURRENT_USER, CDP_KEY, "CdpSessionUserAuthzPolicy").is_some() {
        let _ = reg_set_u32(HKEY_CURRENT_USER, CDP_KEY, "CdpSessionUserAuthzPolicy", policy);
    }
    Some(mode)
}

/// Current Windows display projection topology (`PC screen only`, `Duplicate`, `Extend`, `Second screen only`).
pub fn projection() -> Option<smooth_core::controls::Projection> {
    use windows::Win32::Devices::Display::*;
    let (mut paths, mut modes) = (0u32, 0u32);
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_DATABASE_CURRENT, &mut paths, &mut modes) != ERROR_SUCCESS {
            return None;
        }
        let mut path_buf = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
        let mut mode_buf = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
        let mut topology = DISPLAYCONFIG_TOPOLOGY_ID(0);
        if QueryDisplayConfig(QDC_DATABASE_CURRENT, &mut paths, path_buf.as_mut_ptr(), &mut modes, mode_buf.as_mut_ptr(), Some(&mut topology)) != ERROR_SUCCESS {
            return None;
        }
        smooth_core::controls::Projection::from_topology(topology.0)
    }
}

/// Switches the active Windows display projection topology.
pub fn set_projection(mode: smooth_core::controls::Projection) -> bool {
    use smooth_core::controls::Projection;
    use windows::Win32::Devices::Display::*;
    let flag = match mode {
        Projection::Internal => SDC_TOPOLOGY_INTERNAL,
        Projection::Clone => SDC_TOPOLOGY_CLONE,
        Projection::Extend => SDC_TOPOLOGY_EXTEND,
        Projection::External => SDC_TOPOLOGY_EXTERNAL,
    };
    unsafe { SetDisplayConfig(None, None, SDC_APPLY | flag) == ERROR_SUCCESS.0 as i32 }
}

/// Whether decimals are written with a comma, as the region settings of Windows have it.
pub fn decimal_comma() -> bool {
    reg_text(HKEY_CURRENT_USER, r"Control Panel\International", "sDecimal").is_some_and(|d| d == ",")
}

/// Choices the user made in Windows that the shell follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SystemLook {
    pub dark: bool,
    pub transparency: bool,
    pub animations: bool,
    pub h24: bool,
    /// The language Windows is in, one of `i18n::locales`.
    pub language: &'static str,
    /// The accent colour of Windows as `0xrrggbb`. Programs with moving wallpapers can keep it in step with the picture.
    pub accent: Option<u32>,
}
/// The language Windows shows itself in, such as `pl-PL`. The region is set on its own there and says nothing about it.
fn ui_language() -> String {
    language_name(unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() })
}
fn language_name(id: u16) -> String {
    let mut name = [0u16; 85];
    unsafe { windows::Win32::Globalization::LCIDToLocaleName(id as u32, Some(&mut name), 0) };
    text(&name)
}
/// The active keyboard layout of a window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputLang {
    pub hkl: isize,
    /// Short uppercase code, such as `EN` or `AR`.
    pub code: String,
    /// Localized display name for tooltips and screen readers.
    pub name: String,
}

/// Primary language subtag from a Windows locale name such as `en-US` or `ar-MA`, uppercased.
pub fn short_language_code(locale: &str) -> String {
    smooth_core::input_lang::short_code(locale)
}

fn layout_window(h: HWND) -> HWND {
    unsafe {
        if h.is_invalid() {
            return h;
        }
        // Store apps host keyboard input in a child CoreWindow on another thread.
        let mut cls = [0u16; 64];
        let n = GetClassNameW(h, &mut cls);
        if String::from_utf16_lossy(&cls[..n.max(0) as usize]) == "ApplicationFrameWindow" {
            if let Ok(c) = FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), None) {
                return c;
            }
        }
        let tid = GetWindowThreadProcessId(h, None);
        let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        if tid != 0 && GetGUIThreadInfo(tid, &mut info).is_ok() && !info.hwndFocus.is_invalid() {
            return info.hwndFocus;
        }
        h
    }
}

fn keyboard_layouts() -> Vec<isize> {
    let mut all = [HKL::default(); 32];
    let n = unsafe { GetKeyboardLayoutList(Some(&mut all)) };
    all.iter().take(n.max(0) as usize).map(|k| k.0 as isize).collect()
}

fn locale_display_name(locale: &str) -> String {
    if locale.is_empty() {
        return String::new();
    }
    let mut buf = [0u16; 128];
    let n = unsafe { windows::Win32::Globalization::GetLocaleInfoEx(&HSTRING::from(locale), windows::Win32::Globalization::LOCALE_SLOCALIZEDDISPLAYNAME, Some(&mut buf)) };
    if n > 0 {
        text(&buf)
    } else {
        locale.to_string()
    }
}

/// The keyboard layout handle (`HKL`) of `window`, or the calling thread if unknown.
pub fn input_hkl(window: isize) -> isize {
    let w = layout_window(hwnd(window));
    let tid = if w.is_invalid() { 0 } else { unsafe { GetWindowThreadProcessId(w, None) } };
    let hkl = unsafe { GetKeyboardLayout(tid) }.0 as isize;
    if hkl != 0 || tid == 0 {
        hkl
    } else {
        unsafe { GetKeyboardLayout(0) }.0 as isize
    }
}

/// The active keyboard layout of `window`.
pub fn input_language(window: isize) -> InputLang {
    let hkl = input_hkl(window);
    if hkl == 0 {
        return InputLang::default();
    }
    let locale = language_name(hkl as usize as u16);
    let code = short_language_code(&locale);
    let name = locale_display_name(&locale);
    InputLang { hkl, code, name }
}

/// All installed keyboard layouts in Windows order.
pub fn input_languages() -> Vec<InputLang> {
    keyboard_layouts()
        .into_iter()
        .filter(|&hkl| hkl != 0)
        .map(|hkl| {
            let locale = language_name(hkl as usize as u16);
            let code = short_language_code(&locale);
            let name = locale_display_name(&locale);
            InputLang { hkl, code, name }
        })
        .collect()
}

/// Whether Windows is configured to keep a separate input language per app window.
pub fn per_window_input_language() -> bool {
    let mut per_window = BOOL(0);
    unsafe { SystemParametersInfoW(SPI_GETTHREADLOCALINPUTSETTINGS, 0, Some(&mut per_window as *mut _ as _), Default::default()) }.is_ok() && per_window.as_bool()
}

/// Activates `next` for the current Windows session via Text Services Framework (TSF).
/// Works even when the previous window is Desktop, UWP, or elevated, without stealing focus.
fn activate_session_profile(next: isize) -> bool {
    use windows::Win32::UI::TextServices::*;
    let langid = next as usize as u16;
    let hkl = HKL(next as _);
    let flags = TF_IPPMF_FORSESSION | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE;
    unsafe {
        let Ok(mgr) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER) else {
            return false;
        };
        if let Ok(en) = mgr.EnumProfiles(langid) {
            let mut matched_ime: Option<TF_INPUTPROCESSORPROFILE> = None;
            let mut buf = [TF_INPUTPROCESSORPROFILE::default(); 1];
            let mut fetched = 0u32;
            while en.Next(&mut buf, &mut fetched).is_ok() && fetched == 1 {
                let p = buf[0];
                if (p.dwFlags & TF_IPP_FLAG_ENABLED) == 0 {
                    continue;
                }
                if p.dwProfileType == TF_PROFILETYPE_KEYBOARDLAYOUT && p.hkl == hkl {
                    return mgr.ActivateProfile(p.dwProfileType, p.langid, &p.clsid, &p.guidProfile, p.hkl, flags).is_ok();
                }
                if p.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR && p.catid == GUID_TFCAT_TIP_KEYBOARD && matched_ime.is_none() {
                    matched_ime = Some(p);
                }
            }
            if let Some(p) = matched_ime {
                return mgr.ActivateProfile(p.dwProfileType, p.langid, &p.clsid, &p.guidProfile, p.hkl, flags).is_ok();
            }
        }
        let zero = GUID::zeroed();
        mgr.ActivateProfile(TF_PROFILETYPE_KEYBOARDLAYOUT, langid, &zero, &zero, hkl, flags).is_ok()
    }
}

fn post_input_language(target: isize, also: Option<isize>, session: bool, next: isize) {
    let post = |h: isize| {
        if h == 0 {
            return;
        }
        let root = hwnd(h);
        let focus = layout_window(root);
        let sent = unsafe { PostMessageW(Some(focus), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(next)) }.is_ok();
        if !sent && focus != root {
            let _ = unsafe { PostMessageW(Some(root), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(next)) };
        }
    };
    let switched = session && activate_session_profile(next);
    if !switched || input_hkl(target) != next {
        post(target);
    }
    if let Some(other) = also.filter(|&o| o != 0 && o != target) {
        post(other);
    }
}

/// Ask `target` (and optionally a second window, such as the previous app or our own open panel)
/// to switch to a specific keyboard layout `next`. When `session` is true, also updates the active
/// Windows session profile via TSF. Returns the previous `HKL` if a switch was requested.
pub fn set_input_language(target: isize, also: Option<isize>, session: bool, next: isize) -> Option<isize> {
    let current = input_hkl(target);
    if next == 0 || current == next {
        return None;
    }
    post_input_language(target, also, session, next);
    Some(current)
}

/// Ask `target` (and optionally a second window, such as the previous app or our own open panel)
/// to switch to the next installed keyboard layout. When `session` is true, also updates the
/// active Windows session profile via TSF. Returns the previous `HKL` when there is another layout.
pub fn next_input_language(target: isize, also: Option<isize>, session: bool) -> Option<isize> {
    let all = keyboard_layouts();
    let current = input_hkl(target);
    let next = smooth_core::input_lang::next_layout(&all, current)?;
    post_input_language(target, also, session, next);
    Some(current)
}

/// The languages of the keyboards the user can switch between.
pub fn typed_languages() -> Vec<String> {
    keyboard_layouts().into_iter().map(|k| language_name(k as usize as u16)).collect()
}
pub fn system_look() -> SystemLook {
    const P: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    unsafe {
        let mut anim = BOOL(1);
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut anim as *mut _ as _), Default::default());
        let h24 = reg_text(HKEY_CURRENT_USER, r"Control Panel\International", "sShortTime").is_none_or(|f| f.contains('H'));
        SystemLook {
            dark: reg_u32(HKEY_CURRENT_USER, P, "SystemUsesLightTheme") != Some(1),
            transparency: reg_u32(HKEY_CURRENT_USER, P, "EnableTransparency") != Some(0),
            animations: anim.as_bool(),
            h24,
            language: smooth_core::i18n::detect(&ui_language()),
            // Kept as 0xaabbggrr.
            accent: reg_u32(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\DWM", "AccentColor").map(|c| c.swap_bytes() >> 8),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    pub id: isize,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub scale: f32,
    pub primary: bool,
}
pub fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn add(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        unsafe {
            let out = &mut *(l.0 as *mut Vec<Monitor>);
            let mut i = MONITORINFOEXW::default();
            i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(m, &mut i as *mut _ as _).as_bool() {
                let (mut dx, mut dy) = (96, 96);
                let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
                let r = i.monitorInfo.rcMonitor;
                out.push(Monitor {
                    id: m.0 as isize,
                    name: text(&i.szDevice),
                    x: r.left,
                    y: r.top,
                    w: r.right - r.left,
                    h: r.bottom - r.top,
                    scale: dx as f32 / 96.0,
                    primary: i.monitorInfo.dwFlags & 1 != 0,
                });
            }
            true.into()
        }
    }
    let mut v: Vec<Monitor> = vec![];
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut v as *mut _ as isize));
    }
    v.sort_by_key(|m| (!m.primary, m.x, m.y));
    v
}
pub fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}
/// Milliseconds since the last keyboard or mouse input anywhere in Windows.
pub fn idle_ms() -> u64 {
    unsafe {
        let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if GetLastInputInfo(&mut info).as_bool() {
            windows::Win32::System::SystemInformation::GetTickCount().wrapping_sub(info.dwTime) as u64
        } else {
            0
        }
    }
}
/// Whether a key was pressed since this was last asked, whoever has the keyboard.
pub fn pressed(k: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(k.0 as i32) != 0 }
}
pub fn monitor_at(x: i32, y: i32) -> isize {
    unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST).0 as isize }
}

/// Open anything the shell can open: a path, a link, `ms-settings:` pages.
pub fn open(target: &str) -> bool {
    run(target, "", false)
}
pub fn run(target: &str, args: &str, admin: bool) -> bool {
    let dir = std::path::Path::new(target).parent().filter(|p| p.is_dir()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    unsafe {
        let r = ShellExecuteW(None, if admin { w!("runas") } else { w!("open") }, &HSTRING::from(target), &HSTRING::from(args), &HSTRING::from(dir), SW_SHOWNORMAL);
        r.0 as isize > 32
    }
}
/// Open a file with the program that changes such files.
pub fn edit(path: &str) -> bool {
    unsafe { ShellExecuteW(None, w!("edit"), &HSTRING::from(path), None, None, SW_SHOWNORMAL).0 as isize > 32 }
}
/// Show a file selected in its folder.
pub fn reveal(path: &str) {
    run("explorer.exe", &format!("/select,\"{path}\""), false);
}

/// Bring a window to the front and give it the keyboard.
pub fn foreground(w: HWND) {
    unsafe {
        // Windows grants the right to do so to whoever sent the last input. While some games run it takes no input from
        // programs, and during an active OLE drag `SetForegroundWindow` may still be refused; then `SwitchToThisWindow`
        // brings the target forward.
        let nothing = [INPUT { r#type: INPUT_MOUSE, ..Default::default() }];
        if SendInput(&nothing, size_of::<INPUT>() as i32) != 1 || !SetForegroundWindow(w).as_bool() {
            SwitchToThisWindow(w, true);
        }
    }
}

pub fn thread(name: &str, f: impl FnOnce() + Send + 'static) {
    let r = std::thread::Builder::new().name(name.into()).stack_size(512 * 1024).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        f();
    });
    if let Err(e) = r {
        eprintln!("cannot start a thread: {e}");
    }
}

pub fn process_path(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 1024], 1024u32);
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        r.ok()?;
        Some(String::from_utf16_lossy(&b[..n as usize]))
    }
}
/// SHA-256 in small hexadecimal letters; empty if Windows cannot say.
pub fn sha256(b: &[u8]) -> String {
    use windows::Win32::Security::Cryptography::*;
    let mut sum = [0u8; 32];
    let ok = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut sum) }.is_ok();
    sum.iter().filter(|_| ok).map(|b| format!("{b:02x}")).collect()
}
pub fn file_stem(path: &str) -> String {
    std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Seconds since the last key press or mouse move.
pub fn idle_seconds() -> u32 {
    unsafe {
        let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        let _ = GetLastInputInfo(&mut i);
        windows::Win32::System::SystemInformation::GetTickCount().wrapping_sub(i.dwTime) / 1000
    }
}

pub fn user_name() -> String {
    use windows::Win32::Security::Authentication::Identity::*;
    unsafe {
        let (mut b, mut n) = ([0u16; 256], 256u32);
        if GetUserNameExW(NameDisplay, Some(PWSTR(b.as_mut_ptr())), &mut n) && n > 0 {
            let s = text(&b);
            if !s.trim().is_empty() {
                return s;
            }
        }
    }
    if let Some(s) = reg_text(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Authentication\LogonUI", "LastLoggedOnDisplayName") {
        let s = s.trim();
        if !s.is_empty() {
            return s.to_string();
        }
    }
    std::env::var("USERNAME").unwrap_or_default()
}

fn current_user_sid() -> Option<String> {
    use windows::Win32::Security::*;
    unsafe {
        let mut tok = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok).ok()?;
        let mut needed = 0u32;
        let _ = GetTokenInformation(tok, TokenUser, None, 0, &mut needed);
        let res = if needed > 0 {
            let mut buf = vec![0u8; needed as usize];
            if GetTokenInformation(tok, TokenUser, Some(buf.as_mut_ptr() as _), needed, &mut needed).is_ok() {
                let user = &*(buf.as_ptr() as *const TOKEN_USER);
                let sid = user.User.Sid;
                if !sid.is_invalid() {
                    let auth = &*GetSidIdentifierAuthority(sid);
                    let id_auth = u64::from_be_bytes([0, 0, auth.Value[0], auth.Value[1], auth.Value[2], auth.Value[3], auth.Value[4], auth.Value[5]]);
                    let count = *GetSidSubAuthorityCount(sid) as u32;
                    let mut out = format!("S-1-{id_auth}");
                    for i in 0..count {
                        let sub = *GetSidSubAuthority(sid, i);
                        out.push_str(&format!("-{sub}"));
                    }
                    Some(out)
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };
        let _ = CloseHandle(tok);
        res
    }
}

/// Path to the current Windows / Microsoft account picture, if available.
pub fn user_picture() -> Option<PathBuf> {
    if let Some(sid) = current_user_sid() {
        let key = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\Users\{sid}");
        for value in ["Image192", "Image208", "Image96", "Image240", "Image64", "Image448", "Image48", "Image1080"] {
            if let Some(path) = reg_text(HKEY_LOCAL_MACHINE, &key, value) {
                let p = PathBuf::from(path.trim());
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let dir = PathBuf::from(appdata).join(r"Microsoft\Windows\AccountPictures");
        if let Ok(entries) = std::fs::read_dir(dir) {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_file() && p.extension().and_then(|s| s.to_str()).is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png" | "bmp")) {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub mod session {
    //! Lock, sleep, sign out, restart, shut down.
    use windows::core::*;
    use windows::Win32::Foundation::*;
    use windows::Win32::Security::*;
    use windows::Win32::System::Power::*;
    use windows::Win32::System::Shutdown::*;
    use windows::Win32::System::Threading::*;

    pub fn lock() {
        unsafe {
            let _ = LockWorkStation();
        }
    }
    pub fn sign_out() {
        unsafe {
            let _ = ExitWindowsEx(EWX_LOGOFF, SHTDN_REASON_FLAG_PLANNED);
        }
    }
    fn allow() -> Result<()> {
        unsafe {
            let mut t = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t)?;
            let mut p = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
            LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut p.Privileges[0].Luid)?;
            p.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
            let r = AdjustTokenPrivileges(t, false, Some(&p), 0, None, None);
            let _ = CloseHandle(t);
            r
        }
    }
    pub fn sleep() {
        let _ = allow();
        std::thread::spawn(|| unsafe { SetSuspendState(false, false, false) });
    }
    pub fn restart() {
        let _ = allow();
        unsafe {
            let _ = ExitWindowsEx(EWX_REBOOT | EWX_RESTARTAPPS, SHTDN_REASON_FLAG_PLANNED);
        }
    }
    pub fn shut_down() {
        let _ = allow();
        unsafe {
            let _ = ExitWindowsEx(EWX_POWEROFF | EWX_HYBRID_SHUTDOWN, SHTDN_REASON_FLAG_PLANNED);
        }
    }
}

#[interface("37c994e7-432b-4834-a2f7-dce1f13b834b")]
unsafe trait ITipInvocation: IUnknown {
    fn toggle(&self, hwnd: HWND) -> HRESULT;
}

const UI_HOST_NO_LAUNCH: GUID = GUID::from_u128(0x4ce576fa_83dc_4f88_951c_9d0782b4e376);

/// Checks whether Windows 11's Touch Keyboard is currently visible on screen.
fn touch_keyboard_visible() -> bool {
    unsafe {
        if let Ok(pane) = CoCreateInstance::<_, IFrameworkInputPane>(&FrameworkInputPane, None, CLSCTX_INPROC_SERVER) {
            if let Ok(r) = pane.Location() {
                if r.right > r.left && r.bottom > r.top {
                    return true;
                }
            }
        }
        if let Ok(h) = FindWindowW(w!("IPTip_Main_Window"), None) {
            if IsWindowVisible(h).as_bool() {
                let mut cloaked = 0u32;
                let ok = windows::Win32::Graphics::Dwm::DwmGetWindowAttribute(h, windows::Win32::Graphics::Dwm::DWMWA_CLOAKED, &mut cloaked as *mut _ as _, size_of::<u32>() as u32).is_ok();
                if !ok || cloaked == 0 {
                    return true;
                }
            }
        }
        false
    }
}

/// Toggles Windows 11's native Touch Keyboard (`ITipInvocation::Toggle`), launching `TabTip.exe`
/// via `ShellExecuteW` (required for its `uiAccess="true"` manifest) when not yet running.
pub fn toggle_touch_keyboard() {
    let toggle = || -> bool {
        unsafe { CoCreateInstance::<_, ITipInvocation>(&UI_HOST_NO_LAUNCH, None, CLSCTX_INPROC_HANDLER | CLSCTX_LOCAL_SERVER).and_then(|tip| tip.toggle(GetDesktopWindow()).ok()).is_ok() }
    };
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let mut done = toggle();
        if !done {
            let tabtip = std::env::var_os("CommonProgramFiles").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files\Common Files")).join(r"microsoft shared\ink\TabTip.exe");
            // `TabTip.exe` carries `uiAccess="true"`, so `CreateProcess` fails with ERROR_ELEVATION_REQUIRED;
            // `ShellExecuteW` (`open`) delegates cleanly to Windows without a UAC prompt.
            if tabtip.is_file() && open(&tabtip.to_string_lossy()) {
                for _ in 0..6 {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    if touch_keyboard_visible() {
                        done = true;
                        break;
                    }
                }
                if !done {
                    for _ in 0..10 {
                        if toggle() {
                            done = true;
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(120));
                    }
                }
            }
            if !done {
                open("osk.exe");
            }
        }
        if init {
            CoUninitialize();
        }
    }
}

/// Hand memory that was freed, but kept at hand by the heaps, back to the system.
pub fn give_back() {
    use windows::Win32::System::Memory::*;
    use windows::Win32::System::SystemServices::*;
    let how = HEAP_OPTIMIZE_RESOURCES_INFORMATION { Version: HEAP_OPTIMIZE_RESOURCES_CURRENT_VERSION, Flags: 0 };
    unsafe {
        let _ = HeapSetInformation(None, HeapOptimizeResources, Some(&how as *const _ as _), size_of_val(&how));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn knows_the_language_of_windows() {
        let name = super::ui_language();
        assert!(name.len() >= 2 && name.is_ascii(), "{name}");
    }
    #[test]
    fn sums() {
        assert_eq!(super::sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
