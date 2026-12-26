#![allow(non_snake_case, non_camel_case_types, dead_code, clippy::upper_case_acronyms)]

use std::ffi::c_void;

pub type BOOL = i32;
pub type BYTE = u8;
pub type WORD = u16;
pub type DWORD = u32;
pub type LONG = i32;
pub type ULONG = u32;
pub type UINT = u32;
pub type ATOM = u16;
pub type WCHAR = u16;
pub type LPCWSTR = *const u16;
pub type LPWSTR = *mut u16;
pub type HANDLE = *mut c_void;
pub type HWND = *mut c_void;
pub type HINSTANCE = *mut c_void;
pub type HICON = *mut c_void;
pub type HCURSOR = *mut c_void;
pub type HBRUSH = *mut c_void;
pub type HMENU = *mut c_void;
pub type HFONT = *mut c_void;
pub type HDC = *mut c_void;
pub type HBITMAP = *mut c_void;
pub type HKEY = *mut c_void;
pub type HINTERNET = *mut c_void;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;

pub type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;
pub type WLAN_NOTIFICATION_CALLBACK =
    Option<unsafe extern "system" fn(*mut WLAN_NOTIFICATION_DATA, *mut c_void)>;
pub type PIPINTERFACE_CHANGE_CALLBACK =
    Option<unsafe extern "system" fn(*mut c_void, *mut c_void, u32)>;
pub type PUNICAST_IPADDRESS_CHANGE_CALLBACK =
    Option<unsafe extern "system" fn(*mut c_void, *mut c_void, u32)>;

// Window messages
pub const WM_NULL: UINT = 0x0000;
pub const WM_CREATE: UINT = 0x0001;
pub const WM_DESTROY: UINT = 0x0002;
pub const WM_SIZE: UINT = 0x0005;
pub const WM_PAINT: UINT = 0x000F;
pub const WM_ERASEBKGND: UINT = 0x0014;
pub const WM_SETCURSOR: UINT = 0x0020;
pub const WM_SETFONT: UINT = 0x0030;
pub const WM_DRAWITEM: UINT = 0x002B;
pub const WM_CLOSE: UINT = 0x0010;
pub const WM_NCHITTEST: UINT = 0x0084;
pub const WM_QUERYENDSESSION: UINT = 0x0011;
pub const WM_ENDSESSION: UINT = 0x0016;
pub const WM_NOTIFY: UINT = 0x004E;
pub const WM_KEYDOWN: UINT = 0x0100;
pub const VK_RETURN: WPARAM = 0x0D;
pub const VK_ESCAPE: WPARAM = 0x1B;
pub const WM_COMMAND: UINT = 0x0111;
pub const WM_CTLCOLOREDIT: UINT = 0x0133;
pub const WM_CTLCOLORLISTBOX: UINT = 0x0134;
pub const WM_CTLCOLORSTATIC: UINT = 0x0138;
pub const WM_CTLCOLORBTN: UINT = 0x0135;
pub const WM_MOUSEMOVE: UINT = 0x0200;
pub const WM_LBUTTONDOWN: UINT = 0x0201;
pub const WM_MOUSEWHEEL: UINT = 0x020A;
pub const WM_MOUSELEAVE: UINT = 0x02A3;
pub const WM_POWERBROADCAST: UINT = 0x0218;
pub const WM_WTSSESSION_CHANGE: UINT = 0x02B1;
pub const WM_USER: UINT = 0x0400;
pub const WM_LBUTTONUP: UINT = 0x0202;
pub const WM_LBUTTONDBLCLK: UINT = 0x0203;
pub const WM_RBUTTONUP: UINT = 0x0205;

// Power / Session
pub const PBT_APMSUSPEND: WPARAM = 0x0004;
pub const PBT_APMRESUMESUSPEND: WPARAM = 0x0007;
pub const PBT_APMRESUMEAUTOMATIC: WPARAM = 0x0012;
pub const WTS_SESSION_LOGON: WPARAM = 0x5;
pub const WTS_SESSION_UNLOCK: WPARAM = 0x8;
pub const NOTIFY_FOR_THIS_SESSION: DWORD = 0;

// Window styles
pub const WS_OVERLAPPED: DWORD = 0x00000000;
pub const WS_POPUP: DWORD = 0x80000000;
pub const WS_CHILD: DWORD = 0x40000000;
pub const WS_VISIBLE: DWORD = 0x10000000;
pub const WS_CLIPCHILDREN: DWORD = 0x02000000;
pub const WS_BORDER: DWORD = 0x00800000;
pub const WS_CAPTION: DWORD = 0x00C00000;
pub const WS_SYSMENU: DWORD = 0x00080000;
pub const WS_MINIMIZEBOX: DWORD = 0x00020000;
pub const WS_MAXIMIZEBOX: DWORD = 0x00010000;
pub const WS_THICKFRAME: DWORD = 0x00040000;
pub const WS_TABSTOP: DWORD = 0x00010000;
pub const WS_VSCROLL: DWORD = 0x00200000;
pub const WS_GROUP: DWORD = 0x00020000;
pub const WS_EX_CLIENTEDGE: DWORD = 0x00000200;
pub const WS_OVERLAPPEDWINDOW: DWORD =
    WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;

