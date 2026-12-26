//! Hand-drawn notebook ("轻手绘板书风") native Win32 + GDI+ GUI.
//! Warm dot-grid paper (#FDFBF5), organic rounded charcoal ink frames (#1F2937),
//! dashed dividers, fluorescent yellow marker (#FEF08A) and pastel accents.
//! Created on demand; completely destroyed on close so idle daemon stays < 1 MB RSS.

use crate::autostart;
use crate::constants::{APP_NAME, APP_VERSION, EVENT_CATEGORIES, ISP_OPTIONS};
use crate::ffi::{
    self, BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW,
    CreateSolidBrush, CreateWindowExW, DefWindowProcW, DeleteDC, DeleteObject, DestroyWindow,
    DrawTextW, DwmSetWindowAttribute, EnableWindow, EndPaint, GetClientRect, GetDpiForSystem,
    GetModuleHandleW, GetSaveFileNameW, GetWindowTextLengthW, GetWindowTextW, InvalidateRect,
    IsWindow, LoadCursorW, LoadImageW, PostMessageW, RegisterClassExW,
    ScreenToClient, SelectObject, SendMessageW, SetBkColor, SetBkMode, SetCursor,
    SetForegroundWindow, SetTextColor, SetWindowRgn, SetWindowTextW, ShellExecuteW, ShowWindow,
    TrackMouseEvent, UpdateWindow, BS_OWNERDRAW, CBN_SELCHANGE, CBS_DROPDOWN, CBS_DROPDOWNLIST,
    CBS_HASSTRINGS, CB_ADDSTRING, CB_GETCURSEL, CB_RESETCONTENT, CB_SETCURSEL, CLEARTYPE_QUALITY,
    DEFAULT_CHARSET, DRAWITEMSTRUCT, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT,
    DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, EC_LEFTMARGIN, EC_RIGHTMARGIN, EM_SETPASSWORDCHAR,
    EM_SETMARGINS, ES_AUTOHSCROLL, ES_NUMBER, ES_PASSWORD, FW_BOLD, FW_NORMAL, GetMessageW,
    GetWindowRect, HBRUSH, HDC, HFONT, HINSTANCE, HTCAPTION, HTCLIENT, HWND, IDC_ARROW, IDC_HAND,
    LPARAM, LRESULT, MSG, ODS_SELECTED, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST,
    OPENFILENAMEW, PAINTSTRUCT, POINT, RECT, SRCCOPY, SW_HIDE, SW_MINIMIZE, SW_RESTORE, SW_SHOW,
    TME_LEAVE, TRACKMOUSEEVENT, TRANSPARENT, TranslateMessage, DispatchMessageW, UINT, VK_ESCAPE,
    VK_RETURN, WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC,
    WM_DESTROY, WM_DRAWITEM, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSELEAVE,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_PAINT, WM_SETCURSOR, WM_SETFONT, WNDCLASSEXW,
    WPARAM, WS_CHILD, WS_CLIPCHILDREN, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_TABSTOP,
    WS_VISIBLE, WS_VSCROLL,
};
use crate::gdip::{argb, hex_rgb, Canvas, GdipSession};
use crate::srun::{normalize_domain_suffix, IspDiscovery};
use crate::storage::{format_bytes, HistoryRecord};
use crate::tray::{self, AppContext, WM_APP_QUIT};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::ptr;
use std::sync::{Mutex, Once, OnceLock};

static CLS_INIT: Once = Once::new();
static DLG_CLS_INIT: Once = Once::new();
static PENDING_ISP: OnceLock<Mutex<Option<(bool, IspDiscovery)>>> = OnceLock::new();
const WM_APP_ISP_DETECTED: UINT = 0x8000 + 20;

// Palette ("轻手绘板书风")
const C_PAPER: u32 = hex_rgb(0xFDFBF5);
const C_CARD: u32 = hex_rgb(0xFFFEFA);
const C_INPUT: u32 = hex_rgb(0xFFFDF7);
const C_DOT: u32 = hex_rgb(0xDDD6C7);
const C_INK: u32 = hex_rgb(0x1F2937);
const C_INK_SOFT: u32 = hex_rgb(0x4B5563);
const C_DASH: u32 = hex_rgb(0x7A828F);
const C_DASH_LIGHT: u32 = hex_rgb(0xD6CFC2);
const C_YELLOW: u32 = hex_rgb(0xFEF08A);
const C_YELLOW_HOVER: u32 = hex_rgb(0xFDE047);
const C_GREEN: u32 = hex_rgb(0xBBF7D0);
const C_BLUE: u32 = hex_rgb(0xBAE6FD);
const C_PINK: u32 = hex_rgb(0xFBCFE8);
const C_HOVER_PAPER: u32 = hex_rgb(0xF3EFE4);
const C_DISABLED: u32 = hex_rgb(0xF1EDE2);

const GDI_INK: u32 = ffi::rgb(0x1F, 0x29, 0x37);
const GDI_MUTED: u32 = ffi::rgb(0x6B, 0x72, 0x80);
const GDI_GREEN_TXT: u32 = ffi::rgb(0x14, 0x53, 0x2D);
const GDI_BLUE_TXT: u32 = ffi::rgb(0x0C, 0x4A, 0x6E);
const GDI_PINK_TXT: u32 = ffi::rgb(0x83, 0x18, 0x43);
const GDI_INPUT_BG: u32 = ffi::rgb(0xFF, 0xFD, 0xF7);
const GDI_DISABLED_BG: u32 = ffi::rgb(0xF1, 0xED, 0xE2);
const GDI_PAPER_BG: u32 = ffi::rgb(0xFD, 0xFB, 0xF5);

// Control IDs
const IDC_BTN_RECONNECT: usize = 2001;
const IDC_BTN_PAUSE: usize = 2002;
const IDC_BTN_PORTAL: usize = 2003;
const IDC_BTN_LOGOUT: usize = 2004;
const IDC_BTN_EXIT: usize = 2005;
const IDC_BTN_ALL_HIST: usize = 2006;

const IDC_CB_ISP: usize = 2101;
const IDC_BTN_TOGGLE_PW: usize = 2102;
const IDC_BTN_SCAN_WIFI: usize = 2103;
const IDC_BTN_ADD_IGNORE: usize = 2104;
const IDC_BTN_SAVE: usize = 2105;
const IDC_BTN_DETECT_ISP: usize = 2106;

const IDC_BTN_REFRESH: usize = 2202;
const IDC_BTN_EXPORT: usize = 2203;
const IDC_BTN_OPENDIR: usize = 2204;
const IDC_BTN_CLEAR: usize = 2205;

// Custom hit-tested regions (tabs, filter chips, checkboxes)
#[derive(Clone, Copy, PartialEq, Eq)]
enum HitAction {
    Tab(usize),
    Filter(usize),
    Check(usize), // 0=auto_acid, 1=remember, 2=wifi_on, 3=force_wifi, 4=auto_rec, 5=start_min, 6=notify, 7=autostart
    WinMin,
    WinClose,
}

struct HitRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    action: HitAction,
}

struct InputBoxRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    seed: u32,
}

#[derive(Clone)]
struct SettingsState {
    auto_acid: bool,
    remember: bool,
    wifi_on: bool,
    force_wifi: bool,
    auto_rec: bool,
    start_min: bool,
    notify: bool,
    autostart_on: bool,
    pw_shown: bool,
    save_msg: String,
}

struct GuiState {
    _gdip: Option<GdipSession>,
    hwnd: HWND,
    dpi: i32,
    cw: i32,
    ch: i32,
    active_tab: usize,
    filter_idx: usize,
    hist_scroll: usize,
    hover_hit: Option<HitAction>,
    tracking_mouse: bool,
    font_norm: HFONT,
    font_small: HFONT,
    font_bold: HFONT,
    font_title: HFONT,
    font_card_title: HFONT,
    font_stat: HFONT,
    paper_brush: HBRUSH,
    input_brush: HBRUSH,
    disabled_brush: HBRUSH,
    // Tab button groups
    btns_tab0: Vec<HWND>,
    btns_tab1: Vec<HWND>,
    btns_tab2: Vec<HWND>,
    inputs_tab1: Vec<HWND>,
    input_frames: Vec<InputBoxRect>,
    hits: Vec<HitRect>,
    // Settings native text/combo controls
    ed_portal: HWND,
    cb_isp: HWND,
    isp_items: Vec<(String, String)>,
    ed_user: HWND,
    ed_custom_dom: HWND,
    ed_pw: HWND,
    btn_toggle_pw: HWND,
    ed_acid: HWND,
    cb_primary_wifi: HWND,
    ed_backup_wifi: HWND,
    ed_ignore_wifi: HWND,
    ed_interval: HWND,
    ed_wifi_wait: HWND,
    settings: SettingsState,
    // Cached history rows for fast repaint
    recent_rows: Vec<HistoryRecord>,
    hist_rows: Vec<HistoryRecord>,
}

thread_local! {
    static GUI_STATE: RefCell<Option<GuiState>> = const { RefCell::new(None) };
    static BTN_FONTS: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
    static BTN_DPI: Cell<i32> = const { Cell::new(96) };
}

#[inline]
fn s(dpi: i32, px: i32) -> i32 {
    (px * dpi + 48) / 96
}

fn create_font(dpi: i32, pt: i32, bold: bool) -> HFONT {
    let height = -((pt * dpi + 36) / 72);
    let face = ffi::to_wide("Microsoft YaHei UI");
    unsafe {
        CreateFontW(
            height,
            0,
            0,
            0,
            if bold { FW_BOLD } else { FW_NORMAL },
            0,
            0,
            0,
            DEFAULT_CHARSET,
            0,
            0,
            CLEARTYPE_QUALITY,
            0,
            face.as_ptr(),
        )
    }
}

unsafe fn draw_txt(hdc: HDC, font: HFONT, color: u32, text: &str, x: i32, y: i32, w: i32, h: i32, flags: u32) {
    if text.is_empty() || w <= 0 || h <= 0 {
        return;
    }
    let old = SelectObject(hdc, font);
    SetBkMode(hdc, TRANSPARENT);
    SetTextColor(hdc, color);
    let mut rc = RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    };
    let tw = ffi::to_wide(text);
    DrawTextW(hdc, tw.as_ptr(), -1, &mut rc, flags | DT_NOPREFIX);
    SelectObject(hdc, old);
}

unsafe fn mk_ctrl(
    class: &str,
    text: &str,
    style: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    parent: HWND,
    id: usize,
    font: HFONT,
    hinst: HINSTANCE,
) -> HWND {
    let cls_w = ffi::to_wide(class);
    let txt_w = ffi::to_wide(text);
    let hw = CreateWindowExW(
        0,
        cls_w.as_ptr(),
        txt_w.as_ptr(),
        WS_CHILD | WS_VISIBLE | style,
        x,
        y,
        w,
        h,
        parent,
        id as *mut _,
        hinst,
        ptr::null_mut(),
    );
    if !hw.is_null() && !font.is_null() {
        SendMessageW(hw, WM_SETFONT, font as WPARAM, 1);
    }
    hw
}

unsafe fn mk_edit(
    extra_style: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    parent: HWND,
    font: HFONT,
    hinst: HINSTANCE,
    dpi: i32,
) -> (HWND, InputBoxRect) {
    let pad_x = s(dpi, 8);
    let pad_y = s(dpi, 6);
    let hw = mk_ctrl(
        "EDIT",
        "",
        ES_AUTOHSCROLL | WS_TABSTOP | extra_style,
        x + pad_x,
        y + pad_y,
        w - pad_x * 2,
        h - pad_y * 2 + s(dpi, 1),
        parent,
        0,
        font,
        hinst,
    );
    SendMessageW(hw, EM_SETMARGINS, EC_LEFTMARGIN | EC_RIGHTMARGIN, 2);
    let frame = InputBoxRect {
        x,
        y,
        w,
        h,
        seed: ((x as u32).wrapping_mul(31)) ^ ((y as u32).wrapping_mul(17)),
    };
    (hw, frame)
}

unsafe fn set_text(hw: HWND, text: &str) {
    let w = ffi::to_wide(text);
    SetWindowTextW(hw, w.as_ptr());
}

unsafe fn get_text(hw: HWND) -> String {
    let len = GetWindowTextLengthW(hw);
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; len as usize + 1];
    GetWindowTextW(hw, buf.as_mut_ptr(), len + 1);
    ffi::from_wide_slice(&buf)
}

fn event_pastel(ev: &str) -> (u32, u32) {
    match ev {
        "auth_success" | "online" | "wifi_connect" | "wifi_radio_on" => (C_GREEN, GDI_GREEN_TXT),
        "system_wake" | "system_suspend" | "app_start" | "app_stop" | "system_shutdown"
        | "session_unlock" | "session_logon" => (C_BLUE, GDI_BLUE_TXT),
        "disconnect" | "wifi_fail" | "auth_fail" | "auth_pause" | "error" => (C_PINK, GDI_PINK_TXT),
        "wifi_bounce" => (C_YELLOW, GDI_INK),
        _ => (C_YELLOW, GDI_INK),
    }
}

fn btn_style(id: usize, paused: bool) -> (u32, u32, u32) {
    // Returns (fill_argb, hover_argb, text_gdi_color)
    match id {
        IDC_BTN_RECONNECT | IDC_BTN_SAVE => (C_YELLOW, C_YELLOW_HOVER, GDI_INK),
        IDC_BTN_PORTAL | IDC_BTN_EXPORT => (C_BLUE, hex_rgb(0x7DD3FC), GDI_BLUE_TXT),
        IDC_BTN_LOGOUT | IDC_BTN_CLEAR => (C_PINK, hex_rgb(0xF9A8D4), GDI_PINK_TXT),
        IDC_BTN_PAUSE if paused => (C_GREEN, hex_rgb(0x86EFAC), GDI_GREEN_TXT),
        _ => (C_CARD, C_HOVER_PAPER, GDI_INK),
    }
}

