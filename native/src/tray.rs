//! Single-instance lock, working-set trimmer, Win32 tray icon, and OS power/session host.

use crate::constants::{APP_NAME, MUTEX_NAME, WAKE_EVENT_NAME};
use crate::ffi::{
    self, AppendMenuW, CloseHandle, CreateBitmap, CreateDIBSection, CreateEventW,
    CreateIconIndirect, CreateMutexW, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, GetCursorPos, GetDC, GetLastError, GetModuleHandleW,
    K32EmptyWorkingSet, OpenEventW, PostMessageW, PostQuitMessage, RegisterClassExW,
    RegisterWindowMessageW, ReleaseDC, SetEvent, SetForegroundWindow, SetProcessWorkingSetSize,
    Shell_NotifyIconW, TrackPopupMenu, UnregisterClassW, WTSRegisterSessionNotification,
    WTSUnRegisterSessionNotification, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    ERROR_ALREADY_EXISTS, EVENT_MODIFY_STATE, HANDLE, HICON, HWND, ICONINFO, LPARAM, LRESULT,
    MF_CHECKED, MF_SEPARATOR, MF_STRING, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO,
    NIIF_NOSOUND, NIIF_WARNING, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    NOTIFY_FOR_THIS_SESSION, PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, PBT_APMSUSPEND, POINT,
    TPM_BOTTOMALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, UINT, WM_DESTROY,
    WM_ENDSESSION, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_POWERBROADCAST, WM_QUERYENDSESSION,
    WM_RBUTTONUP, WM_USER, WM_WTSSESSION_CHANGE, WNDCLASSEXW, WPARAM, WS_OVERLAPPED,
    WTS_SESSION_LOGON, WTS_SESSION_UNLOCK,
};
use crate::gui;
use crate::monitor::{Monitor, Snapshot};
use crate::{autostart, storage::Storage};
use std::ffi::c_void;
use std::ptr;
use std::sync::{Arc, OnceLock};

pub const WM_TRAYICON: UINT = WM_USER + 101;
pub const WM_APP_UPDATE_ICON: UINT = WM_USER + 102;
pub const WM_APP_BALLOON: UINT = WM_USER + 103;
pub const WM_APP_SHOW_GUI: UINT = WM_USER + 104;
pub const WM_APP_REFRESH_GUI: UINT = WM_USER + 105;
pub const WM_APP_QUIT: UINT = WM_USER + 106;

const ID_OPEN: usize = 1001;
const ID_RECONNECT: usize = 1002;
const ID_TOGGLE_PAUSE: usize = 1003;
const ID_HISTORY: usize = 1004;
const ID_AUTOSTART: usize = 1005;
const ID_QUIT: usize = 1006;

pub fn trim_working_set() {
    unsafe {
        let p = ffi::GetCurrentProcess();
        let _ = K32EmptyWorkingSet(p);
        let _ = SetProcessWorkingSetSize(p, usize::MAX, usize::MAX);
    }
}

pub struct SingleInstance {
    mutex: HANDLE,
    pub wake_event: HANDLE,
    pub is_primary: bool,
}

impl SingleInstance {
    pub fn acquire() -> Self {
        let m_name = ffi::to_wide(MUTEX_NAME);
        let e_name = ffi::to_wide(WAKE_EVENT_NAME);
        let mutex = unsafe { CreateMutexW(ptr::null_mut(), 0, m_name.as_ptr()) };
        let is_primary = unsafe { GetLastError() } != ERROR_ALREADY_EXISTS;
        let wake_event = if is_primary {
            unsafe { CreateEventW(ptr::null_mut(), 0, 0, e_name.as_ptr()) }
        } else {
            ptr::null_mut()
        };
        Self {
            mutex,
            wake_event,
            is_primary,
        }
    }

    pub fn signal_existing(&self) {
        let e_name = ffi::to_wide(WAKE_EVENT_NAME);
        let ev = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, e_name.as_ptr()) };
        if !ev.is_null() {
            unsafe {
                SetEvent(ev);
                CloseHandle(ev);
            }
        }
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        unsafe {
            if !self.wake_event.is_null() {
                CloseHandle(self.wake_event);
            }
            if !self.mutex.is_null() {
                CloseHandle(self.mutex);
            }
        }
    }
}