// Controls styles & messages
pub const BS_PUSHBUTTON: DWORD = 0x00000000;
pub const BS_DEFPUSHBUTTON: DWORD = 0x00000001;
pub const BS_AUTOCHECKBOX: DWORD = 0x00000003;
pub const BS_GROUPBOX: DWORD = 0x00000007;
pub const BS_OWNERDRAW: DWORD = 0x0000000B;
pub const ODS_SELECTED: UINT = 0x0001;
pub const DT_LEFT: UINT = 0x0000;
pub const DT_CENTER: UINT = 0x0001;
pub const DT_RIGHT: UINT = 0x0002;
pub const DT_VCENTER: UINT = 0x0004;
pub const DT_WORDBREAK: UINT = 0x0010;
pub const DT_SINGLELINE: UINT = 0x0020;
pub const DT_END_ELLIPSIS: UINT = 0x8000;
pub const DT_NOPREFIX: UINT = 0x0800;
pub const IDC_HAND: usize = 32649;
pub const SRCCOPY: DWORD = 0x00CC0020;
pub const TME_LEAVE: DWORD = 0x00000002;
pub const EM_SETMARGINS: UINT = 0x00D3;
pub const EC_LEFTMARGIN: WPARAM = 1;
pub const EC_RIGHTMARGIN: WPARAM = 2;
pub const BM_GETCHECK: UINT = 0x00F0;
pub const BM_SETCHECK: UINT = 0x00F1;
pub const BST_CHECKED: WPARAM = 1;
pub const BST_UNCHECKED: WPARAM = 0;

pub const ES_LEFT: DWORD = 0x0000;
pub const ES_AUTOHSCROLL: DWORD = 0x0080;
pub const ES_PASSWORD: DWORD = 0x0020;
pub const ES_NUMBER: DWORD = 0x2000;
pub const EM_SETPASSWORDCHAR: UINT = 0x00CC;

pub const CBS_DROPDOWN: DWORD = 0x0002;
pub const CBS_DROPDOWNLIST: DWORD = 0x0003;
pub const CBS_HASSTRINGS: DWORD = 0x0200;
pub const CB_ADDSTRING: UINT = 0x0143;
pub const CB_RESETCONTENT: UINT = 0x014B;
pub const CB_SETCURSEL: UINT = 0x014E;
pub const CB_GETCURSEL: UINT = 0x0147;
pub const CBN_SELCHANGE: u16 = 1;

pub const SS_LEFT: DWORD = 0x0000;
pub const SS_NOTIFY: DWORD = 0x0100;

pub const TCM_FIRST: UINT = 0x1300;
pub const TCM_GETCURSEL: UINT = TCM_FIRST + 11;
pub const TCM_SETCURSEL: UINT = TCM_FIRST + 12;
pub const TCM_INSERTITEMW: UINT = TCM_FIRST + 62;
pub const TCN_SELCHANGE: u32 = 0u32.wrapping_sub(551);
pub const TCIF_TEXT: UINT = 0x0001;

pub const LVS_REPORT: DWORD = 0x0001;
pub const LVS_SINGLESEL: DWORD = 0x0004;
pub const LVS_SHOWSELALWAYS: DWORD = 0x0008;
pub const LVS_EX_FULLROWSELECT: DWORD = 0x00000020;
pub const LVS_EX_GRIDLINES: DWORD = 0x00000001;
pub const LVS_EX_DOUBLEBUFFER: DWORD = 0x00010000;
pub const LVM_FIRST: UINT = 0x1000;
pub const LVM_DELETEALLITEMS: UINT = LVM_FIRST + 9;
pub const LVM_SETEXTENDEDLISTVIEWSTYLE: UINT = LVM_FIRST + 54;
pub const LVM_INSERTITEMW: UINT = LVM_FIRST + 77;
pub const LVM_INSERTCOLUMNW: UINT = LVM_FIRST + 97;
pub const LVM_SETITEMTEXTW: UINT = LVM_FIRST + 116;
pub const LVCF_TEXT: UINT = 0x0004;
pub const LVCF_WIDTH: UINT = 0x0002;
pub const LVIF_TEXT: UINT = 0x0001;

pub const ICC_LISTVIEW_CLASSES: DWORD = 0x00000001;
pub const ICC_TAB_CLASSES: DWORD = 0x00000008;
pub const ICC_STANDARD_CLASSES: DWORD = 0x00004000;

// Tray
pub const NIM_ADD: DWORD = 0;
pub const NIM_MODIFY: DWORD = 1;
pub const NIM_DELETE: DWORD = 2;
pub const NIF_MESSAGE: UINT = 0x01;
pub const NIF_ICON: UINT = 0x02;
pub const NIF_TIP: UINT = 0x04;
pub const NIF_INFO: UINT = 0x10;
pub const NIIF_INFO: DWORD = 0x01;
pub const NIIF_WARNING: DWORD = 0x02;
pub const NIIF_NOSOUND: DWORD = 0x10;

pub const MF_STRING: UINT = 0x0000;
pub const MF_SEPARATOR: UINT = 0x0800;
pub const MF_CHECKED: UINT = 0x0008;
pub const TPM_RIGHTBUTTON: UINT = 0x0002;
pub const TPM_BOTTOMALIGN: UINT = 0x0020;
pub const TPM_NONOTIFY: UINT = 0x0080;
pub const TPM_RETURNCMD: UINT = 0x0100;

pub const SW_SHOW: i32 = 5;
pub const SW_HIDE: i32 = 0;
pub const SW_MINIMIZE: i32 = 6;
pub const SW_RESTORE: i32 = 9;
pub const HTCAPTION: LRESULT = 2;
pub const HTCLIENT: LRESULT = 1;
pub const SWP_NOZORDER: UINT = 0x0004;
pub const SWP_NOMOVE: UINT = 0x0002;
pub const SWP_NOSIZE: UINT = 0x0001;
pub const SWP_NOACTIVATE: UINT = 0x0010;
pub const CW_USEDEFAULT: i32 = -2147483648i32;