unsafe fn draw_owner_button(dis: &DRAWITEMSTRUCT, c: &AppContext, dpi: i32) {
    let hwnd_btn = dis.hwndItem;
    let id = dis.CtlID as usize;
    let pressed = (dis.itemState & ODS_SELECTED) != 0;
    let w = (dis.rcItem.right - dis.rcItem.left).max(1);
    let h = (dis.rcItem.bottom - dis.rcItem.top).max(1);

    // Double-buffer button onto warm dot-paper matched background
    let mem_dc = CreateCompatibleDC(dis.hDC);
    let bmp = CreateCompatibleBitmap(dis.hDC, w, h);
    let old_bmp = SelectObject(mem_dc, bmp);

    if let Some(cv) = Canvas::from_hdc(mem_dc) {
        // Fill corners with exact card/paper tone matching parent behind this button
        let outside = match id {
            IDC_BTN_EXIT | IDC_BTN_SAVE | IDC_BTN_REFRESH | IDC_BTN_EXPORT | IDC_BTN_OPENDIR
            | IDC_BTN_CLEAR => C_PAPER,
            _ => C_CARD,
        };
        cv.fill_rect(0.0, 0.0, w as f32, h as f32, outside);

        let paused = c.monitor.is_paused();
        let (base_fill, press_fill, _txt_col) = btn_style(id, paused);
        let fill = if pressed { press_fill } else { base_fill };
        let dy = if pressed { 1.0 } else { 0.0 };
        cv.draw_sketch_box(
            1.5,
            1.5 + dy,
            w as f32 - 3.0,
            h as f32 - 3.5,
            s(dpi, 11) as f32,
            Some(fill),
            Some(C_INK),
            1.3,
            0.55,
            id as u32,
        );
    }

    let label = get_text(hwnd_btn);
    let (_, _, txt_col) = btn_style(id, c.monitor.is_paused());
    let (fnorm, fbold) = BTN_FONTS.with(|f| f.get());
    let font = if id == IDC_BTN_RECONNECT || id == IDC_BTN_SAVE {
        fbold as HFONT
    } else {
        fnorm as HFONT
    };
    let dy = if pressed { 1 } else { 0 };
    draw_txt(
        mem_dc,
        font,
        txt_col,
        &label,
        0,
        dy,
        w,
        h,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    BitBlt(dis.hDC, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(bmp);
    DeleteDC(mem_dc);
}

unsafe fn draw_checkbox(
    cv: &Canvas,
    hdc: HDC,
    font: HFONT,
    x: i32,
    y: i32,
    label: &str,
    checked: bool,
    hovered: bool,
    dpi: i32,
    seed: u32,
) -> HitRect {
    let box_sz = s(dpi, 16);
    let fill = if checked {
        C_YELLOW
    } else if hovered {
        C_HOVER_PAPER
    } else {
        C_INPUT
    };
    cv.draw_sketch_box(
        x as f32,
        (y + s(dpi, 2)) as f32,
        box_sz as f32,
        box_sz as f32,
        s(dpi, 5) as f32,
        Some(fill),
        Some(C_INK),
        1.25,
        0.4,
        seed,
    );
    if checked {
        cv.draw_checkmark(x as f32, (y + s(dpi, 2)) as f32, box_sz as f32, C_INK, 1.9);
    }
    let text_w = s(dpi, 24) + (label.chars().count() as i32) * s(dpi, 13);
    draw_txt(
        hdc,
        font,
        GDI_INK,
        label,
        x + box_sz + s(dpi, 7),
        y,
        text_w,
        s(dpi, 20),
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    HitRect {
        x,
        y,
        w: (box_sz + s(dpi, 10) + text_w).min(s(dpi, 540)),
        h: s(dpi, 22),
        action: HitAction::Check(seed as usize),
    }
}

unsafe fn paint_window(hwnd: HWND, gs: &mut GuiState, c: &AppContext) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    let cw = gs.cw.max(1);
    let ch = gs.ch.max(1);
    let dpi = gs.dpi;

    let mem_dc = CreateCompatibleDC(hdc);
    let bmp = CreateCompatibleBitmap(hdc, cw, ch);
    let old_bmp = SelectObject(mem_dc, bmp);

    gs.hits.clear();

    if let Some(cv) = Canvas::from_hdc(mem_dc) {
        // 1. Warm dot-grid notebook paper
        cv.draw_dot_grid_paper(cw, ch, s(dpi, 20), C_PAPER, C_DOT, (s(dpi, 2) as f32).max(1.8));

        // 2. Header band: logo + marker-highlighted title + smooth rounded tab pills
        let mx = s(dpi, 26);
        cv.draw_brand_badge(mx as f32, s(dpi, 20) as f32, s(dpi, 38) as f32, C_YELLOW, C_INK);

        // Organic fluorescent yellow highlighter swipe tucked behind title baseline
        cv.draw_marker_swipe(
            (mx + s(dpi, 48)) as f32,
            s(dpi, 30) as f32,
            s(dpi, 142) as f32,
            s(dpi, 17) as f32,
            C_YELLOW,
            101,
        );
        draw_txt(
            mem_dc,
            gs.font_title,
            GDI_INK,
            APP_NAME,
            mx + s(dpi, 50),
            s(dpi, 17),
            s(dpi, 180),
            s(dpi, 30),
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_txt(
            mem_dc,
            gs.font_small,
            GDI_MUTED,
            &format!("深澜 Srun4k · 通用自动守护 · v{}", APP_VERSION),
            mx + s(dpi, 50),
            s(dpi, 45),
            s(dpi, 250),
            s(dpi, 18),
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        // Tab pills + subtle dashed separator + hand-drawn Minimize/Close buttons
        let wc_sz = s(dpi, 30);
        let wc_gap = s(dpi, 6);
        let close_x = cw - mx - wc_sz;
        let min_x = close_x - wc_gap - wc_sz;
        let wc_y = s(dpi, 24);
        let tab_labels = ["状态总览", "账号与设置", "运行记录"];
        let tab_w = s(dpi, 92);
        let tab_h = s(dpi, 34);
        let tab_gap = s(dpi, 8);
        let sep_x = min_x - s(dpi, 12);
        let mut tx = sep_x - s(dpi, 12) - (tab_w * 3 + tab_gap * 2);
        let ty = s(dpi, 22);
        for (i, label) in tab_labels.iter().enumerate() {
            let active = gs.active_tab == i;
            let hovered = gs.hover_hit == Some(HitAction::Tab(i));
            let fill = if active {
                Some(C_YELLOW)
            } else if hovered {
                Some(C_HOVER_PAPER)
            } else {
                None
            };
            let stroke = if active {
                Some(C_INK)
            } else if hovered {
                Some(C_DASH)
            } else {
                None
            };
            cv.draw_sketch_box(
                tx as f32,
                ty as f32,
                tab_w as f32,
                tab_h as f32,
                s(dpi, 15) as f32,
                fill,
                stroke,
                1.3,
                0.55,
                300 + i as u32,
            );
            draw_txt(
                mem_dc,
                if active { gs.font_bold } else { gs.font_norm },
                GDI_INK,
                label,
                tx,
                ty,
                tab_w,
                tab_h,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            gs.hits.push(HitRect {
                x: tx,
                y: ty,
                w: tab_w,
                h: tab_h,
                action: HitAction::Tab(i),
            });
            tx += tab_w + tab_gap;
        }

        // Subtle dashed separator before window controls
        cv.draw_dashed_line(
            sep_x as f32,
            (wc_y + s(dpi, 4)) as f32,
            sep_x as f32,
            (wc_y + wc_sz - s(dpi, 4)) as f32,
            C_DASH_LIGHT,
            1.1,
            s(dpi, 3) as f32,
            s(dpi, 3) as f32,
        );

        // Hand-drawn minimize button ("—")
        let min_hov = gs.hover_hit == Some(HitAction::WinMin);
        cv.draw_sketch_box(
            min_x as f32,
            wc_y as f32,
            wc_sz as f32,
            wc_sz as f32,
            s(dpi, 10) as f32,
            if min_hov { Some(C_HOVER_PAPER) } else { None },
            if min_hov { Some(C_INK) } else { Some(C_DASH_LIGHT) },
            1.15,
            0.35,
            350,
        );
        cv.draw_line(
            (min_x + s(dpi, 9)) as f32,
            (wc_y + wc_sz / 2) as f32,
            (min_x + wc_sz - s(dpi, 9)) as f32,
            (wc_y + wc_sz / 2) as f32,
            C_INK,
            1.7,
        );
        gs.hits.push(HitRect { x: min_x, y: wc_y, w: wc_sz, h: wc_sz, action: HitAction::WinMin });

        // Hand-drawn close button ("×") — turns pastel pink on hover
        let cls_hov = gs.hover_hit == Some(HitAction::WinClose);
        cv.draw_sketch_box(
            close_x as f32,
            wc_y as f32,
            wc_sz as f32,
            wc_sz as f32,
            s(dpi, 10) as f32,
            if cls_hov { Some(C_PINK) } else { None },
            if cls_hov { Some(C_INK) } else { Some(C_DASH_LIGHT) },
            1.15,
            0.35,
            351,
        );
        let pad_x = s(dpi, 9) as f32;
        cv.draw_line(close_x as f32 + pad_x, wc_y as f32 + pad_x, (close_x + wc_sz) as f32 - pad_x, (wc_y + wc_sz) as f32 - pad_x, C_INK, 1.7);
        cv.draw_line((close_x + wc_sz) as f32 - pad_x, wc_y as f32 + pad_x, close_x as f32 + pad_x, (wc_y + wc_sz) as f32 - pad_x, C_INK, 1.7);
        gs.hits.push(HitRect { x: close_x, y: wc_y, w: wc_sz, h: wc_sz, action: HitAction::WinClose });

        // Dashed header divider
        cv.draw_dashed_line(
            mx as f32,
            s(dpi, 72) as f32,
            (cw - mx) as f32,
            s(dpi, 72) as f32,
            C_DASH,
            1.15,
            s(dpi, 6) as f32,
            s(dpi, 4) as f32,
        );

        let pw = cw - mx * 2;
        if gs.active_tab == 0 {
            paint_tab_status(&cv, mem_dc, gs, c, mx, pw, ch, dpi);
        } else if gs.active_tab == 1 {
            paint_tab_settings(&cv, mem_dc, gs, mx, pw, dpi);
        } else {
            paint_tab_history(&cv, mem_dc, gs, c, mx, pw, ch, dpi);
        }

        // Crisp smooth charcoal outer frame matching DWM rounded corners (flat, no OS title bar!)
        cv.draw_sketch_box(
            0.75,
            0.75,
            cw as f32 - 1.5,
            ch as f32 - 1.5,
            s(dpi, 10) as f32,
            None,
            Some(C_INK),
            1.4,
            0.0,
            7,
        );
    }

    BitBlt(hdc, 0, 0, cw, ch, mem_dc, 0, 0, SRCCOPY);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(bmp);
    DeleteDC(mem_dc);
    EndPaint(hwnd, &ps);
}

unsafe fn paint_tab_status(
    cv: &Canvas,
    hdc: HDC,
    gs: &mut GuiState,
    c: &AppContext,
    mx: i32,
    pw: i32,
    _ch: i32,
    dpi: i32,
) {
    let snap = c.monitor.snapshot();
    let st = c.storage.get_stats();

    // Hero status card
    let hy = s(dpi, 92);
    let hh = s(dpi, 158);
    cv.draw_sketch_box(
        mx as f32,
        hy as f32,
        pw as f32,
        hh as f32,
        s(dpi, 18) as f32,
        Some(C_CARD),
        Some(C_INK),
        1.4,
        0.75,
        11,
    );

    // Status pill
    let (pill_bg, pill_txt_col, pill_label) = match snap.state {
        "online" => (C_GREEN, GDI_GREEN_TXT, "在线"),
        "connecting" => (C_YELLOW, GDI_INK, "重连中"),
        "paused" => (argb(255, 229, 231, 235), GDI_MUTED, "已暂停"),
        "error" => (C_PINK, GDI_PINK_TXT, "异常暂停"),
        _ => (C_PINK, GDI_PINK_TXT, "已断网"),
    };
    let px = mx + s(dpi, 22);
    let py = hy + s(dpi, 22);
    cv.draw_sketch_box(
        px as f32,
        py as f32,
        s(dpi, 68) as f32,
        s(dpi, 26) as f32,
        s(dpi, 13) as f32,
        Some(pill_bg),
        Some(C_INK),
        1.1,
        0.4,
        21,
    );
    draw_txt(hdc, gs.font_bold, pill_txt_col, pill_label, px, py, s(dpi, 68), s(dpi, 26), DT_CENTER | DT_VCENTER | DT_SINGLELINE);

    // Status title with subtle yellow underline highlight when online
    let title_x = px + s(dpi, 78);
    if snap.state == "online" {
        cv.draw_marker_swipe(
            title_x as f32,
            (py + s(dpi, 11)) as f32,
            s(dpi, 188) as f32,
            s(dpi, 13) as f32,
            C_YELLOW,
            33,
        );
    }
    draw_txt(
        hdc,
        gs.font_card_title,
        GDI_INK,
        &snap.status_text,
        title_x,
        py - s(dpi, 2),
        pw - s(dpi, 455),
        s(dpi, 30),
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    let mut sub_parts = Vec::new();
    if !snap.last_check_time.is_empty() {
        sub_parts.push(format!("上次检测 {}", snap.last_check_time));
    }
    if snap.state == "online" && !snap.last_verify.is_empty() {
        sub_parts.push(snap.last_verify.clone());
    } else if snap.state == "online" && !snap.online_since.is_empty() {
        sub_parts.push(format!("恢复于 {}", snap.online_since));
    }
    if !snap.last_error.is_empty() && snap.state != "online" {
        sub_parts.push(format!("原因: {}", snap.last_error));
    }
    let sub = if sub_parts.is_empty() {
        "正在等待内核事件或首轮探测完成...".to_string()
    } else {
        sub_parts.join("  ·  ")
    };
    draw_txt(
        hdc,
        gs.font_small,
        GDI_MUTED,
        &sub,
        px,
        py + s(dpi, 34),
        pw - s(dpi, 390),
        s(dpi, 20),
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    // Dashed horizontal split inside hero card
    let split_y = hy + s(dpi, 84);
    cv.draw_dashed_line(
        (mx + s(dpi, 20)) as f32,
        split_y as f32,
        (mx + pw - s(dpi, 20)) as f32,
        split_y as f32,
        C_DASH_LIGHT,
        1.1,
        s(dpi, 5) as f32,
        s(dpi, 4) as f32,
    );

    // 4-column info strip with vertical dashed dividers
    let wifi_txt = if !snap.wifi_ssid.is_empty() {
        format!("{} ({}%)", snap.wifi_ssid, snap.wifi_signal)
    } else if snap.has_wifi {
        "未连接".into()
    } else {
        "有线网络".into()
    };
    let ip_txt = if snap.local_ip.is_empty() { "-".into() } else { snap.local_ip.clone() };
    let acc_txt = if snap.portal_online {
        if snap.portal_domain.is_empty() {
            snap.portal_user.clone()
        } else {
            format!("{} (@{})", snap.portal_user, snap.portal_domain)
        }
    } else {
        "未在线 / 未知".into()
    };
    let traf_txt = if snap.portal_online {
        format!("{} / {}", format_bytes(snap.portal_bytes_in), format_bytes(snap.portal_bytes_out))
    } else {
        "-".into()
    };
    let cols = [
        ("当前 Wi-Fi", wifi_txt),
        ("本机 IP 地址", ip_txt),
        ("门户在线账号", acc_txt),
        ("本次流量 (下/上)", traf_txt),
    ];
    let col_w = (pw - s(dpi, 40)) / 4;
    for (i, (k, v)) in cols.iter().enumerate() {
        let cx = mx + s(dpi, 22) + (i as i32) * col_w;
        if i > 0 {
            let lx = cx - s(dpi, 12);
            cv.draw_dashed_line(
                lx as f32,
                (split_y + s(dpi, 14)) as f32,
                lx as f32,
                (hy + hh - s(dpi, 16)) as f32,
                C_DASH_LIGHT,
                1.0,
                s(dpi, 4) as f32,
                s(dpi, 3) as f32,
            );
        }
        draw_txt(hdc, gs.font_small, GDI_MUTED, k, cx, split_y + s(dpi, 14), col_w - s(dpi, 18), s(dpi, 18), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        draw_txt(hdc, gs.font_bold, GDI_INK, v, cx, split_y + s(dpi, 36), col_w - s(dpi, 18), s(dpi, 24), DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    }

    // 4 Stat cards row
    let sy = hy + hh + s(dpi, 16);
    let sh = s(dpi, 78);
    let gap = s(dpi, 14);
    let sw = (pw - gap * 3) / 4;
    let stats = [
        ("Wi-Fi 切换刷新", st.wifi_reconnects, String::new(), C_BLUE),
        ("系统休眠唤醒", st.system_wakes, st.last_wake_time, C_BLUE),
        ("检测到断网", st.disconnect_count, st.last_disconnect_time, C_PINK),
        ("自动认证成功", st.auth_successes, st.last_success_time, C_GREEN),
    ];
    for (i, (label, num, last, hi)) in stats.iter().enumerate() {
        let sx = mx + (i as i32) * (sw + gap);
        cv.draw_sketch_box(
            sx as f32,
            sy as f32,
            sw as f32,
            sh as f32,
            s(dpi, 15) as f32,
            Some(C_CARD),
            Some(C_INK),
            1.25,
            0.6,
            50 + i as u32,
        );
        // Light marker underline under the number (clean, airy, zero side stripes!)
        let ns = num.to_string();
        let sw_marker = (s(dpi, 28) + (ns.len() as i32 - 1) * s(dpi, 11)).min(sw - s(dpi, 32));
        cv.draw_marker_swipe(
            (sx + s(dpi, 14)) as f32,
            (sy + s(dpi, 39)) as f32,
            sw_marker as f32,
            s(dpi, 11) as f32,
            *hi,
            70 + i as u32,
        );
        draw_txt(hdc, gs.font_small, GDI_MUTED, label, sx + s(dpi, 16), sy + s(dpi, 10), sw - s(dpi, 28), s(dpi, 18), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        draw_txt(hdc, gs.font_stat, GDI_INK, &ns, sx + s(dpi, 16), sy + s(dpi, 27), sw - s(dpi, 28), s(dpi, 28), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        let sub_t = if i == 0 {
            "含掉线切回刷新".into()
        } else if last.is_empty() {
            "暂无记录".into()
        } else {
            format!("上次 {}", &last[5.min(last.len())..])
        };
        draw_txt(hdc, gs.font_small, GDI_MUTED, &sub_t, sx + s(dpi, 16), sy + s(dpi, 54), sw - s(dpi, 28), s(dpi, 16), DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    }

    // Recent records card
    let ry = sy + sh + s(dpi, 16);
    let rh = s(dpi, 232);
    cv.draw_sketch_box(
        mx as f32,
        ry as f32,
        pw as f32,
        rh as f32,
        s(dpi, 16) as f32,
        Some(C_CARD),
        Some(C_INK),
        1.35,
        0.7,
        99,
    );
    cv.draw_marker_swipe(
        (mx + s(dpi, 18)) as f32,
        (ry + s(dpi, 23)) as f32,
        s(dpi, 134) as f32,
        s(dpi, 11) as f32,
        C_YELLOW,
        122,
    );
    draw_txt(hdc, gs.font_bold, GDI_INK, "最近运行与重连记录", mx + s(dpi, 20), ry + s(dpi, 14), s(dpi, 200), s(dpi, 24), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    cv.draw_dashed_line(
        (mx + s(dpi, 18)) as f32,
        (ry + s(dpi, 46)) as f32,
        (mx + pw - s(dpi, 18)) as f32,
        (ry + s(dpi, 46)) as f32,
        C_DASH_LIGHT,
        1.1,
        s(dpi, 5) as f32,
        s(dpi, 4) as f32,
    );

    if gs.recent_rows.is_empty() {
        draw_txt(
            hdc,
            gs.font_norm,
            GDI_MUTED,
            "暂无记录，完成配置后会自动记录启动、唤醒、断网与重连信息。",
            mx + s(dpi, 22),
            ry + s(dpi, 96),
            pw - s(dpi, 44),
            s(dpi, 30),
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    } else {
        let row_h = s(dpi, 29);
        for (i, r) in gs.recent_rows.iter().take(6).enumerate() {
            let y = ry + s(dpi, 52) + (i as i32) * row_h;
            if i > 0 {
                cv.draw_dashed_line(
                    (mx + s(dpi, 22)) as f32,
                    y as f32,
                    (mx + pw - s(dpi, 22)) as f32,
                    y as f32,
                    C_DASH_LIGHT,
                    0.9,
                    s(dpi, 4) as f32,
                    s(dpi, 4) as f32,
                );
            }
            let (pbg, pfg) = event_pastel(&r.event);
            let rx = mx + s(dpi, 22);
            draw_txt(hdc, gs.font_small, GDI_MUTED, &r.time, rx, y, s(dpi, 134), row_h, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            // Pastel event pill
            cv.draw_sketch_box(
                (rx + s(dpi, 138)) as f32,
                (y + s(dpi, 5)) as f32,
                s(dpi, 76) as f32,
                (row_h - s(dpi, 10)) as f32,
                s(dpi, 9) as f32,
                Some(pbg),
                None,
                0.0,
                0.35,
                200 + i as u32,
            );
            draw_txt(hdc, gs.font_small, pfg, &r.label, rx + s(dpi, 138), y, s(dpi, 76), row_h, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            draw_txt(hdc, gs.font_small, GDI_INK, &r.result, rx + s(dpi, 224), y, s(dpi, 60), row_h, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            draw_txt(hdc, gs.font_small, GDI_INK, &r.wifi, rx + s(dpi, 286), y, s(dpi, 106), row_h, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
            draw_txt(hdc, gs.font_small, GDI_MUTED, &r.ip, rx + s(dpi, 396), y, s(dpi, 108), row_h, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            draw_txt(hdc, gs.font_small, GDI_INK, &r.detail, rx + s(dpi, 508), y, pw - s(dpi, 550), row_h, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        }
    }

    // Footer tip
    draw_txt(
        hdc,
        gs.font_small,
        GDI_MUTED,
        "小贴士：按住顶部空白处可拖动窗口；点右上角 × 销毁界面并最小化到托盘后台守护。",
        mx + s(dpi, 4),
        ry + rh + s(dpi, 10),
        pw - s(dpi, 110),
        s(dpi, 24),
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
}

unsafe fn paint_tab_settings(
    cv: &Canvas,
    hdc: HDC,
    gs: &mut GuiState,
    mx: i32,
    pw: i32,
    dpi: i32,
) {
    // Card 1: Srun Account
    let c1y = s(dpi, 90);
    let c1h = s(dpi, 178);
    cv.draw_sketch_box(mx as f32, c1y as f32, pw as f32, c1h as f32, s(dpi, 16) as f32, Some(C_CARD), Some(C_INK), 1.35, 0.7, 401);
    cv.draw_marker_swipe((mx + s(dpi, 18)) as f32, (c1y + s(dpi, 22)) as f32, s(dpi, 118) as f32, s(dpi, 10) as f32, C_YELLOW, 402);
    draw_txt(hdc, gs.font_bold, GDI_INK, "深澜认证账号配置", mx + s(dpi, 20), c1y + s(dpi, 12), s(dpi, 200), s(dpi, 24), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    cv.draw_dashed_line((mx + s(dpi, 18)) as f32, (c1y + s(dpi, 40)) as f32, (mx + pw - s(dpi, 18)) as f32, (c1y + s(dpi, 40)) as f32, C_DASH_LIGHT, 1.0, s(dpi, 5) as f32, s(dpi, 4) as f32);

    let half_w = pw / 2;
    let col2 = mx + half_w + s(dpi, 8);
    draw_txt(hdc, gs.font_norm, GDI_INK, "认证网址", mx + s(dpi, 20), c1y + s(dpi, 49), s(dpi, 76), s(dpi, 26), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    draw_txt(hdc, gs.font_norm, GDI_INK, "运营商", col2, c1y + s(dpi, 49), s(dpi, 76), s(dpi, 26), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    draw_txt(hdc, gs.font_norm, GDI_INK, "校园网账号", mx + s(dpi, 20), c1y + s(dpi, 83), s(dpi, 76), s(dpi, 26), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    draw_txt(hdc, gs.font_norm, GDI_INK, "自定义后缀", col2, c1y + s(dpi, 83), s(dpi, 76), s(dpi, 26), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    draw_txt(hdc, gs.font_norm, GDI_INK, "校园网密码", mx + s(dpi, 20), c1y + s(dpi, 117), s(dpi, 76), s(dpi, 26), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    draw_txt(hdc, gs.font_norm, GDI_INK, "AC_ID", col2, c1y + s(dpi, 117), s(dpi, 76), s(dpi, 26), DT_LEFT | DT_VCENTER | DT_SINGLELINE);

    // Card 2: Wi-Fi
    let c2y = c1y + c1h + s(dpi, 14);
    let c2h = s(dpi, 148);
    cv.draw_sketch_box(mx as f32, c2y as f32, pw as f32, c2h as f32, s(dpi, 16) as f32, Some(C_CARD), Some(C_INK), 1.35, 0.7, 411);
    cv.draw_marker_swipe((mx + s(dpi, 18)) as f32, (c2y + s(dpi, 22)) as f32, s(dpi, 146) as f32, s(dpi, 10) as f32, C_BLUE, 412);
    draw_txt(hdc, gs.font_bold, GDI_INK, "Wi-Fi 自动选择与切换", mx + s(dpi, 20), c2y + s(dpi, 12), s(dpi, 240), s(dpi, 24), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    cv.draw_dashed_line((mx + s(dpi, 18)) as f32, (c2y + s(dpi, 40)) as f32, (mx + pw - s(dpi, 18)) as f32, (c2y + s(dpi, 40)) as f32, C_DASH_LIGHT, 1.0, s(dpi, 5) as f32, s(dpi, 4) as f32);

    draw_txt(hdc, gs.font_norm, GDI_INK, "首选 Wi-Fi", mx + s(dpi, 20), c2y + s(dpi, 74), s(dpi, 76), s(dpi, 26), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    draw_txt(hdc, gs.font_norm, GDI_INK, "备用 Wi-Fi", mx + s(dpi, 20), c2y + s(dpi, 108), s(dpi, 76), s(dpi, 26), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    draw_txt(hdc, gs.font_norm, GDI_INK, "忽略 Wi-Fi", col2, c2y + s(dpi, 108), s(dpi, 76), s(dpi, 26), DT_LEFT | DT_VCENTER | DT_SINGLELINE);

    // Card 3: Daemon & Autostart
    let c3y = c2y + c2h + s(dpi, 14);
    let c3h = s(dpi, 122);
    cv.draw_sketch_box(mx as f32, c3y as f32, pw as f32, c3h as f32, s(dpi, 16) as f32, Some(C_CARD), Some(C_INK), 1.35, 0.7, 421);
    cv.draw_marker_swipe((mx + s(dpi, 18)) as f32, (c3y + s(dpi, 22)) as f32, s(dpi, 134) as f32, s(dpi, 10) as f32, C_GREEN, 422);
    draw_txt(hdc, gs.font_bold, GDI_INK, "内核守护与开机自启", mx + s(dpi, 20), c3y + s(dpi, 12), s(dpi, 240), s(dpi, 24), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    cv.draw_dashed_line((mx + s(dpi, 18)) as f32, (c3y + s(dpi, 40)) as f32, (mx + pw - s(dpi, 18)) as f32, (c3y + s(dpi, 40)) as f32, C_DASH_LIGHT, 1.0, s(dpi, 5) as f32, s(dpi, 4) as f32);

    draw_txt(hdc, gs.font_norm, GDI_INK, "兜底心跳(秒)", mx + s(dpi, 20), c3y + s(dpi, 50), s(dpi, 84), s(dpi, 26), DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    draw_txt(hdc, gs.font_norm, GDI_INK, "Wi-Fi超时(秒)", mx + s(dpi, 206), c3y + s(dpi, 50), s(dpi, 88), s(dpi, 26), DT_LEFT | DT_VCENTER | DT_SINGLELINE);

    // Draw smooth rounded charcoal frames around every native borderless edit/combobox!
    let custom_enabled = {
        let idx = SendMessageW(gs.cb_isp, CB_GETCURSEL, 0, 0) as usize;
        gs.isp_items.get(idx).map(|x| x.1 == "__custom__").unwrap_or(false)
    };
    for (idx, fr) in gs.input_frames.iter().enumerate() {
        let fill = if idx == 3 && !custom_enabled { C_DISABLED } else { C_INPUT };
        cv.draw_sketch_box(
            fr.x as f32,
            fr.y as f32,
            fr.w as f32,
            fr.h as f32,
            s(dpi, 9) as f32,
            Some(fill),
            Some(C_INK_SOFT),
            1.15,
            0.35,
            fr.seed,
        );
    }

    // Hand-drawn smooth checkboxes
    let checks: [(i32, i32, &str, bool, usize); 8] = [
        (col2 + s(dpi, 152), c1y + s(dpi, 120), "自动探测 AC_ID", gs.settings.auto_acid, 0),
        (mx + s(dpi, 20), c1y + s(dpi, 150), "自动保存密码（Windows DPAPI 本机账户加密，不以明文落盘）", gs.settings.remember, 1),
        (mx + s(dpi, 20), c2y + s(dpi, 48), "断网或开机未联网时自动连接指定校园网 Wi-Fi", gs.settings.wifi_on, 2),
        (mx + s(dpi, 368), c2y + s(dpi, 48), "连其他 Wi-Fi 有网时也强制切回校园网", gs.settings.force_wifi, 3),
        (mx + s(dpi, 404), c3y + s(dpi, 53), "启用断网自动重连", gs.settings.auto_rec, 4),
        (mx + s(dpi, 20), c3y + s(dpi, 88), "启动时静默驻留托盘", gs.settings.start_min, 5),
        (mx + s(dpi, 206), c3y + s(dpi, 88), "断线 / 重连气泡通知", gs.settings.notify, 6),
        (mx + s(dpi, 404), c3y + s(dpi, 88), "开机自动启动（Run 注册表，免管理员）", gs.settings.autostart_on, 7),
    ];
    for (cx, cy, label, checked, idx) in checks {
        let hovered = gs.hover_hit == Some(HitAction::Check(idx));
        let mut hr = draw_checkbox(cv, hdc, gs.font_small, cx, cy, label, checked, hovered, dpi, 600 + idx as u32);
        hr.action = HitAction::Check(idx);
        gs.hits.push(hr);
    }

    // Save feedback message beside save button
    if !gs.settings.save_msg.is_empty() {
        let sby = c3y + c3h + s(dpi, 16);
        let msg_w = (gs.settings.save_msg.chars().count() as i32 * s(dpi, 12))
            .clamp(s(dpi, 120), pw - s(dpi, 190));
        cv.draw_marker_swipe(
            (mx + s(dpi, 164)) as f32,
            (sby + s(dpi, 8)) as f32,
            msg_w as f32,
            s(dpi, 16) as f32,
            C_GREEN,
            777,
        );
        draw_txt(
            hdc,
            gs.font_bold,
            GDI_GREEN_TXT,
            &gs.settings.save_msg,
            mx + s(dpi, 168),
            sby + s(dpi, 2),
            pw - s(dpi, 180),
            s(dpi, 28),
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
    }
}

unsafe fn paint_tab_history(
    cv: &Canvas,
    hdc: HDC,
    gs: &mut GuiState,
    c: &AppContext,
    mx: i32,
    pw: i32,
    ch: i32,
    dpi: i32,
) {
    // Smooth pastel filter pill chips
    let fy = s(dpi, 90);
    let fh = s(dpi, 28);
    let mut fx = mx;
    for (i, (name, _)) in EVENT_CATEGORIES.iter().enumerate() {
        let fw = s(dpi, 24) + (name.chars().count() as i32) * s(dpi, 13);
        let active = gs.filter_idx == i;
        let hovered = gs.hover_hit == Some(HitAction::Filter(i));
        let active_col = match i {
            1 => C_BLUE,
            2 => C_GREEN,
            3 => C_PINK,
            _ => C_YELLOW,
        };
        let fill = if active {
            Some(active_col)
        } else if hovered {
            Some(C_HOVER_PAPER)
        } else {
            Some(C_CARD)
        };
        cv.draw_sketch_box(
            fx as f32,
            fy as f32,
            fw as f32,
            fh as f32,
            s(dpi, 14) as f32,
            fill,
            Some(if active { C_INK } else { C_DASH }),
            if active { 1.3 } else { 1.0 },
            0.4,
            800 + i as u32,
        );
        draw_txt(
            hdc,
            if active { gs.font_bold } else { gs.font_small },
            GDI_INK,
            name,
            fx,
            fy,
            fw,
            fh,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        gs.hits.push(HitRect {
            x: fx,
            y: fy,
            w: fw,
            h: fh,
            action: HitAction::Filter(i),
        });
        fx += fw + s(dpi, 8);
    }

    // Notebook log card
    let ly = s(dpi, 132);
    let lh = (ch - ly - s(dpi, 42)).max(s(dpi, 200));
    cv.draw_sketch_box(
        mx as f32,
        ly as f32,
        pw as f32,
        lh as f32,
        s(dpi, 16) as f32,
        Some(C_CARD),
        Some(C_INK),
        1.35,
        0.7,
        850,
    );

    // Table header
    let rx = mx + s(dpi, 20);
    let hh = s(dpi, 32);
    draw_txt(hdc, gs.font_bold, GDI_INK, "时间", rx, ly + s(dpi, 6), s(dpi, 132), hh, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    draw_txt(hdc, gs.font_bold, GDI_INK, "事件", rx + s(dpi, 136), ly + s(dpi, 6), s(dpi, 76), hh, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    draw_txt(hdc, gs.font_bold, GDI_INK, "结果", rx + s(dpi, 222), ly + s(dpi, 6), s(dpi, 58), hh, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    draw_txt(hdc, gs.font_bold, GDI_INK, "Wi-Fi", rx + s(dpi, 282), ly + s(dpi, 6), s(dpi, 96), hh, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    draw_txt(hdc, gs.font_bold, GDI_INK, "IP 地址", rx + s(dpi, 382), ly + s(dpi, 6), s(dpi, 102), hh, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    draw_txt(hdc, gs.font_bold, GDI_INK, "耗时", rx + s(dpi, 488), ly + s(dpi, 6), s(dpi, 56), hh, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
    draw_txt(hdc, gs.font_bold, GDI_INK, "详细信息", rx + s(dpi, 558), ly + s(dpi, 6), pw - s(dpi, 594), hh, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    cv.draw_dashed_line(
        (mx + s(dpi, 16)) as f32,
        (ly + s(dpi, 40)) as f32,
        (mx + pw - s(dpi, 16)) as f32,
        (ly + s(dpi, 40)) as f32,
        C_DASH,
        1.1,
        s(dpi, 5) as f32,
        s(dpi, 4) as f32,
    );

    let row_h = s(dpi, 30);
    let visible_rows = ((lh - s(dpi, 52)) / row_h).max(1) as usize;
    let max_scroll = gs.hist_rows.len().saturating_sub(visible_rows);
    if gs.hist_scroll > max_scroll {
        gs.hist_scroll = max_scroll;
    }

    if gs.hist_rows.is_empty() {
        draw_txt(
            hdc,
            gs.font_norm,
            GDI_MUTED,
            "当前筛选下没有记录。",
            mx + s(dpi, 20),
            ly + lh / 2 - s(dpi, 14),
            pw - s(dpi, 40),
            s(dpi, 28),
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    } else {
        for (vi, r) in gs.hist_rows.iter().skip(gs.hist_scroll).take(visible_rows).enumerate() {
            let y = ly + s(dpi, 46) + (vi as i32) * row_h;
            if vi > 0 {
                cv.draw_dashed_line(
                    (mx + s(dpi, 20)) as f32,
                    y as f32,
                    (mx + pw - s(dpi, 20)) as f32,
                    y as f32,
                    C_DASH_LIGHT,
                    0.9,
                    s(dpi, 4) as f32,
                    s(dpi, 4) as f32,
                );
            }
            let (pbg, pfg) = event_pastel(&r.event);
            draw_txt(hdc, gs.font_small, GDI_MUTED, &r.time, rx, y, s(dpi, 132), row_h, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            cv.draw_sketch_box(
                (rx + s(dpi, 136)) as f32,
                (y + s(dpi, 5)) as f32,
                s(dpi, 76) as f32,
                (row_h - s(dpi, 10)) as f32,
                s(dpi, 9) as f32,
                Some(pbg),
                None,
                0.0,
                0.35,
                900 + vi as u32,
            );
            draw_txt(hdc, gs.font_small, pfg, &r.label, rx + s(dpi, 136), y, s(dpi, 76), row_h, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            draw_txt(hdc, gs.font_small, GDI_INK, &r.result, rx + s(dpi, 222), y, s(dpi, 58), row_h, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            draw_txt(hdc, gs.font_small, GDI_INK, &r.wifi, rx + s(dpi, 282), y, s(dpi, 96), row_h, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
            draw_txt(hdc, gs.font_small, GDI_MUTED, &r.ip, rx + s(dpi, 382), y, s(dpi, 102), row_h, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            let dur = if r.duration_ms.is_empty() { String::new() } else { format!("{}ms", r.duration_ms) };
            draw_txt(hdc, gs.font_small, GDI_MUTED, &dur, rx + s(dpi, 488), y, s(dpi, 56), row_h, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
            draw_txt(hdc, gs.font_small, GDI_INK, &r.detail, rx + s(dpi, 558), y, pw - s(dpi, 594), row_h, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        }

        // Subtle rounded scroll thumb when scrollable
        if max_scroll > 0 {
            let track_y = ly + s(dpi, 48);
            let track_h = lh - s(dpi, 60);
            let thumb_h = ((track_h * visible_rows as i32) / gs.hist_rows.len() as i32).max(s(dpi, 28));
            let thumb_y = track_y + ((track_h - thumb_h) * gs.hist_scroll as i32) / max_scroll as i32;
            cv.draw_sketch_box(
                (mx + pw - s(dpi, 10)) as f32,
                thumb_y as f32,
                s(dpi, 4) as f32,
                thumb_h as f32,
                2.0,
                Some(C_DASH_LIGHT),
                None,
                0.0,
                0.0,
                999,
            );
        }
    }

    let foot = format!(
        "共 {} 条记录（滚轮翻页）  ·  数据目录：{}",
        gs.hist_rows.len(),
        c.storage.data_dir.display()
    );
    draw_txt(hdc, gs.font_small, GDI_MUTED, &foot, mx + s(dpi, 4), ly + lh + s(dpi, 8), pw, s(dpi, 22), DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
}

unsafe fn set_tab_visibility(gs: &GuiState) {
    let show = |v: &[HWND], on: bool| {
        for &h in v {
            ShowWindow(h, if on { SW_SHOW } else { SW_HIDE });
        }
    };
    show(&gs.btns_tab0, gs.active_tab == 0);
    show(&gs.btns_tab1, gs.active_tab == 1);
    show(&gs.inputs_tab1, gs.active_tab == 1);
    show(&gs.btns_tab2, gs.active_tab == 2);
}

unsafe fn populate_wifi_dropdown(gs: &GuiState, c: &AppContext) {
    let cur = get_text(gs.cb_primary_wifi);
    SendMessageW(gs.cb_primary_wifi, CB_RESETCONTENT, 0, 0);
    let mut merged = c.monitor.wlan.list_saved_profiles();
    for (n, _) in c.monitor.wlan.list_visible_ssids() {
        if !merged.contains(&n) {
            merged.push(n);
        }
    }
    for name in &merged {
        let w = ffi::to_wide(name);
        SendMessageW(gs.cb_primary_wifi, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
    }
    set_text(gs.cb_primary_wifi, &cur);
}

unsafe fn rebuild_isp_dropdown(gs: &mut GuiState, detected: &[(String, String)], select_val: Option<&str>) {
    let mut items: Vec<(String, String)> = detected.to_vec();
    for (lbl, val) in ISP_OPTIONS {
        if !items.iter().any(|(_, existing)| existing == *val) {
            items.push((lbl.to_string(), val.to_string()));
        }
    }
    SendMessageW(gs.cb_isp, CB_RESETCONTENT, 0, 0);
    for (lbl, _) in &items {
        let w = ffi::to_wide(lbl);
        SendMessageW(gs.cb_isp, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
    }
    gs.isp_items = items;

    let want = select_val.unwrap_or("").trim();
    let norm_want = if want.is_empty() || want == "__custom__" {
        want.to_string()
    } else {
        normalize_domain_suffix(want)
    };
    let custom_idx = gs.isp_items.iter().position(|(_, v)| v == "__custom__").unwrap_or(0);
    let sel_idx = if let Some(idx) = gs.isp_items.iter().position(|(_, v)| *v == norm_want) {
        idx
    } else if !norm_want.is_empty() {
        set_text(gs.ed_custom_dom, &norm_want);
        custom_idx
    } else {
        0
    };
    SendMessageW(gs.cb_isp, CB_SETCURSEL, sel_idx, 0);
    let is_custom = gs.isp_items.get(sel_idx).map(|(_, v)| v == "__custom__").unwrap_or(false);
    EnableWindow(gs.ed_custom_dom, if is_custom { 1 } else { 0 });
}

fn spawn_isp_detect(hwnd: HWND, c: &AppContext, mut portal_url: String, acid: String, manual: bool) {
    portal_url = portal_url.trim().trim_end_matches('/').to_string();
    if portal_url.is_empty() {
        return;
    }
    if !portal_url.starts_with("http://") && !portal_url.starts_with("https://") {
        portal_url = format!("http://{}", portal_url);
    }
    let hwnd_val = hwnd as usize;
    let srun = std::sync::Arc::clone(&c.monitor.srun);
    std::thread::Builder::new()
        .stack_size(128 * 1024)
        .spawn(move || {
            let disc = srun.discover_isp_domains(&portal_url, &acid);
            let slot = PENDING_ISP.get_or_init(|| Mutex::new(None));
            *slot.lock().unwrap() = Some((manual, disc));
            unsafe { PostMessageW(hwnd_val as HWND, WM_APP_ISP_DETECTED, 0, 0) };
        })
        .ok();
}

unsafe fn load_config_to_ui(gs: &mut GuiState, c: &AppContext) {
    let cfg = c.storage.get_config();
    set_text(gs.ed_portal, &cfg.portal_url);
    set_text(gs.ed_user, &cfg.username);
    set_text(gs.ed_pw, &c.storage.get_password());
    set_text(gs.ed_acid, &cfg.ac_id);
    set_text(gs.ed_custom_dom, &cfg.custom_domain);

    let initial_sel = if cfg.domain == "__custom__" {
        "__custom__"
    } else {
        cfg.domain.as_str()
    };
    rebuild_isp_dropdown(gs, &[], Some(initial_sel));

    populate_wifi_dropdown(gs, c);
    set_text(gs.cb_primary_wifi, &cfg.primary_wifi);
    set_text(gs.ed_backup_wifi, &cfg.backup_wifis.join(", "));
    set_text(gs.ed_ignore_wifi, &cfg.ignored_wifis.join(", "));
    set_text(gs.ed_interval, &cfg.check_interval_sec.to_string());
    set_text(gs.ed_wifi_wait, &cfg.wifi_wait_sec.to_string());

    gs.settings = SettingsState {
        auto_acid: cfg.auto_detect_acid,
        remember: cfg.remember_password,
        wifi_on: cfg.wifi_enabled,
        force_wifi: cfg.force_campus_wifi,
        auto_rec: cfg.auto_reconnect,
        start_min: cfg.start_minimized,
        notify: cfg.show_notifications,
        autostart_on: autostart::is_enabled(),
        pw_shown: false,
        save_msg: String::new(),
    };
}

unsafe fn reload_rows(gs: &mut GuiState, c: &AppContext) {
    gs.recent_rows = c.storage.load_history(6, &[]);
    let filter = EVENT_CATEGORIES.get(gs.filter_idx).map(|x| x.1).unwrap_or(&[]);
    gs.hist_rows = c.storage.load_history(1000, filter);
    // Sync Pause button text
    if let Some(&bp) = gs.btns_tab0.get(1) {
        set_text(bp, if c.monitor.is_paused() { "恢复守护" } else { "暂停守护" });
    }
}

unsafe fn save_settings(gs: &mut GuiState, c: &AppContext) {
    let interval = get_text(gs.ed_interval).trim().parse::<u32>().unwrap_or(30).clamp(5, 600);
    let wifi_wait = get_text(gs.ed_wifi_wait).trim().parse::<u32>().unwrap_or(12).clamp(4, 60);
    let isp_idx = SendMessageW(gs.cb_isp, CB_GETCURSEL, 0, 0) as usize;
    let dom = gs.isp_items.get(isp_idx).map(|x| x.1.clone()).unwrap_or_default();
    let mut custom_dom = get_text(gs.ed_custom_dom).trim().to_string();
    if dom == "__custom__" && !custom_dom.is_empty() && !custom_dom.starts_with('@') {
        custom_dom.insert(0, '@');
    }
    let split = |s: String| -> Vec<String> {
        s.replace('，', ",")
            .split(',')
            .map(|x| x.trim().to_string())
            .filter(|x| !x.is_empty())
            .collect()
    };

    let mut cfg = c.storage.get_config();
    let mut portal = get_text(gs.ed_portal).trim().trim_end_matches('/').to_string();
    if !portal.is_empty() && !portal.starts_with("http://") && !portal.starts_with("https://") {
        portal = format!("http://{}", portal);
    }
    cfg.portal_url = portal;
    cfg.username = get_text(gs.ed_user).trim().to_string();
    cfg.remember_password = gs.settings.remember;
    cfg.domain = dom.clone();
    cfg.custom_domain = custom_dom.clone();
    cfg.ac_id = {
        let a = get_text(gs.ed_acid).trim().to_string();
        if a.is_empty() { "1".into() } else { a }
    };
    cfg.auto_detect_acid = gs.settings.auto_acid;
    cfg.wifi_enabled = gs.settings.wifi_on;
    cfg.primary_wifi = get_text(gs.cb_primary_wifi).trim().to_string();
    cfg.backup_wifis = split(get_text(gs.ed_backup_wifi));
    cfg.ignored_wifis = split(get_text(gs.ed_ignore_wifi));
    cfg.force_campus_wifi = gs.settings.force_wifi;
    cfg.check_interval_sec = interval;
    cfg.wifi_wait_sec = wifi_wait;
    cfg.auto_reconnect = gs.settings.auto_rec;
    cfg.start_minimized = gs.settings.start_min;
    cfg.show_notifications = gs.settings.notify;

    c.storage.save_config(cfg.clone());
    c.storage.set_password(&get_text(gs.ed_pw), cfg.remember_password);

    // Reflect normalized/clamped values back into UI fields so display always matches saved config
    set_text(gs.ed_portal, &cfg.portal_url);
    set_text(gs.ed_custom_dom, &cfg.custom_domain);
    set_text(gs.ed_acid, &cfg.ac_id);
    set_text(gs.ed_interval, &cfg.check_interval_sec.to_string());
    set_text(gs.ed_wifi_wait, &cfg.wifi_wait_sec.to_string());

    gs.settings.save_msg = match autostart::set_enabled(gs.settings.autostart_on) {
        Ok(_) => "已保存并立即生效！".into(),
        Err(e) => format!("设置已保存（自启：{}）", e),
    };
    c.storage.record_event(
        "settings_saved",
        "已保存",
        &cfg.primary_wifi,
        "",
        None,
        &format!("域={}, 心跳={}s", if dom == "__custom__" { &custom_dom } else { &dom }, interval),
    );
    reload_rows(gs, c);
    InvalidateRect(gs.hwnd, ptr::null(), 0);
}

// ---------- Custom Hand-Drawn Notebook Modal Dialog (replaces ugly native MessageBoxW) ----------

#[derive(Clone, Copy, PartialEq, Eq)]
enum DlgTone {
    Info,    // pastel blue
    Success, // pastel green
    Danger,  // pastel pink (logout / clear)
}

struct DlgState {
    dpi: i32,
    cw: i32,
    ch: i32,
    title: String,
    message: String,
    tone: DlgTone,
    confirm_label: String,
    cancel_label: Option<String>,
    hover_btn: u8, // 0=none, 1=ok, 2=cancel, 3=close
    done: bool,
    accepted: bool,
    font_bold: HFONT,
    font_norm: HFONT,
    tracking: bool,
}

thread_local! {
    static DLG_STATE: RefCell<Option<DlgState>> = const { RefCell::new(None) };
}

fn dlg_rects(dpi: i32, cw: i32, ch: i32, has_cancel: bool) -> ((i32, i32, i32, i32), (i32, i32, i32, i32), (i32, i32, i32, i32)) {
    let bw = s(dpi, 84);
    let bh = s(dpi, 32);
    let by = ch - s(dpi, 22) - bh;
    let ok_x = cw - s(dpi, 24) - bw;
    let cancel_x = if has_cancel { ok_x - s(dpi, 10) - bw } else { -999 };
    let cls_sz = s(dpi, 26);
    let cls = (cw - s(dpi, 18) - cls_sz, s(dpi, 14), cls_sz, cls_sz);
    ((ok_x, by, bw, bh), (cancel_x, by, bw, bh), cls)
}

unsafe extern "system" fn dlg_wnd_proc(hwnd: HWND, msg: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_NCHITTEST => {
            let mut pt = POINT {
                x: (lparam & 0xFFFF) as i16 as i32,
                y: ((lparam >> 16) & 0xFFFF) as i16 as i32,
            };
            ScreenToClient(hwnd, &mut pt);
            let drag = DLG_STATE.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .and_then(|b| b.as_ref().map(|d| {
                        let (_, _, (cx, cy, cw, ch)) = dlg_rects(d.dpi, d.cw, d.ch, d.cancel_label.is_some());
                        let in_close = pt.x >= cx && pt.x <= cx + cw && pt.y >= cy && pt.y <= cy + ch;
                        pt.y >= 0 && pt.y < s(d.dpi, 50) && !in_close
                    }))
                    .unwrap_or(false)
            });
            return if drag { HTCAPTION } else { HTCLIENT };
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            DLG_STATE.with(|cell| {
                let Ok(b) = cell.try_borrow() else { return };
                let Some(d) = b.as_ref() else { return };
                let mem_dc = CreateCompatibleDC(hdc);
                let bmp = CreateCompatibleBitmap(hdc, d.cw, d.ch);
                let old_bmp = SelectObject(mem_dc, bmp);
                if let Some(cv) = Canvas::from_hdc(mem_dc) {
                    cv.draw_dot_grid_paper(d.cw, d.ch, s(d.dpi, 18), C_PAPER, C_DOT, (s(d.dpi, 2) as f32).max(1.6));
                    // Icon badge
                    let (badge_bg, badge_sym) = match d.tone {
                        DlgTone::Success => (C_GREEN, "✓"),
                        DlgTone::Danger => (C_PINK, "!"),
                        DlgTone::Info => (C_BLUE, "i"),
                    };
                    let mx = s(d.dpi, 22);
                    cv.draw_sketch_box(mx as f32, s(d.dpi, 14) as f32, s(d.dpi, 28) as f32, s(d.dpi, 28) as f32, s(d.dpi, 9) as f32, Some(badge_bg), Some(C_INK), 1.25, 0.4, 701);
                    draw_txt(mem_dc, d.font_bold, GDI_INK, badge_sym, mx, s(d.dpi, 14), s(d.dpi, 28), s(d.dpi, 28), DT_CENTER | DT_VCENTER | DT_SINGLELINE);

                    // Title with light highlighter swipe
                    let tw = (d.title.chars().count() as i32 * s(d.dpi, 15)).clamp(s(d.dpi, 60), d.cw - s(d.dpi, 130));
                    cv.draw_marker_swipe((mx + s(d.dpi, 36)) as f32, s(d.dpi, 24) as f32, tw as f32, s(d.dpi, 12) as f32, badge_bg, 702);
                    draw_txt(mem_dc, d.font_bold, GDI_INK, &d.title, mx + s(d.dpi, 38), s(d.dpi, 13), d.cw - s(d.dpi, 110), s(d.dpi, 30), DT_LEFT | DT_VCENTER | DT_SINGLELINE);

                    // Close X button
                    let (ok_rc, cancel_rc, cls_rc) = dlg_rects(d.dpi, d.cw, d.ch, d.cancel_label.is_some());
                    cv.draw_sketch_box(
                        cls_rc.0 as f32, cls_rc.1 as f32, cls_rc.2 as f32, cls_rc.3 as f32,
                        s(d.dpi, 8) as f32,
                        if d.hover_btn == 3 { Some(C_PINK) } else { None },
                        if d.hover_btn == 3 { Some(C_INK) } else { Some(C_DASH_LIGHT) },
                        1.1, 0.3, 703,
                    );
                    let cp = s(d.dpi, 8) as f32;
                    cv.draw_line(cls_rc.0 as f32 + cp, cls_rc.1 as f32 + cp, (cls_rc.0 + cls_rc.2) as f32 - cp, (cls_rc.1 + cls_rc.3) as f32 - cp, C_INK, 1.5);
                    cv.draw_line((cls_rc.0 + cls_rc.2) as f32 - cp, cls_rc.1 as f32 + cp, cls_rc.0 as f32 + cp, (cls_rc.1 + cls_rc.3) as f32 - cp, C_INK, 1.5);

                    // Dashed divider
                    cv.draw_dashed_line(mx as f32, s(d.dpi, 52) as f32, (d.cw - mx) as f32, s(d.dpi, 52) as f32, C_DASH, 1.0, s(d.dpi, 5) as f32, s(d.dpi, 4) as f32);

                    // Message body
                    draw_txt(
                        mem_dc,
                        d.font_norm,
                        GDI_INK,
                        &d.message,
                        mx + s(d.dpi, 2),
                        s(d.dpi, 68),
                        d.cw - mx * 2 - s(d.dpi, 4),
                        ok_rc.1 - s(d.dpi, 80),
                        DT_LEFT | DT_WORDBREAK,
                    );

                    // Cancel button
                    if let Some(ref clabel) = d.cancel_label {
                        cv.draw_sketch_box(
                            cancel_rc.0 as f32, cancel_rc.1 as f32, cancel_rc.2 as f32, cancel_rc.3 as f32,
                            s(d.dpi, 11) as f32,
                            Some(if d.hover_btn == 2 { C_HOVER_PAPER } else { C_CARD }),
                            Some(C_INK), 1.25, 0.45, 704,
                        );
                        draw_txt(mem_dc, d.font_norm, GDI_INK, clabel, cancel_rc.0, cancel_rc.1, cancel_rc.2, cancel_rc.3, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                    }

                    // Primary button
                    let (ok_fill, ok_hover, ok_txt) = match d.tone {
                        DlgTone::Danger => (C_PINK, hex_rgb(0xF9A8D4), GDI_PINK_TXT),
                        DlgTone::Success => (C_GREEN, hex_rgb(0x86EFAC), GDI_GREEN_TXT),
                        DlgTone::Info => (C_BLUE, hex_rgb(0x7DD3FC), GDI_BLUE_TXT),
                    };
                    cv.draw_sketch_box(
                        ok_rc.0 as f32, ok_rc.1 as f32, ok_rc.2 as f32, ok_rc.3 as f32,
                        s(d.dpi, 11) as f32,
                        Some(if d.hover_btn == 1 { ok_hover } else { ok_fill }),
                        Some(C_INK), 1.3, 0.45, 705,
                    );
                    draw_txt(mem_dc, d.font_bold, ok_txt, &d.confirm_label, ok_rc.0, ok_rc.1, ok_rc.2, ok_rc.3, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

                    // Outer rounded charcoal frame
                    cv.draw_sketch_box(0.75, 0.75, d.cw as f32 - 1.5, d.ch as f32 - 1.5, s(d.dpi, 10) as f32, None, Some(C_INK), 1.4, 0.0, 706);
                }
                BitBlt(hdc, 0, 0, d.cw, d.ch, mem_dc, 0, 0, SRCCOPY);
                SelectObject(mem_dc, old_bmp);
                DeleteObject(bmp);
                DeleteDC(mem_dc);
            });
            EndPaint(hwnd, &ps);
            return 0;
        }
        WM_MOUSEMOVE => {
            let mx = (lparam & 0xFFFF) as i16 as i32;
            let my = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let changed = DLG_STATE.with(|cell| {
                let Ok(mut b) = cell.try_borrow_mut() else { return false };
                let Some(d) = b.as_mut() else { return false };
                if !d.tracking {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    d.tracking = true;
                }
                let (ok_rc, cancel_rc, cls_rc) = dlg_rects(d.dpi, d.cw, d.ch, d.cancel_label.is_some());
                let hit = |r: (i32, i32, i32, i32)| mx >= r.0 && mx <= r.0 + r.2 && my >= r.1 && my <= r.1 + r.3;
                let next = if hit(ok_rc) { 1 } else if d.cancel_label.is_some() && hit(cancel_rc) { 2 } else if hit(cls_rc) { 3 } else { 0 };
                if next != d.hover_btn { d.hover_btn = next; true } else { false }
            });
            if changed {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            return 0;
        }
        WM_MOUSELEAVE => {
            let changed = DLG_STATE.with(|cell| {
                let Ok(mut b) = cell.try_borrow_mut() else { return false };
                let Some(d) = b.as_mut() else { return false };
                d.tracking = false;
                if d.hover_btn != 0 { d.hover_btn = 0; true } else { false }
            });
            if changed {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            return 0;
        }
        WM_SETCURSOR => {
            let hov = DLG_STATE.with(|cell| cell.try_borrow().ok().and_then(|b| b.as_ref().map(|d| d.hover_btn)).unwrap_or(0));
            if hov != 0 && (lparam & 0xFFFF) == 1 {
                SetCursor(LoadCursorW(ptr::null_mut(), IDC_HAND as *const u16));
                return 1;
            }
        }
        WM_LBUTTONDOWN => {
            let mx = (lparam & 0xFFFF) as i16 as i32;
            let my = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            DLG_STATE.with(|cell| {
                let Ok(mut b) = cell.try_borrow_mut() else { return };
                let Some(d) = b.as_mut() else { return };
                let (ok_rc, cancel_rc, cls_rc) = dlg_rects(d.dpi, d.cw, d.ch, d.cancel_label.is_some());
                let hit = |r: (i32, i32, i32, i32)| mx >= r.0 && mx <= r.0 + r.2 && my >= r.1 && my <= r.1 + r.3;
                if hit(ok_rc) {
                    d.accepted = true;
                    d.done = true;
                } else if (d.cancel_label.is_some() && hit(cancel_rc)) || hit(cls_rc) {
                    d.accepted = false;
                    d.done = true;
                }
            });
            return 0;
        }
        WM_KEYDOWN => {
            DLG_STATE.with(|cell| {
                let Ok(mut b) = cell.try_borrow_mut() else { return };
                let Some(d) = b.as_mut() else { return };
                if wparam == VK_RETURN {
                    d.accepted = true;
                    d.done = true;
                } else if wparam == VK_ESCAPE {
                    d.accepted = false;
                    d.done = true;
                }
            });
            return 0;
        }
        WM_APP_ISP_DETECTED => {
            let item = PENDING_ISP.get().and_then(|m| m.lock().ok().and_then(|mut g| g.take()));
            if let Some((manual, disc)) = item {
                GUI_STATE.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(gs) = b.as_mut() {
                            let cur_idx = SendMessageW(gs.cb_isp, CB_GETCURSEL, 0, 0) as usize;
                            let cur_val = gs.isp_items.get(cur_idx).map(|x| x.1.clone()).unwrap_or_default();
                            let cur_custom = get_text(gs.ed_custom_dom).trim().to_string();
                            let cur_effective = if cur_val == "__custom__" {
                                cur_custom
                            } else {
                                cur_val.clone()
                            };
                            let desired: Option<String> = if !disc.active_domain.is_empty()
                                && (manual || cur_effective.is_empty())
                            {
                                Some(disc.active_domain.clone())
                            } else if cur_val == "__custom__" && !cur_effective.is_empty() {
                                if disc.options.iter().any(|(_, v)| v == &normalize_domain_suffix(&cur_effective)) {
                                    Some(normalize_domain_suffix(&cur_effective))
                                } else {
                                    Some("__custom__".into())
                                }
                            } else if !cur_val.is_empty() {
                                Some(cur_val)
                            } else {
                                None
                            };
                            if !disc.options.is_empty() || !disc.active_domain.is_empty() {
                                rebuild_isp_dropdown(gs, &disc.options, desired.as_deref());
                            }
                            if gs.settings.auto_acid && !disc.ac_id.is_empty()
                                && (manual || get_text(gs.ed_acid).trim().is_empty())
                            {
                                set_text(gs.ed_acid, &disc.ac_id);
                            }
                            if manual {
                                gs.settings.save_msg = if !disc.options.is_empty() && !disc.active_domain.is_empty() {
                                    format!("已探测 {} 个运营商（在线：{}）", disc.options.len(), disc.active_domain)
                                } else if !disc.options.is_empty() {
                                    format!("已探测到 {} 个运营商，请选择", disc.options.len())
                                } else if !disc.active_domain.is_empty() {
                                    format!("已识别在线运营商：{}", disc.active_domain)
                                } else {
                                    "未探测到运营商，请检查认证网址".into()
                                };
                            } else if !disc.active_domain.is_empty() && cur_effective.is_empty() {
                                gs.settings.save_msg = format!("已自动识别运营商：{}", disc.active_domain);
                            }
                        }
                    }
                });
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            return 0;
        }
        WM_CLOSE => {
            DLG_STATE.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(d) = b.as_mut() {
                        d.accepted = false;
                        d.done = true;
                    }
                }
            });
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe fn show_sketch_dialog(
    parent: HWND,
    title: &str,
    message: &str,
    tone: DlgTone,
    confirm_label: &str,
    cancel_label: Option<&str>,
) -> bool {
    let hinst = GetModuleHandleW(ptr::null());
    let cls = ffi::to_wide("CampusReconnect_SketchDlg");
    DLG_CLS_INIT.call_once(|| {
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(dlg_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: ptr::null_mut(),
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW as *const u16),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: cls.as_ptr(),
            hIconSm: ptr::null_mut(),
        };
        RegisterClassExW(&wc);
    });

    let dpi = BTN_DPI.with(|d| d.get()).max(96);
    let w = s(dpi, 400);
    let h = s(dpi, 206);
    let mut prc = RECT::default();
    let (dx, dy) = if !parent.is_null() && GetWindowRect(parent, &mut prc) != 0 {
        (prc.left + (prc.right - prc.left - w) / 2, prc.top + (prc.bottom - prc.top - h) / 2)
    } else {
        ((ffi::GetSystemMetrics(0) - w) / 2, (ffi::GetSystemMetrics(1) - h) / 2)
    };

    let font_bold = create_font(dpi, 10, true);
    let font_norm = create_font(dpi, 9, false);
    DLG_STATE.with(|cell| {
        *cell.borrow_mut() = Some(DlgState {
            dpi,
            cw: w,
            ch: h,
            title: title.to_string(),
            message: message.to_string(),
            tone,
            confirm_label: confirm_label.to_string(),
            cancel_label: cancel_label.map(|x| x.to_string()),
            hover_btn: 0,
            done: false,
            accepted: false,
            font_bold,
            font_norm,
            tracking: false,
        });
    });

    let tw = ffi::to_wide(title);
    let dlg = CreateWindowExW(
        0, cls.as_ptr(), tw.as_ptr(),
        WS_POPUP | WS_VISIBLE,
        dx, dy, w, h,
        parent, ptr::null_mut(), hinst, ptr::null_mut(),
    );
    if dlg.is_null() {
        DLG_STATE.with(|cell| { let _ = cell.borrow_mut().take(); });
        DeleteObject(font_bold);
        DeleteObject(font_norm);
        return false;
    }

    let corner_pref: u32 = 2; // DWMWCP_ROUND
    let dwm_rc = DwmSetWindowAttribute(dlg, 33, &corner_pref as *const _ as *const _, 4);
    let no_border: u32 = 0xFFFFFFFE;
    let _ = DwmSetWindowAttribute(dlg, 34, &no_border as *const _ as *const _, 4);
    if dwm_rc != 0 {
        let r = s(dpi, 20);
        let rgn = ffi::CreateRoundRectRgn(0, 0, w + 1, h + 1, r, r);
        if !rgn.is_null() {
            SetWindowRgn(dlg, rgn, 1);
        }
    }

    if !parent.is_null() {
        EnableWindow(parent, 0);
    }
    SetForegroundWindow(dlg);
    InvalidateRect(dlg, ptr::null(), 0);
    UpdateWindow(dlg);

    let mut msg: MSG = std::mem::zeroed();
    loop {
        let done = DLG_STATE.with(|cell| cell.try_borrow().ok().and_then(|b| b.as_ref().map(|d| d.done)).unwrap_or(true));
        if done {
            break;
        }
        let r = GetMessageW(&mut msg, ptr::null_mut(), 0, 0);
        if r <= 0 {
            if r == 0 {
                // Re-post quit so main message loop exits cleanly too
                ffi::PostQuitMessage(msg.wParam as i32);
            }
            break;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }

    let accepted = DLG_STATE.with(|cell| cell.borrow_mut().take().map(|d| d.accepted).unwrap_or(false));
    if !parent.is_null() {
        EnableWindow(parent, 1);
        SetForegroundWindow(parent);
    }
    DestroyWindow(dlg);
    DeleteObject(font_bold);
    DeleteObject(font_norm);
    accepted
}

unsafe fn export_csv_dialog(hwnd: HWND, c: &AppContext) {
    let mut file_buf = [0u16; 520];
    ffi::copy_wide_into(&mut file_buf, "campus_reconnect_history.csv");
    let filter: Vec<u16> = "CSV 文件 (*.csv)\0*.csv\0所有文件 (*.*)\0*.*\0\0".encode_utf16().collect();
    let title = ffi::to_wide("导出运行与重连记录");
    let ext = ffi::to_wide("csv");
    let mut ofn: OPENFILENAMEW = std::mem::zeroed();
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = hwnd;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = file_buf.as_mut_ptr();
    ofn.nMaxFile = file_buf.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    ofn.lpstrDefExt = ext.as_ptr();
    ofn.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
    if GetSaveFileNameW(&mut ofn) != 0 {
        let p = PathBuf::from(ffi::from_wide_slice(&file_buf));
        match c.storage.export_csv(&p) {
            Ok(n) => {
                show_sketch_dialog(
                    hwnd,
                    "导出成功",
                    &format!("已导出 {} 条记录到：\n{}", n, p.display()),
                    DlgTone::Success,
                    "知道了",
                    None,
                );
            }
            Err(e) => {
                show_sketch_dialog(
                    hwnd,
                    "导出失败",
                    &format!("写入 CSV 文件失败：\n{}", e),
                    DlgTone::Danger,
                    "知道了",
                    None,
                );
            }
        }
    }
}

fn find_hit(gs: &GuiState, x: i32, y: i32) -> Option<HitAction> {
    gs.hits
        .iter()
        .find(|h| x >= h.x && x <= h.x + h.w && y >= h.y && y <= h.y + h.h)
        .map(|h| h.action)
}

unsafe extern "system" fn gui_wnd_proc(hwnd: HWND, msg: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let c = tray::ctx();
    match msg {
        WM_ERASEBKGND => return 1,
        WM_NCHITTEST => {
            let mut pt = POINT {
                x: (lparam & 0xFFFF) as i16 as i32,
                y: ((lparam >> 16) & 0xFFFF) as i16 as i32,
            };
            ScreenToClient(hwnd, &mut pt);
            let drag = GUI_STATE.with(|cell| {
                if let Ok(b) = cell.try_borrow() {
                    if let Some(gs) = b.as_ref() {
                        return pt.y >= 0 && pt.y < s(gs.dpi, 72) && find_hit(gs, pt.x, pt.y).is_none();
                    }
                }
                false
            });
            return if drag { HTCAPTION } else { HTCLIENT };
        }
        WM_PAINT => {
            GUI_STATE.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(gs) = b.as_mut() {
                        paint_window(hwnd, gs, c);
                    }
                }
            });
            return 0;
        }
        WM_DRAWITEM => {
            let dis = &*(lparam as *const DRAWITEMSTRUCT);
            let dpi = BTN_DPI.with(|d| d.get());
            draw_owner_button(dis, c, dpi);
            return 1;
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let hdc = wparam as HDC;
            SetBkColor(hdc, GDI_INPUT_BG);
            SetTextColor(hdc, GDI_INK);
            return GUI_STATE.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .and_then(|b| b.as_ref().map(|g| g.input_brush as LRESULT))
                    .unwrap_or(0)
            });
        }
        WM_CTLCOLORSTATIC => {
            let hdc = wparam as HDC;
            let ctrl = lparam as HWND;
            let is_disabled_custom = GUI_STATE.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .and_then(|b| b.as_ref().map(|g| g.ed_custom_dom == ctrl))
                    .unwrap_or(false)
            });
            if is_disabled_custom {
                SetBkColor(hdc, GDI_DISABLED_BG);
                SetTextColor(hdc, GDI_MUTED);
                return GUI_STATE.with(|cell| {
                    cell.try_borrow()
                        .ok()
                        .and_then(|b| b.as_ref().map(|g| g.disabled_brush as LRESULT))
                        .unwrap_or(0)
                });
            }
            SetBkMode(hdc, TRANSPARENT);
            SetBkColor(hdc, GDI_PAPER_BG);
            SetTextColor(hdc, GDI_INK);
            return GUI_STATE.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .and_then(|b| b.as_ref().map(|g| g.paper_brush as LRESULT))
                    .unwrap_or(0)
            });
        }
        WM_MOUSEMOVE => {
            let mx = (lparam & 0xFFFF) as i16 as i32;
            let my = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let need_repaint = GUI_STATE.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(gs) = b.as_mut() {
                        if !gs.tracking_mouse {
                            let mut tme = TRACKMOUSEEVENT {
                                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                                dwFlags: TME_LEAVE,
                                hwndTrack: hwnd,
                                dwHoverTime: 0,
                            };
                            TrackMouseEvent(&mut tme);
                            gs.tracking_mouse = true;
                        }
                        let next = find_hit(gs, mx, my);
                        if next != gs.hover_hit {
                            gs.hover_hit = next;
                            return true;
                        }
                    }
                }
                false
            });
            if need_repaint {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            return 0;
        }
        WM_MOUSELEAVE => {
            let need_repaint = GUI_STATE.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(gs) = b.as_mut() {
                        gs.tracking_mouse = false;
                        if gs.hover_hit.is_some() {
                            gs.hover_hit = None;
                            return true;
                        }
                    }
                }
                false
            });
            if need_repaint {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            return 0;
        }
        WM_SETCURSOR => {
            let hit = GUI_STATE.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .and_then(|b| b.as_ref().and_then(|g| g.hover_hit))
            });
            if hit.is_some() && (lparam & 0xFFFF) == 1 {
                SetCursor(LoadCursorW(ptr::null_mut(), IDC_HAND as *const u16));
                return 1;
            }
        }
        WM_LBUTTONDOWN => {
            let mx = (lparam & 0xFFFF) as i16 as i32;
            let my = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let action = GUI_STATE.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .and_then(|b| b.as_ref().and_then(|gs| find_hit(gs, mx, my)))
            });
            if let Some(act) = action {
                match act {
                    HitAction::WinMin => {
                        ShowWindow(hwnd, SW_MINIMIZE);
                        return 0;
                    }
                    HitAction::WinClose => {
                        PostMessageW(hwnd, WM_CLOSE, 0, 0);
                        return 0;
                    }
                    HitAction::Tab(idx) => {
                        let auto_detect_args = GUI_STATE.with(|cell| {
                            if let Ok(mut b) = cell.try_borrow_mut() {
                                if let Some(gs) = b.as_mut() {
                                    gs.active_tab = idx;
                                    gs.settings.save_msg.clear();
                                    set_tab_visibility(gs);
                                    reload_rows(gs, c);
                                    if idx == 1 && gs.isp_items.len() <= ISP_OPTIONS.len() {
                                        let pu = get_text(gs.ed_portal);
                                        if !pu.trim().is_empty() {
                                            return Some((pu, get_text(gs.ed_acid)));
                                        }
                                    }
                                }
                            }
                            None
                        });
                        if let Some((pu, ac)) = auto_detect_args {
                            spawn_isp_detect(hwnd, c, pu, ac, false);
                        }
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                    HitAction::Filter(idx) => {
                        GUI_STATE.with(|cell| {
                            if let Ok(mut b) = cell.try_borrow_mut() {
                                if let Some(gs) = b.as_mut() {
                                    gs.filter_idx = idx;
                                    gs.hist_scroll = 0;
                                    reload_rows(gs, c);
                                }
                            }
                        });
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                    HitAction::Check(k) => {
                        GUI_STATE.with(|cell| {
                            if let Ok(mut b) = cell.try_borrow_mut() {
                                if let Some(gs) = b.as_mut() {
                                    match k {
                                        0 => gs.settings.auto_acid = !gs.settings.auto_acid,
                                        1 => gs.settings.remember = !gs.settings.remember,
                                        2 => gs.settings.wifi_on = !gs.settings.wifi_on,
                                        3 => gs.settings.force_wifi = !gs.settings.force_wifi,
                                        4 => gs.settings.auto_rec = !gs.settings.auto_rec,
                                        5 => gs.settings.start_min = !gs.settings.start_min,
                                        6 => gs.settings.notify = !gs.settings.notify,
                                        7 => gs.settings.autostart_on = !gs.settings.autostart_on,
                                        _ => {}
                                    }
                                    gs.settings.save_msg.clear();
                                }
                            }
                        });
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                }
            }
            return 0;
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) & 0xFFFF) as i16 as i32;
            let need_repaint = GUI_STATE.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(gs) = b.as_mut() {
                        if gs.active_tab == 2 {
                            if delta > 0 {
                                gs.hist_scroll = gs.hist_scroll.saturating_sub(3);
                            } else {
                                gs.hist_scroll = gs.hist_scroll.saturating_add(3);
                            }
                            return true;
                        }
                    }
                }
                false
            });
            if need_repaint {
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            return 0;
        }
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            let code = ((wparam >> 16) & 0xFFFF) as u16;
            // Handle ALL modal/shell/re-entrant actions with ZERO RefCell borrow held!
            match id {
                IDC_BTN_RECONNECT => {
                    c.monitor.trigger_manual_reconnect();
                    return 0;
                }
                IDC_BTN_PAUSE => {
                    let p = c.monitor.is_paused();
                    c.monitor.set_paused(!p, "");
                    GUI_STATE.with(|cell| {
                        if let Ok(mut b) = cell.try_borrow_mut() {
                            if let Some(gs) = b.as_mut() {
                                reload_rows(gs, c);
                            }
                        }
                    });
                    InvalidateRect(hwnd, ptr::null(), 0);
                    return 0;
                }
                IDC_BTN_PORTAL => {
                    let mut url = c.storage.get_config().portal_url.trim().to_string();
                    if url.is_empty() {
                        show_sketch_dialog(
                            hwnd,
                            "未配置认证网址",
                            "请先在「账号与设置」填写校园网认证网址（例如 http://...），保存后再打开登录页。",
                            DlgTone::Info,
                            "知道了",
                            None,
                        );
                        return 0;
                    }
                    if !url.starts_with("http://") && !url.starts_with("https://") {
                        url = format!("http://{}", url);
                    }
                    let url_w = ffi::to_wide(&url);
                    let op = ffi::to_wide("open");
                    ShellExecuteW(hwnd, op.as_ptr(), url_w.as_ptr(), ptr::null(), ptr::null(), SW_SHOW);
                    return 0;
                }
                IDC_BTN_LOGOUT => {
                    if show_sketch_dialog(
                        hwnd,
                        "注销当前会话",
                        "确定要注销当前校园网在线会话吗？\n注销后将暂时暂停自动重连，可随时点击「立即重连」恢复。",
                        DlgTone::Danger,
                        "确认注销",
                        Some("取消"),
                    ) {
                        c.monitor.trigger_logout();
                    }
                    return 0;
                }
                IDC_BTN_EXIT => {
                    let th = *c.hwnd.lock().unwrap();
                    if !th.is_null() {
                        PostMessageW(th, WM_APP_QUIT, 0, 0);
                    }
                    return 0;
                }
                IDC_BTN_EXPORT => {
                    export_csv_dialog(hwnd, c);
                    return 0;
                }
                IDC_BTN_OPENDIR => {
                    let dir = ffi::to_wide(&c.storage.data_dir.to_string_lossy());
                    let op = ffi::to_wide("open");
                    ShellExecuteW(hwnd, op.as_ptr(), dir.as_ptr(), ptr::null(), ptr::null(), SW_SHOW);
                    return 0;
                }
                IDC_BTN_CLEAR => {
                    if show_sketch_dialog(
                        hwnd,
                        "清空运行记录",
                        "确定要清空所有断网、重连与唤醒记录吗？\n（不会影响已保存的账号密码与设置）",
                        DlgTone::Danger,
                        "确认清空",
                        Some("取消"),
                    ) {
                        c.storage.clear_history();
                        GUI_STATE.with(|cell| {
                            if let Ok(mut b) = cell.try_borrow_mut() {
                                if let Some(gs) = b.as_mut() {
                                    gs.hist_scroll = 0;
                                    reload_rows(gs, c);
                                }
                            }
                        });
                        InvalidateRect(hwnd, ptr::null(), 0);
                    }
                    return 0;
                }
                IDC_BTN_DETECT_ISP => {
                    let args = GUI_STATE.with(|cell| {
                        cell.try_borrow()
                            .ok()
                            .and_then(|b| b.as_ref().map(|gs| (get_text(gs.ed_portal), get_text(gs.ed_acid))))
                    });
                    if let Some((pu, ac)) = args {
                        if pu.trim().is_empty() {
                            show_sketch_dialog(
                                hwnd,
                                "未填写认证网址",
                                "请先填写校园网认证网址（例如 http://...），再点击「自动探测」读取运营商选项。",
                                DlgTone::Info,
                                "知道了",
                                None,
                            );
                        } else {
                            GUI_STATE.with(|cell| {
                                if let Ok(mut b) = cell.try_borrow_mut() {
                                    if let Some(gs) = b.as_mut() {
                                        gs.settings.save_msg = "正在探测门户运营商...".into();
                                    }
                                }
                            });
                            InvalidateRect(hwnd, ptr::null(), 0);
                            spawn_isp_detect(hwnd, c, pu, ac, true);
                        }
                    }
                    return 0;
                }
                IDC_BTN_ADD_IGNORE => {
                    let st = c.monitor.wlan.query_status();
                    if !st.connected || st.ssid.is_empty() {
                        show_sketch_dialog(
                            hwnd,
                            "未连接 Wi-Fi",
                            "当前没有已连接的 Wi-Fi，无法添加到忽略列表。",
                            DlgTone::Info,
                            "知道了",
                            None,
                        );
                    } else {
                        GUI_STATE.with(|cell| {
                            if let Ok(mut b) = cell.try_borrow_mut() {
                                if let Some(gs) = b.as_mut() {
                                    let cur = get_text(gs.ed_ignore_wifi);
                                    let mut items: Vec<String> = cur
                                        .replace('，', ",")
                                        .split(',')
                                        .map(|x| x.trim().to_string())
                                        .filter(|x| !x.is_empty())
                                        .collect();
                                    if !items.contains(&st.ssid) {
                                        items.push(st.ssid);
                                        set_text(gs.ed_ignore_wifi, &items.join(", "));
                                    }
                                }
                            }
                        });
                    }
                    return 0;
                }
                _ => {}
            }

            GUI_STATE.with(|cell| {
                let Ok(mut b) = cell.try_borrow_mut() else { return };
                let Some(gs) = b.as_mut() else { return };
                match id {
                    IDC_BTN_ALL_HIST => {
                        gs.active_tab = 2;
                        set_tab_visibility(gs);
                        reload_rows(gs, c);
                    }
                    IDC_CB_ISP if code == CBN_SELCHANGE => {
                        let idx = SendMessageW(gs.cb_isp, CB_GETCURSEL, 0, 0) as usize;
                        let custom = gs.isp_items.get(idx).map(|x| x.1 == "__custom__").unwrap_or(false);
                        EnableWindow(gs.ed_custom_dom, if custom { 1 } else { 0 });
                    }
                    IDC_BTN_TOGGLE_PW => {
                        gs.settings.pw_shown = !gs.settings.pw_shown;
                        SendMessageW(gs.ed_pw, EM_SETPASSWORDCHAR, if gs.settings.pw_shown { 0 } else { '•' as usize }, 0);
                        set_text(gs.btn_toggle_pw, if gs.settings.pw_shown { "隐藏" } else { "显示" });
                        InvalidateRect(gs.ed_pw, ptr::null(), 1);
                    }
                    IDC_BTN_SCAN_WIFI => populate_wifi_dropdown(gs, c),
                    IDC_BTN_SAVE => save_settings(gs, c),
                    IDC_BTN_REFRESH => reload_rows(gs, c),
                    _ => return,
                }
            });
            if id == IDC_BTN_SAVE {
                c.monitor.notify_config_changed();
            }
            InvalidateRect(hwnd, ptr::null(), 0);
            return 0;
        }
        WM_APP_ISP_DETECTED => {
            let item = PENDING_ISP.get().and_then(|m| m.lock().ok().and_then(|mut g| g.take()));
            if let Some((manual, disc)) = item {
                GUI_STATE.with(|cell| {
                    if let Ok(mut b) = cell.try_borrow_mut() {
                        if let Some(gs) = b.as_mut() {
                            let cur_idx = SendMessageW(gs.cb_isp, CB_GETCURSEL, 0, 0) as usize;
                            let cur_val = gs.isp_items.get(cur_idx).map(|x| x.1.clone()).unwrap_or_default();
                            let cur_custom = get_text(gs.ed_custom_dom).trim().to_string();
                            let cur_effective = if cur_val == "__custom__" {
                                cur_custom
                            } else {
                                cur_val.clone()
                            };
                            let desired: Option<String> = if !disc.active_domain.is_empty()
                                && (manual || cur_effective.is_empty())
                            {
                                Some(disc.active_domain.clone())
                            } else if cur_val == "__custom__" && !cur_effective.is_empty() {
                                if disc.options.iter().any(|(_, v)| v == &normalize_domain_suffix(&cur_effective)) {
                                    Some(normalize_domain_suffix(&cur_effective))
                                } else {
                                    Some("__custom__".into())
                                }
                            } else if !cur_val.is_empty() {
                                Some(cur_val)
                            } else {
                                None
                            };
                            if !disc.options.is_empty() || !disc.active_domain.is_empty() {
                                rebuild_isp_dropdown(gs, &disc.options, desired.as_deref());
                            }
                            if gs.settings.auto_acid && !disc.ac_id.is_empty()
                                && (manual || get_text(gs.ed_acid).trim().is_empty())
                            {
                                set_text(gs.ed_acid, &disc.ac_id);
                            }
                            if manual {
                                gs.settings.save_msg = if !disc.options.is_empty() && !disc.active_domain.is_empty() {
                                    format!("已探测 {} 个运营商（在线：{}）", disc.options.len(), disc.active_domain)
                                } else if !disc.options.is_empty() {
                                    format!("已探测到 {} 个运营商，请选择", disc.options.len())
                                } else if !disc.active_domain.is_empty() {
                                    format!("已识别在线运营商：{}", disc.active_domain)
                                } else {
                                    "未探测到运营商，请检查认证网址".into()
                                };
                            } else if !disc.active_domain.is_empty() && cur_effective.is_empty() {
                                gs.settings.save_msg = format!("已自动识别运营商：{}", disc.active_domain);
                            }
                        }
                    }
                });
                InvalidateRect(hwnd, ptr::null(), 0);
            }
            return 0;
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            if !c.first_hide_notice.swap(true, std::sync::atomic::Ordering::AcqRel) {
                tray::post_balloon(c, APP_NAME, "已最小化到系统托盘，零界面开销在后台持续守护。", false);
            }
            return 0;
        }
        WM_DESTROY => {
            GUI_STATE.with(|cell| {
                if let Some(gs) = cell.borrow_mut().take() {
                    for f in [
                        gs.font_norm,
                        gs.font_small,
                        gs.font_bold,
                        gs.font_title,
                        gs.font_card_title,
                        gs.font_stat,
                    ] {
                        if !f.is_null() {
                            DeleteObject(f);
                        }
                    }
                    DeleteObject(gs.paper_brush);
                    DeleteObject(gs.input_brush);
                    DeleteObject(gs.disabled_brush);
                    BTN_FONTS.with(|f| f.set((0, 0)));
                    // _gdip drops automatically here, shutting down GDI+ for zero idle RAM!
                }
            });
            tray::trim_working_set();
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn show_or_focus(c: &AppContext, tab_idx: usize) {
    unsafe {
        let existing = GUI_STATE.with(|cell| cell.borrow().as_ref().map(|g| g.hwnd));
        if let Some(hw) = existing {
            if IsWindow(hw) != 0 {
                GUI_STATE.with(|cell| {
                    if let Some(gs) = cell.borrow_mut().as_mut() {
                        gs.active_tab = tab_idx.min(2);
                        set_tab_visibility(gs);
                        reload_rows(gs, c);
                        InvalidateRect(hw, ptr::null(), 0);
                    }
                });
                ShowWindow(hw, SW_RESTORE);
                SetForegroundWindow(hw);
                return;
            }
        }

        let gdip_sess = GdipSession::start();
        let hinst = GetModuleHandleW(ptr::null());
        let cls = ffi::to_wide("CampusReconnect_NotebookGUI");

        CLS_INIT.call_once(|| {
            let hicon = LoadImageW(hinst, 1 as *const u16, 1, 0, 0, 0x0040);
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: 0,
                lpfnWndProc: Some(gui_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: hicon,
                hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW as *const u16),
                hbrBackground: ptr::null_mut(),
                lpszMenuName: ptr::null(),
                lpszClassName: cls.as_ptr(),
                hIconSm: hicon,
            };
            RegisterClassExW(&wc);
        });

        let dpi = {
            let d = GetDpiForSystem() as i32;
            if d >= 96 { d } else { 96 }
        };
        BTN_DPI.with(|d| d.set(dpi));
        let win_w = s(dpi, 864);
        let win_h = s(dpi, 650);
        let sx = ffi::GetSystemMetrics(0);
        let sy = ffi::GetSystemMetrics(1);
        let wx = ((sx - win_w) / 2).max(16);
        let wy = ((sy - win_h) / 2).max(16);

        // Frameless popup window — removes the OS title bar row completely!
        let title = ffi::to_wide(APP_NAME);
        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU | WS_CLIPCHILDREN | WS_VISIBLE,
            wx,
            wy,
            win_w,
            win_h,
            ptr::null_mut(),
            ptr::null_mut(),
            hinst,
            ptr::null_mut(),
        );
        if hwnd.is_null() {
            return;
        }

        // Smooth native rounded corners on Windows 11 (and hide default gray border)
        let corner_pref: u32 = 2; // DWMWCP_ROUND
        let dwm_rc = DwmSetWindowAttribute(hwnd, 33, &corner_pref as *const _ as *const _, 4);
        let no_border: u32 = 0xFFFFFFFE; // DWMWA_COLOR_NONE
        let _ = DwmSetWindowAttribute(hwnd, 34, &no_border as *const _ as *const _, 4);
        if dwm_rc != 0 {
            let r = s(dpi, 20);
            let rgn = ffi::CreateRoundRectRgn(0, 0, win_w + 1, win_h + 1, r, r);
            if !rgn.is_null() {
                SetWindowRgn(hwnd, rgn, 1);
            }
        }

        let mut rc = RECT::default();
        GetClientRect(hwnd, &mut rc);
        let cw = rc.right - rc.left;
        let ch = rc.bottom - rc.top;
        let mx = s(dpi, 26);
        let pw = cw - mx * 2;

        let font_norm = create_font(dpi, 9, false);
        let font_small = create_font(dpi, 8, false);
        let font_bold = create_font(dpi, 9, true);
        BTN_FONTS.with(|f| f.set((font_norm as usize, font_bold as usize)));
        let font_title = create_font(dpi, 13, true);
        let font_card_title = create_font(dpi, 12, true);
        let font_stat = create_font(dpi, 15, true);

        let paper_brush = CreateSolidBrush(GDI_PAPER_BG);
        let input_brush = CreateSolidBrush(GDI_INPUT_BG);
        let disabled_brush = CreateSolidBrush(GDI_DISABLED_BG);

        // Tab 0 buttons
        let hy = s(dpi, 92);
        let bx = mx + pw - s(dpi, 362);
        let by = hy + s(dpi, 26);
        let b_rec = mk_ctrl("BUTTON", "立即重连", BS_OWNERDRAW | WS_TABSTOP, bx, by, s(dpi, 90), s(dpi, 34), hwnd, IDC_BTN_RECONNECT, font_bold, hinst);
        let b_pause = mk_ctrl("BUTTON", "暂停守护", BS_OWNERDRAW | WS_TABSTOP, bx + s(dpi, 98), by, s(dpi, 88), s(dpi, 34), hwnd, IDC_BTN_PAUSE, font_norm, hinst);
        let b_portal = mk_ctrl("BUTTON", "登录页", BS_OWNERDRAW | WS_TABSTOP, bx + s(dpi, 194), by, s(dpi, 76), s(dpi, 34), hwnd, IDC_BTN_PORTAL, font_norm, hinst);
        let b_logout = mk_ctrl("BUTTON", "注销", BS_OWNERDRAW | WS_TABSTOP, bx + s(dpi, 278), by, s(dpi, 64), s(dpi, 34), hwnd, IDC_BTN_LOGOUT, font_norm, hinst);
        let ry = hy + s(dpi, 158) + s(dpi, 16) + s(dpi, 78) + s(dpi, 16);
        let b_all = mk_ctrl("BUTTON", "查看全部 →", BS_OWNERDRAW | WS_TABSTOP, mx + pw - s(dpi, 118), ry + s(dpi, 10), s(dpi, 100), s(dpi, 28), hwnd, IDC_BTN_ALL_HIST, font_small, hinst);
        let b_exit = mk_ctrl("BUTTON", "完全退出", BS_OWNERDRAW | WS_TABSTOP, mx + pw - s(dpi, 88), ry + s(dpi, 232) + s(dpi, 8), s(dpi, 88), s(dpi, 28), hwnd, IDC_BTN_EXIT, font_norm, hinst);
        let btns_tab0 = vec![b_rec, b_pause, b_portal, b_logout, b_all, b_exit];

        // Tab 1 controls (borderless EDIT/COMBOBOX seated inside GDI+ rounded charcoal frames!)
        let c1y = s(dpi, 90);
        let c1h = s(dpi, 178);
        let half_w = pw / 2;
        let col2 = mx + half_w + s(dpi, 8);
        let ed_w = half_w - s(dpi, 116);
        let ed_h = s(dpi, 28);
        let mut input_frames = Vec::new();

        let (ed_portal, f0) = mk_edit(0, mx + s(dpi, 96), c1y + s(dpi, 47), ed_w, ed_h, hwnd, font_norm, hinst, dpi);
        let cb_isp_x = col2 + s(dpi, 80);
        let cb_isp_y = c1y + s(dpi, 47);
        let cb_isp_w = ed_w - s(dpi, 76);
        let cb_isp = mk_ctrl("COMBOBOX", "", CBS_DROPDOWNLIST | CBS_HASSTRINGS | WS_TABSTOP, cb_isp_x + s(dpi, 6), cb_isp_y + s(dpi, 4), cb_isp_w - s(dpi, 12), s(dpi, 180), hwnd, IDC_CB_ISP, font_norm, hinst);
        let f1 = InputBoxRect { x: cb_isp_x, y: cb_isp_y - s(dpi, 1), w: cb_isp_w, h: ed_h + s(dpi, 3), seed: 501 };
        let btn_detect_isp = mk_ctrl("BUTTON", "自动探测", BS_OWNERDRAW | WS_TABSTOP, cb_isp_x + ed_w - s(dpi, 70), cb_isp_y, s(dpi, 70), ed_h, hwnd, IDC_BTN_DETECT_ISP, font_small, hinst);

        let (ed_user, f2) = mk_edit(0, mx + s(dpi, 96), c1y + s(dpi, 81), ed_w, ed_h, hwnd, font_norm, hinst, dpi);
        let (ed_custom_dom, f3) = mk_edit(0, col2 + s(dpi, 80), c1y + s(dpi, 81), ed_w, ed_h, hwnd, font_norm, hinst, dpi);
        let (ed_pw, f4) = mk_edit(ES_PASSWORD, mx + s(dpi, 96), c1y + s(dpi, 115), ed_w - s(dpi, 58), ed_h, hwnd, font_norm, hinst, dpi);
        let btn_toggle_pw = mk_ctrl("BUTTON", "显示", BS_OWNERDRAW | WS_TABSTOP, mx + s(dpi, 96) + ed_w - s(dpi, 52), c1y + s(dpi, 115), s(dpi, 52), ed_h, hwnd, IDC_BTN_TOGGLE_PW, font_small, hinst);
        let (ed_acid, f5) = mk_edit(ES_NUMBER, col2 + s(dpi, 80), c1y + s(dpi, 115), s(dpi, 62), ed_h, hwnd, font_norm, hinst, dpi);

        // Card 2 Wi-Fi
        let c2y = c1y + c1h + s(dpi, 14);
        let c2h = s(dpi, 148);
        let wf_x = mx + s(dpi, 96);
        let wf_y = c2y + s(dpi, 72);
        let wf_w = pw - s(dpi, 224);
        let cb_primary_wifi = mk_ctrl("COMBOBOX", "", CBS_DROPDOWN | CBS_HASSTRINGS | WS_VSCROLL | WS_TABSTOP, wf_x + s(dpi, 6), wf_y + s(dpi, 4), wf_w - s(dpi, 12), s(dpi, 180), hwnd, 0, font_norm, hinst);
        let f6 = InputBoxRect { x: wf_x, y: wf_y - s(dpi, 1), w: wf_w, h: ed_h + s(dpi, 3), seed: 506 };
        let btn_scan = mk_ctrl("BUTTON", "扫描刷新", BS_OWNERDRAW | WS_TABSTOP, mx + pw - s(dpi, 114), wf_y, s(dpi, 94), ed_h, hwnd, IDC_BTN_SCAN_WIFI, font_small, hinst);
        let (ed_backup_wifi, f7) = mk_edit(0, mx + s(dpi, 96), c2y + s(dpi, 106), ed_w, ed_h, hwnd, font_norm, hinst, dpi);
        let (ed_ignore_wifi, f8) = mk_edit(0, col2 + s(dpi, 80), c2y + s(dpi, 106), ed_w - s(dpi, 76), ed_h, hwnd, font_norm, hinst, dpi);
        let btn_add_ign = mk_ctrl("BUTTON", "+ 当前", BS_OWNERDRAW | WS_TABSTOP, col2 + s(dpi, 80) + ed_w - s(dpi, 70), c2y + s(dpi, 106), s(dpi, 70), ed_h, hwnd, IDC_BTN_ADD_IGNORE, font_small, hinst);

        // Card 3 Daemon
        let c3y = c2y + c2h + s(dpi, 14);
        let c3h = s(dpi, 122);
        let (ed_interval, f9) = mk_edit(ES_NUMBER, mx + s(dpi, 108), c3y + s(dpi, 48), s(dpi, 72), ed_h, hwnd, font_norm, hinst, dpi);
        let (ed_wifi_wait, f10) = mk_edit(ES_NUMBER, mx + s(dpi, 300), c3y + s(dpi, 48), s(dpi, 72), ed_h, hwnd, font_norm, hinst, dpi);

        let sby = c3y + c3h + s(dpi, 16);
        let btn_save = mk_ctrl("BUTTON", "保存并立即生效", BS_OWNERDRAW | WS_TABSTOP, mx, sby, s(dpi, 150), s(dpi, 36), hwnd, IDC_BTN_SAVE, font_bold, hinst);

        input_frames.extend([f0, f1, f2, f3, f4, f5, f6, f7, f8, f9, f10]);
        let inputs_tab1 = vec![ed_portal, cb_isp, ed_user, ed_custom_dom, ed_pw, ed_acid, cb_primary_wifi, ed_backup_wifi, ed_ignore_wifi, ed_interval, ed_wifi_wait];
        let btns_tab1 = vec![btn_detect_isp, btn_toggle_pw, btn_scan, btn_add_ign, btn_save];

        // Tab 2 buttons (right-aligned above log card)
        let t2y = s(dpi, 88);
        let b_clr = mk_ctrl("BUTTON", "清空", BS_OWNERDRAW | WS_TABSTOP, mx + pw - s(dpi, 64), t2y, s(dpi, 64), s(dpi, 30), hwnd, IDC_BTN_CLEAR, font_small, hinst);
        let b_dir = mk_ctrl("BUTTON", "数据目录", BS_OWNERDRAW | WS_TABSTOP, mx + pw - s(dpi, 152), t2y, s(dpi, 80), s(dpi, 30), hwnd, IDC_BTN_OPENDIR, font_small, hinst);
        let b_exp = mk_ctrl("BUTTON", "导出 CSV", BS_OWNERDRAW | WS_TABSTOP, mx + pw - s(dpi, 240), t2y, s(dpi, 80), s(dpi, 30), hwnd, IDC_BTN_EXPORT, font_small, hinst);
        let b_ref = mk_ctrl("BUTTON", "刷新", BS_OWNERDRAW | WS_TABSTOP, mx + pw - s(dpi, 310), t2y, s(dpi, 62), s(dpi, 30), hwnd, IDC_BTN_REFRESH, font_small, hinst);
        let btns_tab2 = vec![b_ref, b_exp, b_dir, b_clr];

        let mut gs = GuiState {
            _gdip: gdip_sess,
            hwnd,
            dpi,
            cw,
            ch,
            active_tab: tab_idx.min(2),
            filter_idx: 0,
            hist_scroll: 0,
            hover_hit: None,
            tracking_mouse: false,
            font_norm,
            font_small,
            font_bold,
            font_title,
            font_card_title,
            font_stat,
            paper_brush,
            input_brush,
            disabled_brush,
            btns_tab0,
            btns_tab1,
            btns_tab2,
            inputs_tab1,
            input_frames,
            hits: Vec::new(),
            ed_portal,
            cb_isp,
            isp_items: ISP_OPTIONS.iter().map(|(l, v)| (l.to_string(), v.to_string())).collect(),
            ed_user,
            ed_custom_dom,
            ed_pw,
            btn_toggle_pw,
            ed_acid,
            cb_primary_wifi,
            ed_backup_wifi,
            ed_ignore_wifi,
            ed_interval,
            ed_wifi_wait,
            settings: SettingsState {
                auto_acid: true,
                remember: true,
                wifi_on: true,
                force_wifi: false,
                auto_rec: true,
                start_min: true,
                notify: true,
                autostart_on: false,
                pw_shown: false,
                save_msg: String::new(),
            },
            recent_rows: Vec::new(),
            hist_rows: Vec::new(),
        };

        load_config_to_ui(&mut gs, c);
        reload_rows(&mut gs, c);
        set_tab_visibility(&gs);
        let init_cfg = c.storage.get_config();

        GUI_STATE.with(|cell| {
            *cell.borrow_mut() = Some(gs);
        });
        InvalidateRect(hwnd, ptr::null(), 0);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);
        if !init_cfg.portal_url.trim().is_empty() {
            spawn_isp_detect(hwnd, c, init_cfg.portal_url, init_cfg.ac_id, false);
        }
    }
}

pub fn refresh_if_open(c: &AppContext) {
    let hw = GUI_STATE.with(|cell| {
        if let Ok(mut b) = cell.try_borrow_mut() {
            if let Some(gs) = b.as_mut() {
                unsafe {
                    if IsWindow(gs.hwnd) != 0 {
                        reload_rows(gs, c);
                        return Some(gs.hwnd);
                    }
                }
            }
        }
        None
    });
    if let Some(h) = hw {
        unsafe { InvalidateRect(h, ptr::null(), 0) };
    }
}

pub fn destroy_if_open() {
    GUI_STATE.with(|cell| {
        let hw = cell.borrow().as_ref().map(|g| g.hwnd);
        if let Some(h) = hw {
            unsafe {
                if IsWindow(h) != 0 {
                    DestroyWindow(h);
                }
            }
        }
    });
}