pub struct AppContext {
    pub storage: Arc<Storage>,
    pub monitor: Arc<Monitor>,
    pub hwnd: std::sync::Mutex<HWND>,
    pub taskbar_msg: std::sync::atomic::AtomicU32,
    pub icons: std::sync::Mutex<[HICON; 4]>, // 0=online, 1=connecting, 2=offline/error, 3=paused
    pub cur_state: std::sync::Mutex<&'static str>,
    pub cur_tip: std::sync::Mutex<String>,
    pub pending_balloon: std::sync::Mutex<Option<(String, String, bool)>>,
    pub shutdown_logged: std::sync::atomic::AtomicBool,
    pub enable_tray_icon: bool,
    pub first_hide_notice: std::sync::atomic::AtomicBool,
}

unsafe impl Send for AppContext {}
unsafe impl Sync for AppContext {}

static GLOBAL_CTX: OnceLock<Arc<AppContext>> = OnceLock::new();

pub fn ctx() -> &'static Arc<AppContext> {
    GLOBAL_CTX.get().expect("AppContext not initialized")
}

pub fn create_status_icon(r: u8, g: u8, b: u8, size: i32) -> HICON {
    // Hand-drawn notebook style matching app.ico & header badge:
    // rounded square pastel fill + charcoal ink outline + smooth Wi-Fi waves + center dot
    let n = (size * size) as usize;
    let mut pixels = vec![0u8; n * 4];
    let pad = size as f32 * 0.06;
    let side = size as f32 - pad * 2.0;
    let rad = side * 0.30;
    let half = side * 0.5 - rad;
    let cx = (size - 1) as f32 / 2.0;
    let cy = (size - 1) as f32 / 2.0;
    let ink_w = (size as f32 * 0.075).max(1.8);
    let (ir, ig, ib) = (31.0f32, 41.0f32, 55.0f32); // #1F2937

    // Wi-Fi arc geometry (2 smooth curves + center dot)
    let wc_x = cx;
    let wc_y = size as f32 * 0.67;
    let sample_arc_dist = |px: f32, py: f32, span: f32, lift: f32| -> f32 {
        let p0 = (wc_x - span, wc_y - lift * 0.45);
        let p1 = (wc_x - span * 0.45, wc_y - lift);
        let p2 = (wc_x + span * 0.45, wc_y - lift);
        let p3 = (wc_x + span, wc_y - lift * 0.45);
        let mut best = 1e9f32;
        let steps = 16;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let mt = 1.0 - t;
            let bx = mt * mt * mt * p0.0
                + 3.0 * mt * mt * t * p1.0
                + 3.0 * mt * t * t * p2.0
                + t * t * t * p3.0;
            let by = mt * mt * mt * p0.1
                + 3.0 * mt * mt * t * p1.1
                + 3.0 * mt * t * t * p2.1
                + t * t * t * p3.1;
            let d = ((px - bx) * (px - bx) + (py - by) * (py - by)).sqrt();
            if d < best {
                best = d;
            }
        }
        best
    };

    for y in 0..size {
        for x in 0..size {
            let fx = x as f32;
            let fy = y as f32;
            // Signed distance to rounded square
            let qx = (fx - cx).abs() - half;
            let qy = (fy - cy).abs() - half;
            let ox = qx.max(0.0);
            let oy = qy.max(0.0);
            let sdf = (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - rad;

            let alpha_f = (0.6 - sdf).clamp(0.0, 1.0);
            if alpha_f <= 0.0 {
                continue;
            }
            // Outer charcoal ink border
            let border_mix = (sdf + ink_w + 0.4).clamp(0.0, 1.0);
            let mut pr = r as f32 * (1.0 - border_mix) + ir * border_mix;
            let mut pg = g as f32 * (1.0 - border_mix) + ig * border_mix;
            let mut pb = b as f32 * (1.0 - border_mix) + ib * border_mix;

            // Inner Wi-Fi waves & center dot
            if sdf < -ink_w * 0.7 {
                let d1 = sample_arc_dist(fx, fy, side * 0.29, side * 0.34);
                let d2 = sample_arc_dist(fx, fy, side * 0.17, side * 0.20);
                let d_dot = ((fx - wc_x) * (fx - wc_x) + (fy - wc_y) * (fy - wc_y)).sqrt();
                let wave_r = (size as f32 * 0.042).max(1.0);
                let dot_r = (size as f32 * 0.068).max(1.4);
                let ink_cov = (wave_r + 0.45 - d1.min(d2))
                    .max(dot_r + 0.45 - d_dot)
                    .clamp(0.0, 1.0);
                pr = pr * (1.0 - ink_cov) + ir * ink_cov;
                pg = pg * (1.0 - ink_cov) + ig * ink_cov;
                pb = pb * (1.0 - ink_cov) + ib * ink_cov;
            }

            let pa = (alpha_f * 255.0) as u32;
            let idx = (y * size + x) as usize * 4;
            pixels[idx] = ((pb as u32 * pa) / 255) as u8;
            pixels[idx + 1] = ((pg as u32 * pa) / 255) as u8;
            pixels[idx + 2] = ((pr as u32 * pa) / 255) as u8;
            pixels[idx + 3] = pa as u8;
        }
    }

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        bmiColors: [0; 3],
    };

    unsafe {
        let mut bits: *mut c_void = ptr::null_mut();
        let hdc = GetDC(ptr::null_mut());
        let hbm_color = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
        ReleaseDC(ptr::null_mut(), hdc);
        if hbm_color.is_null() || bits.is_null() {
            return ptr::null_mut();
        }
        ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u8, pixels.len());
        let mask = vec![0u8; n / 8];
        let hbm_mask = CreateBitmap(size, size, 1, 1, mask.as_ptr() as *const c_void);
        let ii = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let hicon = CreateIconIndirect(&ii);
        ffi::DeleteObject(hbm_color);
        if !hbm_mask.is_null() {
            ffi::DeleteObject(hbm_mask);
        }
        hicon
    }
}