pub const MB_OK: UINT = 0x00;
pub const MB_YESNO: UINT = 0x04;
pub const MB_ICONINFORMATION: UINT = 0x40;
pub const MB_ICONWARNING: UINT = 0x30;
pub const MB_ICONERROR: UINT = 0x10;
pub const IDYES: i32 = 6;

pub const COLOR_WINDOW: usize = 5;
pub const COLOR_BTNFACE: usize = 15;
pub const TRANSPARENT: i32 = 1;
pub const BI_RGB: DWORD = 0;
pub const DIB_RGB_COLORS: UINT = 0;
pub const IDC_ARROW: usize = 32512;
pub const FW_NORMAL: i32 = 400;
pub const FW_BOLD: i32 = 700;
pub const DEFAULT_CHARSET: DWORD = 1;
pub const CLEARTYPE_QUALITY: DWORD = 5;

pub const ERROR_ALREADY_EXISTS: DWORD = 183;
pub const EVENT_MODIFY_STATE: DWORD = 0x0002;
pub const WAIT_OBJECT_0: DWORD = 0;
pub const INFINITE: DWORD = 0xFFFFFFFF;
pub const MOVEFILE_REPLACE_EXISTING: DWORD = 0x1;
pub const CRYPTPROTECT_UI_FORBIDDEN: DWORD = 0x1;

// Registry
pub const HKEY_CURRENT_USER: HKEY = 0x80000001usize as HKEY;
pub const KEY_READ: DWORD = 0x20019;
pub const KEY_SET_VALUE: DWORD = 0x0002;
pub const REG_SZ: DWORD = 1;

// WinHTTP
pub const WINHTTP_ACCESS_TYPE_NO_PROXY: DWORD = 1;
pub const WINHTTP_OPTION_DISABLE_FEATURE: DWORD = 63;
pub const WINHTTP_DISABLE_REDIRECTS: DWORD = 0x00000002;
pub const WINHTTP_OPTION_ENABLE_FEATURE: DWORD = 79;
pub const WINHTTP_FLAG_REFRESH: DWORD = 0x00000100;
pub const WINHTTP_FLAG_SECURE: DWORD = 0x00800000;
pub const WINHTTP_QUERY_STATUS_CODE: DWORD = 19;
pub const WINHTTP_QUERY_LOCATION: DWORD = 33;
pub const WINHTTP_QUERY_FLAG_NUMBER: DWORD = 0x20000000;

// WLAN
pub const WLAN_INTF_OPCODE_RADIO_STATE: u32 = 4;
pub const WLAN_INTF_OPCODE_CURRENT_CONNECTION: u32 = 7;
pub const WLAN_INTERFACE_STATE_CONNECTED: u32 = 1;
pub const WLAN_CONNECTION_MODE_PROFILE: u32 = 0;
pub const DOT11_BSS_TYPE_INFRASTRUCTURE: u32 = 1;
pub const DOT11_RADIO_STATE_ON: u32 = 1;
pub const DOT11_RADIO_STATE_OFF: u32 = 2;
pub const WLAN_MAX_PHY_INDEX: usize = 64;
pub const WLAN_NOTIFICATION_SOURCE_ACM: u32 = 0x00000008;
pub const WLAN_NOTIFICATION_SOURCE_MSM: u32 = 0x00000010;
pub const WLAN_NOTIFICATION_SOURCE_NONE: u32 = 0;
pub const WLAN_ACM_SCAN_COMPLETE: u32 = 7;
pub const WLAN_ACM_CONNECTION_START: u32 = 9;
pub const WLAN_ACM_CONNECTION_COMPLETE: u32 = 10;
pub const WLAN_ACM_DISCONNECTED: u32 = 21;
pub const WLAN_ACM_INTERFACE_ARRIVAL: u32 = 13;
pub const WLAN_ACM_INTERFACE_REMOVAL: u32 = 14;
pub const WLAN_ACM_NETWORK_AVAILABLE: u32 = 19;
pub const WLAN_MSM_RADIO_STATE_CHANGE: u32 = 7;

// OpenFileName
pub const OFN_OVERWRITEPROMPT: DWORD = 0x00000002;
pub const OFN_PATHMUSTEXIST: DWORD = 0x00000800;
pub const OFN_NOCHANGEDIR: DWORD = 0x00000008;

// Socket
pub const AF_INET: u16 = 2;
pub const SOCK_DGRAM: i32 = 2;
pub const IPPROTO_UDP: i32 = 17;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct GUID {
    pub Data1: DWORD,
    pub Data2: WORD,
    pub Data3: WORD,
    pub Data4: [BYTE; 8],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct POINT {
    pub x: LONG,
    pub y: LONG,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RECT {
    pub left: LONG,
    pub top: LONG,
    pub right: LONG,
    pub bottom: LONG,
}

#[repr(C)]
pub struct PAINTSTRUCT {
    pub hdc: HDC,
    pub fErase: BOOL,
    pub rcPaint: RECT,
    pub fRestore: BOOL,
    pub fIncUpdate: BOOL,
    pub rgbReserved: [BYTE; 32],
}

#[repr(C)]
pub struct DRAWITEMSTRUCT {
    pub CtlType: UINT,
    pub CtlID: UINT,
    pub itemID: UINT,
    pub itemAction: UINT,
    pub itemState: UINT,
    pub hwndItem: HWND,
    pub hDC: HDC,
    pub rcItem: RECT,
    pub itemData: usize,
}

#[repr(C)]
pub struct TRACKMOUSEEVENT {
    pub cbSize: DWORD,
    pub dwFlags: DWORD,
    pub hwndTrack: HWND,
    pub dwHoverTime: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: UINT,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: DWORD,
    pub pt: POINT,
}

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cbSize: UINT,
    pub style: UINT,
    pub lpfnWndProc: WNDPROC,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: LPCWSTR,
    pub lpszClassName: LPCWSTR,
    pub hIconSm: HICON,
}

#[repr(C)]
pub struct NOTIFYICONDATAW {
    pub cbSize: DWORD,
    pub hWnd: HWND,
    pub uID: UINT,
    pub uFlags: UINT,
    pub uCallbackMessage: UINT,
    pub hIcon: HICON,
    pub szTip: [WCHAR; 128],
    pub dwState: DWORD,
    pub dwStateMask: DWORD,
    pub szInfo: [WCHAR; 256],
    pub uVersion: UINT,
    pub szInfoTitle: [WCHAR; 64],
    pub dwInfoFlags: DWORD,
    pub guidItem: GUID,
    pub hBalloonIcon: HICON,
}

#[repr(C)]
#[derive(Default)]
pub struct BITMAPINFOHEADER {
    pub biSize: DWORD,
    pub biWidth: LONG,
    pub biHeight: LONG,
    pub biPlanes: WORD,
    pub biBitCount: WORD,
    pub biCompression: DWORD,
    pub biSizeImage: DWORD,
    pub biXPelsPerMeter: LONG,
    pub biYPelsPerMeter: LONG,
    pub biClrUsed: DWORD,
    pub biClrImportant: DWORD,
}

#[repr(C)]
#[derive(Default)]
pub struct BITMAPINFO {
    pub bmiHeader: BITMAPINFOHEADER,
    pub bmiColors: [DWORD; 3],
}

#[repr(C)]
pub struct ICONINFO {
    pub fIcon: BOOL,
    pub xHotspot: DWORD,
    pub yHotspot: DWORD,
    pub hbmMask: HBITMAP,
    pub hbmColor: HBITMAP,
}

#[repr(C)]
pub struct DATA_BLOB {
    pub cbData: DWORD,
    pub pbData: *mut BYTE,
}

#[repr(C)]
#[derive(Default)]
pub struct SYSTEMTIME {
    pub wYear: WORD,
    pub wMonth: WORD,
    pub wDayOfWeek: WORD,
    pub wDay: WORD,
    pub wHour: WORD,
    pub wMinute: WORD,
    pub wSecond: WORD,
    pub wMilliseconds: WORD,
}

#[repr(C)]
pub struct INITCOMMONCONTROLSEX {
    pub dwSize: DWORD,
    pub dwICC: DWORD,
}

#[repr(C)]
pub struct NMHDR {
    pub hwndFrom: HWND,
    pub idFrom: usize,
    pub code: u32,
}

#[repr(C)]
pub struct TCITEMW {
    pub mask: UINT,
    pub dwState: DWORD,
    pub dwStateMask: DWORD,
    pub pszText: LPWSTR,
    pub cchTextMax: i32,
    pub iImage: i32,
    pub lParam: LPARAM,
}

#[repr(C)]
pub struct LVCOLUMNW {
    pub mask: UINT,
    pub fmt: i32,
    pub cx: i32,
    pub pszText: LPWSTR,
    pub cchTextMax: i32,
    pub iSubItem: i32,
    pub iImage: i32,
    pub iOrder: i32,
    pub cxMin: i32,
    pub cxDefault: i32,
    pub cxIdeal: i32,
}

#[repr(C)]
pub struct LVITEMW {
    pub mask: UINT,
    pub iItem: i32,
    pub iSubItem: i32,
    pub state: UINT,
    pub stateMask: UINT,
    pub pszText: LPWSTR,
    pub cchTextMax: i32,
    pub iImage: i32,
    pub lParam: LPARAM,
    pub iIndent: i32,
    pub iGroupId: i32,
    pub cColumns: UINT,
    pub puColumns: *mut UINT,
    pub piColFmt: *mut i32,
    pub iGroup: i32,
}

#[repr(C)]
pub struct OPENFILENAMEW {
    pub lStructSize: DWORD,
    pub hwndOwner: HWND,
    pub hInstance: HINSTANCE,
    pub lpstrFilter: LPCWSTR,
    pub lpstrCustomFilter: LPWSTR,
    pub nMaxCustFilter: DWORD,
    pub nFilterIndex: DWORD,
    pub lpstrFile: LPWSTR,
    pub nMaxFile: DWORD,
    pub lpstrFileTitle: LPWSTR,
    pub nMaxFileTitle: DWORD,
    pub lpstrInitialDir: LPCWSTR,
    pub lpstrTitle: LPCWSTR,
    pub Flags: DWORD,
    pub nFileOffset: WORD,
    pub nFileExtension: WORD,
    pub lpstrDefExt: LPCWSTR,
    pub lCustData: LPARAM,
    pub lpfnHook: *mut c_void,
    pub lpTemplateName: LPCWSTR,
    pub pvReserved: *mut c_void,
    pub dwReserved: DWORD,
    pub FlagsEx: DWORD,
}

// WLAN structs
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DOT11_SSID {
    pub uSSIDLength: ULONG,
    pub ucSSID: [u8; 32],
}

#[repr(C)]
pub struct WLAN_INTERFACE_INFO {
    pub InterfaceGuid: GUID,
    pub strInterfaceDescription: [WCHAR; 256],
    pub isState: u32,
}

#[repr(C)]
pub struct WLAN_INTERFACE_INFO_LIST {
    pub dwNumberOfItems: DWORD,
    pub dwIndex: DWORD,
    pub InterfaceInfo: [WLAN_INTERFACE_INFO; 1],
}

#[repr(C)]
pub struct WLAN_ASSOCIATION_ATTRIBUTES {
    pub dot11Ssid: DOT11_SSID,
    pub dot11BssType: u32,
    pub dot11Bssid: [u8; 6],
    pub dot11PhyType: u32,
    pub uDot11PhyIndex: ULONG,
    pub wlanSignalQuality: ULONG,
    pub ulRxRate: ULONG,
    pub ulTxRate: ULONG,
}

#[repr(C)]
pub struct WLAN_SECURITY_ATTRIBUTES {
    pub bSecurityEnabled: BOOL,
    pub bOneXEnabled: BOOL,
    pub dot11AuthAlgorithm: u32,
    pub dot11CipherAlgorithm: u32,
}

#[repr(C)]
pub struct WLAN_CONNECTION_ATTRIBUTES {
    pub isState: u32,
    pub wlanConnectionMode: u32,
    pub strProfileName: [WCHAR; 256],
    pub wlanAssociationAttributes: WLAN_ASSOCIATION_ATTRIBUTES,
    pub wlanSecurityAttributes: WLAN_SECURITY_ATTRIBUTES,
}

#[repr(C)]
pub struct WLAN_PROFILE_INFO {
    pub strProfileName: [WCHAR; 256],
    pub dwFlags: DWORD,
}

#[repr(C)]
pub struct WLAN_PROFILE_INFO_LIST {
    pub dwNumberOfItems: DWORD,
    pub dwIndex: DWORD,
    pub ProfileInfo: [WLAN_PROFILE_INFO; 1],
}

#[repr(C)]
pub struct WLAN_AVAILABLE_NETWORK {
    pub strProfileName: [WCHAR; 256],
    pub dot11Ssid: DOT11_SSID,
    pub dot11BssType: u32,
    pub uNumberOfBssids: ULONG,
    pub bNetworkConnectable: BOOL,
    pub wlanNotConnectableReason: u32,
    pub uNumberOfPhyTypes: ULONG,
    pub dot11PhyTypes: [u32; 8],
    pub bMorePhyTypes: BOOL,
    pub wlanSignalQuality: ULONG,
    pub bSecurityEnabled: BOOL,
    pub dot11DefaultAuthAlgorithm: u32,
    pub dot11DefaultCipherAlgorithm: u32,
    pub dwFlags: DWORD,
    pub dwReserved: DWORD,
}

#[repr(C)]
pub struct WLAN_AVAILABLE_NETWORK_LIST {
    pub dwNumberOfItems: DWORD,
    pub dwIndex: DWORD,
    pub Network: [WLAN_AVAILABLE_NETWORK; 1],
}

#[repr(C)]
pub struct WLAN_CONNECTION_PARAMETERS {
    pub wlanConnectionMode: u32,
    pub strProfile: LPCWSTR,
    pub pDot11Ssid: *const DOT11_SSID,
    pub pDesiredBssidList: *const c_void,
    pub dot11BssType: u32,
    pub dwFlags: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct WLAN_PHY_RADIO_STATE {
    pub dwPhyIndex: DWORD,
    pub dot11SoftwareRadioState: u32,
    pub dot11HardwareRadioState: u32,
}

#[repr(C)]
pub struct WLAN_RADIO_STATE {
    pub dwNumberOfPhys: DWORD,
    pub PhyRadioState: [WLAN_PHY_RADIO_STATE; WLAN_MAX_PHY_INDEX],
}

#[repr(C)]
pub struct WLAN_NOTIFICATION_DATA {
    pub NotificationSource: DWORD,
    pub NotificationCode: DWORD,
    pub InterfaceGuid: GUID,
    pub dwDataSize: DWORD,
    pub pData: *mut c_void,
}

// Sockets
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SOCKADDR_IN {
    pub sin_family: u16,
    pub sin_port: u16,
    pub sin_addr: [u8; 4],
    pub sin_zero: [u8; 8],
}

#[repr(C)]
pub struct WSADATA {
    pub wVersion: WORD,
    pub wHighVersion: WORD,
    pub iMaxSockets: u16,
    pub iMaxUdpDg: u16,
    pub lpVendorInfo: *mut u8,
    pub szDescription: [u8; 257],
    pub szSystemStatus: [u8; 129],
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(lpModuleName: LPCWSTR) -> HINSTANCE;
    pub fn GetCurrentProcess() -> HANDLE;
    pub fn CreateMutexW(lpMutexAttributes: *mut c_void, bInitialOwner: BOOL, lpName: LPCWSTR) -> HANDLE;
    pub fn CreateEventW(lpEventAttributes: *mut c_void, bManualReset: BOOL, bInitialState: BOOL, lpName: LPCWSTR) -> HANDLE;
    pub fn OpenEventW(dwDesiredAccess: DWORD, bInheritHandle: BOOL, lpName: LPCWSTR) -> HANDLE;
    pub fn SetEvent(hEvent: HANDLE) -> BOOL;
    pub fn WaitForSingleObject(hHandle: HANDLE, dwMilliseconds: DWORD) -> DWORD;
    pub fn CloseHandle(hObject: HANDLE) -> BOOL;
    pub fn GetLastError() -> DWORD;
    pub fn LocalFree(hMem: *mut c_void) -> *mut c_void;
    pub fn GetLocalTime(lpSystemTime: *mut SYSTEMTIME);
    pub fn MoveFileExW(lpExistingFileName: LPCWSTR, lpNewFileName: LPCWSTR, dwFlags: DWORD) -> BOOL;
    pub fn SetProcessWorkingSetSize(hProcess: HANDLE, dwMinimumWorkingSetSize: usize, dwMaximumWorkingSetSize: usize) -> BOOL;
    pub fn K32EmptyWorkingSet(hProcess: HANDLE) -> BOOL;
    pub fn GetTickCount64() -> u64;
}

#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
    pub fn UnregisterClassW(lpClassName: LPCWSTR, hInstance: HINSTANCE) -> BOOL;
    pub fn CreateWindowExW(
        dwExStyle: DWORD,
        lpClassName: LPCWSTR,
        lpWindowName: LPCWSTR,
        dwStyle: DWORD,
        X: i32,
        Y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: *mut c_void,
    ) -> HWND;
    pub fn DefWindowProcW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    pub fn DestroyWindow(hWnd: HWND) -> BOOL;
    pub fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
    pub fn UpdateWindow(hWnd: HWND) -> BOOL;
    pub fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    pub fn IsWindow(hWnd: HWND) -> BOOL;
    pub fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> BOOL;
    pub fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    pub fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    pub fn PostQuitMessage(nExitCode: i32);
    pub fn PostMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    pub fn SendMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    pub fn RegisterWindowMessageW(lpString: LPCWSTR) -> UINT;
    pub fn CreatePopupMenu() -> HMENU;
    pub fn AppendMenuW(hMenu: HMENU, uFlags: UINT, uIDNewItem: usize, lpNewItem: LPCWSTR) -> BOOL;
    pub fn TrackPopupMenu(hMenu: HMENU, uFlags: UINT, x: i32, y: i32, nReserved: i32, hWnd: HWND, prcRect: *const RECT) -> BOOL;
    pub fn DestroyMenu(hMenu: HMENU) -> BOOL;
    pub fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    pub fn DestroyIcon(hIcon: HICON) -> BOOL;
    pub fn CreateIconIndirect(piconinfo: *const ICONINFO) -> HICON;
    pub fn LoadImageW(hInst: HINSTANCE, name: LPCWSTR, type_: UINT, cx: i32, cy: i32, fuLoad: UINT) -> HANDLE;
    pub fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: LPCWSTR) -> HCURSOR;
    pub fn GetDC(hWnd: HWND) -> HDC;
    pub fn ReleaseDC(hWnd: HWND, hDC: HDC) -> i32;
    pub fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    pub fn GetWindowRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    pub fn SetWindowTextW(hWnd: HWND, lpString: LPCWSTR) -> BOOL;
    pub fn GetWindowTextW(hWnd: HWND, lpString: LPWSTR, nMaxCount: i32) -> i32;
    pub fn GetWindowTextLengthW(hWnd: HWND) -> i32;
    pub fn EnableWindow(hWnd: HWND, bEnable: BOOL) -> BOOL;
    pub fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    pub fn MessageBoxW(hWnd: HWND, lpText: LPCWSTR, lpCaption: LPCWSTR, uType: UINT) -> i32;
    pub fn GetDpiForSystem() -> UINT;
    pub fn GetSystemMetrics(nIndex: i32) -> i32;
    pub fn SetWindowPos(hWnd: HWND, hWndInsertAfter: HWND, X: i32, Y: i32, cx: i32, cy: i32, uFlags: UINT) -> BOOL;
    pub fn SetTimer(hWnd: HWND, nIDEvent: usize, uElapse: UINT, lpTimerFunc: *mut c_void) -> usize;
    pub fn KillTimer(hWnd: HWND, uIDEvent: usize) -> BOOL;
    pub fn IsDialogMessageW(hDlg: HWND, lpMsg: *mut MSG) -> BOOL;
    pub fn SetProcessDPIAware() -> BOOL;
    pub fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    pub fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    pub fn DrawTextW(hdc: HDC, lpchText: LPCWSTR, cchText: i32, lprc: *mut RECT, format: UINT) -> i32;
    pub fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
    pub fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    pub fn PrintWindow(hWnd: HWND, hdcBlt: HDC, nFlags: UINT) -> BOOL;
    pub fn ScreenToClient(hWnd: HWND, lpPoint: *mut POINT) -> BOOL;
    pub fn SetWindowRgn(hWnd: HWND, hRgn: *mut c_void, bRedraw: BOOL) -> i32;
}