fn state_icon_idx(state: &str) -> usize {
    match state {
        "online" => 0,
        "connecting" => 1,
        "paused" => 3,
        _ => 2,
    }
}

fn build_nid(c: &AppContext, hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAYICON;
    let idx = state_icon_idx(*c.cur_state.lock().unwrap());
    nid.hIcon = c.icons.lock().unwrap()[idx];
    let tip = c.cur_tip.lock().unwrap().clone();
    ffi::copy_wide_into(&mut nid.szTip, &tip);
    nid
}

fn show_context_menu(c: &AppContext, hwnd: HWND) {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let paused = c.monitor.is_paused();
        let auto_on = autostart::is_enabled();
        let l_open = ffi::to_wide("打开主界面");
        let l_rec = ffi::to_wide("立即重连");
        let l_pause = ffi::to_wide(if paused { "恢复自动守护" } else { "暂停自动守护" });
        let l_hist = ffi::to_wide("查看运行记录");
        let l_auto = ffi::to_wide("开机自动启动");
        let l_quit = ffi::to_wide("退出程序");

        AppendMenuW(menu, MF_STRING, ID_OPEN, l_open.as_ptr());
        AppendMenuW(menu, MF_STRING, ID_RECONNECT, l_rec.as_ptr());
        AppendMenuW(menu, MF_STRING, ID_TOGGLE_PAUSE, l_pause.as_ptr());
        AppendMenuW(menu, MF_STRING, ID_HISTORY, l_hist.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        AppendMenuW(
            menu,
            MF_STRING | if auto_on { MF_CHECKED } else { 0 },
            ID_AUTOSTART,
            l_auto.as_ptr(),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
        AppendMenuW(menu, MF_STRING, ID_QUIT, l_quit.as_ptr());

        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_NONOTIFY,
            pt.x,
            pt.y,
            0,
            hwnd,
            ptr::null(),
        ) as usize;
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);

        match cmd {
            ID_OPEN => gui::show_or_focus(c, 0),
            ID_RECONNECT => c.monitor.trigger_manual_reconnect(),
            ID_TOGGLE_PAUSE => {
                let p = c.monitor.is_paused();
                c.monitor.set_paused(!p, "");
            }
            ID_HISTORY => gui::show_or_focus(c, 2),
            ID_AUTOSTART => {
                let new_v = !autostart::is_enabled();
                match autostart::set_enabled(new_v) {
                    Ok(msg) => {
                        c.storage.record_event("autostart_update", "成功", "", "", None, msg);
                        post_balloon(c, "开机自启", msg, false);
                    }
                    Err(e) => {
                        c.storage.record_event("autostart_update", "失败", "", "", None, &e);
                        post_balloon(c, "开机自启失败", &e, true);
                    }
                }
            }
            ID_QUIT => {
                PostMessageW(hwnd, WM_APP_QUIT, 0, 0);
            }
            _ => {}
        }
    }
}