#[link(name = "dwmapi")]
extern "system" {
    pub fn DwmSetWindowAttribute(hwnd: HWND, dwAttribute: DWORD, pvAttribute: *const c_void, cbAttribute: DWORD) -> LONG;
}

#[link(name = "gdi32")]
extern "system" {
    pub fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, cx: i32, cy: i32) -> *mut c_void;
    pub fn CreateCompatibleDC(hdc: HDC) -> HDC;
    pub fn CreateCompatibleBitmap(hdc: HDC, cx: i32, cy: i32) -> HBITMAP;
    pub fn SelectObject(hdc: HDC, h: *mut c_void) -> *mut c_void;
    pub fn BitBlt(hdc: HDC, x: i32, y: i32, cx: i32, cy: i32, hdcSrc: HDC, x1: i32, y1: i32, rop: DWORD) -> BOOL;
    pub fn DeleteDC(hdc: HDC) -> BOOL;
    pub fn CreateDIBSection(hdc: HDC, pbmi: *const BITMAPINFO, usage: UINT, ppvBits: *mut *mut c_void, hSection: HANDLE, offset: DWORD) -> HBITMAP;
    pub fn CreateBitmap(nWidth: i32, nHeight: i32, nPlanes: UINT, nBitCount: UINT, lpBits: *const c_void) -> HBITMAP;
    pub fn DeleteObject(ho: *mut c_void) -> BOOL;
    pub fn CreateSolidBrush(color: DWORD) -> HBRUSH;
    pub fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    pub fn SetBkColor(hdc: HDC, color: DWORD) -> DWORD;
    pub fn SetTextColor(hdc: HDC, color: DWORD) -> DWORD;
    pub fn CreateFontW(
        cHeight: i32, cWidth: i32, cEscapement: i32, cOrientation: i32,
        cWeight: i32, bItalic: DWORD, bUnderline: DWORD, bStrikeOut: DWORD,
        iCharSet: DWORD, iOutPrecision: DWORD, iClipPrecision: DWORD,
        iQuality: DWORD, iPitchAndFamily: DWORD, pszFaceName: LPCWSTR,
    ) -> HFONT;
}

#[link(name = "shell32")]
extern "system" {
    pub fn Shell_NotifyIconW(dwMessage: DWORD, lpData: *const NOTIFYICONDATAW) -> BOOL;
    pub fn ShellExecuteW(hwnd: HWND, lpOperation: LPCWSTR, lpFile: LPCWSTR, lpParameters: LPCWSTR, lpDirectory: LPCWSTR, nShowCmd: i32) -> HINSTANCE;
    pub fn SetCurrentProcessExplicitAppUserModelID(AppID: LPCWSTR) -> LONG;
}

#[link(name = "advapi32")]
extern "system" {
    pub fn RegOpenKeyExW(hKey: HKEY, lpSubKey: LPCWSTR, ulOptions: DWORD, samDesired: DWORD, phkResult: *mut HKEY) -> LONG;
    pub fn RegQueryValueExW(hKey: HKEY, lpValueName: LPCWSTR, lpReserved: *mut DWORD, lpType: *mut DWORD, lpData: *mut BYTE, lpcbData: *mut DWORD) -> LONG;
    pub fn RegSetValueExW(hKey: HKEY, lpValueName: LPCWSTR, Reserved: DWORD, dwType: DWORD, lpData: *const BYTE, cbData: DWORD) -> LONG;
    pub fn RegDeleteValueW(hKey: HKEY, lpValueName: LPCWSTR) -> LONG;
    pub fn RegCloseKey(hKey: HKEY) -> LONG;
}