pub fn post_balloon(c: &AppContext, title: &str, msg: &str, warning: bool) {
    if !c.enable_tray_icon {
        return;
    }
    *c.pending_balloon.lock().unwrap() = Some((title.to_string(), msg.to_string(), warning));
    let hwnd = *c.hwnd.lock().unwrap();
    if !hwnd.is_null() {
        unsafe { PostMessageW(hwnd, WM_APP_BALLOON, 0, 0) };
    }
}

pub fn post_snapshot_update(c: &AppContext, snap: &Snapshot) {
    *c.cur_state.lock().unwrap() = snap.state;
    let wifi = if snap.wifi_ssid.is_empty() { "无Wi-Fi" } else { &snap.wifi_ssid };
    *c.cur_tip.lock().unwrap() = format!("{} · {} ({})", APP_NAME, snap.status_text, wifi);
    let hwnd = *c.hwnd.lock().unwrap();
    if !hwnd.is_null() {
        unsafe {
            if c.enable_tray_icon {
                PostMessageW(hwnd, WM_APP_UPDATE_ICON, 0, 0);
            }
            PostMessageW(hwnd, WM_APP_REFRESH_GUI, 0, 0);
        }
    }
}

unsafe extern "system" fn tray_wnd_proc(hwnd: HWND, msg: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let Some(c) = GLOBAL_CTX.get() else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };
    let tb = c.taskbar_msg.load(std::sync::atomic::Ordering::Relaxed);
    if tb != 0 && msg == tb {
        if c.enable_tray_icon {
            let nid = build_nid(c, hwnd);
            Shell_NotifyIconW(NIM_ADD, &nid);
        }
        return 0;
    }
    match msg {
        WM_TRAYICON => {
            let ev = (lparam & 0xFFFF) as UINT;
            if ev == WM_LBUTTONDBLCLK || ev == WM_LBUTTONUP {
                gui::show_or_focus(c, 0);
            } else if ev == WM_RBUTTONUP {
                show_context_menu(c, hwnd);
            }
            0
        }
        WM_APP_UPDATE_ICON => {
            if c.enable_tray_icon {
                let nid = build_nid(c, hwnd);
                Shell_NotifyIconW(NIM_MODIFY, &nid);
            }
            0
        }
        WM_APP_BALLOON => {
            if c.enable_tray_icon {
                if let Some((t, m, warn)) = c.pending_balloon.lock().unwrap().take() {
                    let mut nid = build_nid(c, hwnd);
                    nid.uFlags |= NIF_INFO;
                    ffi::copy_wide_into(&mut nid.szInfoTitle, &t);
                    ffi::copy_wide_into(&mut nid.szInfo, &m);
                    nid.dwInfoFlags = (if warn { NIIF_WARNING } else { NIIF_INFO }) | NIIF_NOSOUND;
                    Shell_NotifyIconW(NIM_MODIFY, &nid);
                }
            }
            0
        }
        WM_APP_SHOW_GUI => {
            gui::show_or_focus(c, wparam as usize);
            0
        }
        WM_APP_REFRESH_GUI => {
            gui::refresh_if_open(c);
            0
        }
        WM_APP_QUIT => {
            gui::destroy_if_open();
            DestroyWindow(hwnd);
            0
        }
        WM_POWERBROADCAST => {
            if wparam == PBT_APMSUSPEND {
                c.monitor.on_suspend();
            } else if wparam == PBT_APMRESUMEAUTOMATIC || wparam == PBT_APMRESUMESUSPEND {
                c.monitor.on_resume();
            }
            1
        }
        WM_WTSSESSION_CHANGE => {
            if wparam == WTS_SESSION_UNLOCK {
                c.monitor.on_session_event("unlock");
            } else if wparam == WTS_SESSION_LOGON {
                c.monitor.on_session_event("logon");
            }
            0
        }
        WM_QUERYENDSESSION | WM_ENDSESSION => {
            if !c.shutdown_logged.swap(true, std::sync::atomic::Ordering::AcqRel) {
                c.monitor.on_shutdown();
            }
            1
        }
        WM_DESTROY => {
            WTSUnRegisterSessionNotification(hwnd);
            if c.enable_tray_icon {
                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = hwnd;
                nid.uID = 1;
                Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            let mut icons = c.icons.lock().unwrap();
            for ic in icons.iter_mut() {
                if !ic.is_null() {
                    DestroyIcon(*ic);
                    *ic = ptr::null_mut();
                }
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn init_context(storage: Arc<Storage>, monitor: Arc<Monitor>, enable_tray_icon: bool) -> Arc<AppContext> {
    let icons = [
        create_status_icon(187, 247, 208, 32), // #BBF7D0 pastel green (online)
        create_status_icon(254, 240, 138, 32), // #FEF08A marker yellow (connecting)
        create_status_icon(251, 207, 232, 32), // #FBCFE8 pastel pink (offline/error)
        create_status_icon(229, 231, 235, 32), // #E5E7EB warm gray (paused)
    ];
    let c = Arc::new(AppContext {
        storage,
        monitor,
        hwnd: std::sync::Mutex::new(ptr::null_mut()),
        taskbar_msg: std::sync::atomic::AtomicU32::new(0),
        icons: std::sync::Mutex::new(icons),
        cur_state: std::sync::Mutex::new("connecting"),
        cur_tip: std::sync::Mutex::new(format!("{} · 初始化中", APP_NAME)),
        pending_balloon: std::sync::Mutex::new(None),
        shutdown_logged: std::sync::atomic::AtomicBool::new(false),
        enable_tray_icon,
        first_hide_notice: std::sync::atomic::AtomicBool::new(false),
    });
    let _ = GLOBAL_CTX.set(Arc::clone(&c));
    c
}

pub fn create_tray_window(c: &Arc<AppContext>) -> HWND {
    unsafe {
        let hinst = GetModuleHandleW(ptr::null());
        let cls = ffi::to_wide("CampusReconnect_NativeTray");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(tray_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: ptr::null_mut(),
            hCursor: ptr::null_mut(),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: cls.as_ptr(),
            hIconSm: ptr::null_mut(),
        };
        RegisterClassExW(&wc);
        let tb_name = ffi::to_wide("TaskbarCreated");
        c.taskbar_msg
            .store(RegisterWindowMessageW(tb_name.as_ptr()), std::sync::atomic::Ordering::Relaxed);

        let title = ffi::to_wide(APP_NAME);
        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            hinst,
            ptr::null_mut(),
        );
        *c.hwnd.lock().unwrap() = hwnd;
        if !hwnd.is_null() {
            WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
            if c.enable_tray_icon {
                let nid = build_nid(c, hwnd);
                Shell_NotifyIconW(NIM_ADD, &nid);
            }
        }
        hwnd
    }
}

pub fn cleanup_tray_class() {
    unsafe {
        let cls = ffi::to_wide("CampusReconnect_NativeTray");
        UnregisterClassW(cls.as_ptr(), GetModuleHandleW(ptr::null()));
    }
}