#[link(name = "comctl32")]
extern "system" {
    pub fn InitCommonControlsEx(picce: *const INITCOMMONCONTROLSEX) -> BOOL;
}

#[link(name = "comdlg32")]
extern "system" {
    pub fn GetSaveFileNameW(lpofn: *mut OPENFILENAMEW) -> BOOL;
}

#[link(name = "crypt32")]
extern "system" {
    pub fn CryptProtectData(
        pDataIn: *const DATA_BLOB,
        szDataDescr: LPCWSTR,
        pOptionalEntropy: *const DATA_BLOB,
        pvReserved: *mut c_void,
        pPromptStruct: *mut c_void,
        dwFlags: DWORD,
        pDataOut: *mut DATA_BLOB,
    ) -> BOOL;
    pub fn CryptUnprotectData(
        pDataIn: *const DATA_BLOB,
        ppszDataDescr: *mut LPWSTR,
        pOptionalEntropy: *const DATA_BLOB,
        pvReserved: *mut c_void,
        pPromptStruct: *mut c_void,
        dwFlags: DWORD,
        pDataOut: *mut DATA_BLOB,
    ) -> BOOL;
}

#[link(name = "wtsapi32")]
extern "system" {
    pub fn WTSRegisterSessionNotification(hWnd: HWND, dwFlags: DWORD) -> BOOL;
    pub fn WTSUnRegisterSessionNotification(hWnd: HWND) -> BOOL;
}

#[link(name = "winhttp")]
extern "system" {
    pub fn WinHttpOpen(pszAgentW: LPCWSTR, dwAccessType: DWORD, pszProxyW: LPCWSTR, pszProxyBypassW: LPCWSTR, dwFlags: DWORD) -> HINTERNET;
    pub fn WinHttpCloseHandle(hInternet: HINTERNET) -> BOOL;
    pub fn WinHttpConnect(hSession: HINTERNET, pswzServerName: LPCWSTR, nServerPort: WORD, dwReserved: DWORD) -> HINTERNET;
    pub fn WinHttpOpenRequest(
        hConnect: HINTERNET, pwszVerb: LPCWSTR, pwszObjectName: LPCWSTR,
        pwszVersion: LPCWSTR, pwszReferrer: LPCWSTR, ppwszAcceptTypes: *const LPCWSTR, dwFlags: DWORD,
    ) -> HINTERNET;
    pub fn WinHttpSetTimeouts(hInternet: HINTERNET, nResolveTimeout: i32, nConnectTimeout: i32, nSendTimeout: i32, nReceiveTimeout: i32) -> BOOL;
    pub fn WinHttpSetOption(hInternet: HINTERNET, dwOption: DWORD, lpBuffer: *const c_void, dwBufferLength: DWORD) -> BOOL;
    pub fn WinHttpSendRequest(
        hRequest: HINTERNET, lpszHeaders: LPCWSTR, dwHeadersLength: DWORD,
        lpOptional: *const c_void, dwOptionalLength: DWORD, dwTotalLength: DWORD, dwContext: usize,
    ) -> BOOL;
    pub fn WinHttpReceiveResponse(hRequest: HINTERNET, lpReserved: *mut c_void) -> BOOL;
    pub fn WinHttpQueryHeaders(
        hRequest: HINTERNET, dwInfoLevel: DWORD, pwszName: LPCWSTR,
        lpBuffer: *mut c_void, lpdwBufferLength: *mut DWORD, lpdwIndex: *mut DWORD,
    ) -> BOOL;
    pub fn WinHttpQueryDataAvailable(hRequest: HINTERNET, lpdwNumberOfBytesAvailable: *mut DWORD) -> BOOL;
    pub fn WinHttpReadData(hRequest: HINTERNET, lpBuffer: *mut c_void, dwNumberOfBytesToRead: DWORD, lpdwNumberOfBytesRead: *mut DWORD) -> BOOL;
}

#[link(name = "wlanapi")]
extern "system" {
    pub fn WlanOpenHandle(dwClientVersion: DWORD, pReserved: *mut c_void, pdwNegotiatedVersion: *mut DWORD, phClientHandle: *mut HANDLE) -> DWORD;
    pub fn WlanCloseHandle(hClientHandle: HANDLE, pReserved: *mut c_void) -> DWORD;
    pub fn WlanFreeMemory(pMemory: *mut c_void);
    pub fn WlanEnumInterfaces(hClientHandle: HANDLE, pReserved: *mut c_void, ppInterfaceList: *mut *mut WLAN_INTERFACE_INFO_LIST) -> DWORD;
    pub fn WlanQueryInterface(
        hClientHandle: HANDLE, pInterfaceGuid: *const GUID, OpCode: u32, pReserved: *mut c_void,
        pdwDataSize: *mut DWORD, ppData: *mut *mut c_void, pWlanOpcodeValueType: *mut u32,
    ) -> DWORD;
    pub fn WlanSetInterface(
        hClientHandle: HANDLE, pInterfaceGuid: *const GUID, OpCode: u32,
        dwDataSize: DWORD, pData: *const c_void, pReserved: *mut c_void,
    ) -> DWORD;
    pub fn WlanGetProfileList(hClientHandle: HANDLE, pInterfaceGuid: *const GUID, pReserved: *mut c_void, ppProfileList: *mut *mut WLAN_PROFILE_INFO_LIST) -> DWORD;
    pub fn WlanGetAvailableNetworkList(
        hClientHandle: HANDLE, pInterfaceGuid: *const GUID, dwFlags: DWORD, pReserved: *mut c_void,
        ppAvailableNetworkList: *mut *mut WLAN_AVAILABLE_NETWORK_LIST,
    ) -> DWORD;
    pub fn WlanConnect(hClientHandle: HANDLE, pInterfaceGuid: *const GUID, pConnectionParameters: *const WLAN_CONNECTION_PARAMETERS, pReserved: *mut c_void) -> DWORD;
    pub fn WlanRegisterNotification(
        hClientHandle: HANDLE, dwNotifSource: DWORD, bIgnoreDuplicate: BOOL,
        funcCallback: WLAN_NOTIFICATION_CALLBACK, pCallbackContext: *mut c_void,
        pReserved: *mut c_void, pdwPrevNotifSource: *mut DWORD,
    ) -> DWORD;
}

#[link(name = "iphlpapi")]
extern "system" {
    pub fn NotifyIpInterfaceChange(
        Family: u16,
        Callback: PIPINTERFACE_CHANGE_CALLBACK,
        CallerContext: *mut c_void,
        InitialNotification: u8,
        NotificationHandle: *mut HANDLE,
    ) -> DWORD;
    pub fn NotifyUnicastIpAddressChange(
        Family: u16,
        Callback: PUNICAST_IPADDRESS_CHANGE_CALLBACK,
        CallerContext: *mut c_void,
        InitialNotification: u8,
        NotificationHandle: *mut HANDLE,
    ) -> DWORD;
    pub fn CancelMibChangeNotify2(NotificationHandle: HANDLE) -> DWORD;
}

#[link(name = "ws2_32")]
extern "system" {
    pub fn WSAStartup(wVersionRequired: WORD, lpWSAData: *mut WSADATA) -> i32;
    pub fn socket(af: i32, type_: i32, protocol: i32) -> usize;
    pub fn connect(s: usize, name: *const SOCKADDR_IN, namelen: i32) -> i32;
    pub fn getsockname(s: usize, name: *mut SOCKADDR_IN, namelen: *mut i32) -> i32;
    pub fn closesocket(s: usize) -> i32;
}

#[inline]
pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[inline]
pub fn from_wide_slice(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

#[inline]
pub fn copy_wide_into(dst: &mut [u16], s: &str) {
    dst.fill(0);
    let max = dst.len().saturating_sub(1);
    for (i, ch) in s.encode_utf16().take(max).enumerate() {
        dst[i] = ch;
    }
}

#[inline]
pub const fn rgb(r: u8, g: u8, b: u8) -> DWORD {
    (r as DWORD) | ((g as DWORD) << 8) | ((b as DWORD) << 16)
}
