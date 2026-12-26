//! Zero-subprocess native Windows WLAN engine (wlanapi.dll) with kernel push notifications.

use crate::ffi::{
    self, WlanCloseHandle, WlanConnect, WlanEnumInterfaces, WlanFreeMemory,
    WlanGetAvailableNetworkList, WlanGetProfileList, WlanOpenHandle, WlanQueryInterface,
    WlanRegisterNotification, WlanSetInterface, DOT11_BSS_TYPE_INFRASTRUCTURE,
    DOT11_RADIO_STATE_OFF, DOT11_RADIO_STATE_ON, GUID, HANDLE, WLAN_ACM_CONNECTION_COMPLETE,
    WLAN_ACM_DISCONNECTED, WLAN_ACM_INTERFACE_ARRIVAL, WLAN_ACM_INTERFACE_REMOVAL,
    WLAN_ACM_NETWORK_AVAILABLE, WLAN_AVAILABLE_NETWORK_LIST, WLAN_CONNECTION_ATTRIBUTES,
    WLAN_CONNECTION_MODE_PROFILE, WLAN_CONNECTION_PARAMETERS, WLAN_INTERFACE_INFO_LIST,
    WLAN_INTERFACE_STATE_CONNECTED, WLAN_INTF_OPCODE_CURRENT_CONNECTION,
    WLAN_INTF_OPCODE_RADIO_STATE, WLAN_MAX_PHY_INDEX, WLAN_MSM_RADIO_STATE_CHANGE,
    WLAN_NOTIFICATION_DATA, WLAN_NOTIFICATION_SOURCE_ACM, WLAN_NOTIFICATION_SOURCE_MSM,
    WLAN_NOTIFICATION_SOURCE_NONE, WLAN_PHY_RADIO_STATE, WLAN_PROFILE_INFO_LIST,
    WLAN_RADIO_STATE,
};
use std::ffi::c_void;
use std::ptr;
use std::sync::Mutex;

#[derive(Debug, Clone, Default)]
pub struct RadioStatus {
    pub query_ok: bool,
    pub any_sw_off: bool,
    pub any_hw_off: bool,
    pub off_phy_indices: Vec<u32>,
    pub on_phy_indices: Vec<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct WifiStatus {
    pub has_adapter: bool,
    pub connected: bool,
    pub sw_radio_off: bool,
    pub hw_radio_off: bool,
    pub interface_guid: GUID,
    pub ssid: String,
    #[allow(dead_code)]
    pub profile: String,
    pub signal: u32,
}

pub struct WlanEngine {
    handle: Mutex<HANDLE>,
    notify_ctx: Mutex<usize>, // leaked Box<NotifyCallback> pointer cleaned on drop
}

type NotifyFn = Box<dyn Fn(u32) + Send + Sync>;

unsafe extern "system" fn wlan_cb(data: *mut WLAN_NOTIFICATION_DATA, ctx: *mut c_void) {
    if data.is_null() || ctx.is_null() {
        return;
    }
    let d = &*data;
    let should_fire = match d.NotificationSource {
        WLAN_NOTIFICATION_SOURCE_ACM => matches!(
            d.NotificationCode,
            WLAN_ACM_CONNECTION_COMPLETE
                | WLAN_ACM_DISCONNECTED
                | WLAN_ACM_INTERFACE_ARRIVAL
                | WLAN_ACM_INTERFACE_REMOVAL
                | WLAN_ACM_NETWORK_AVAILABLE
        ),
        WLAN_NOTIFICATION_SOURCE_MSM => d.NotificationCode == WLAN_MSM_RADIO_STATE_CHANGE,
        _ => false,
    };
    if should_fire {
        let cb = &*(ctx as *const NotifyFn);
        cb(d.NotificationCode);
    }
}

impl WlanEngine {
    pub fn new() -> Self {
        let mut neg: u32 = 0;
        let mut h: HANDLE = ptr::null_mut();
        let ok = unsafe { WlanOpenHandle(2, ptr::null_mut(), &mut neg, &mut h) };
        if ok != 0 {
            h = ptr::null_mut();
        }
        Self {
            handle: Mutex::new(h),
            notify_ctx: Mutex::new(0),
        }
    }

    pub fn register_notifications<F>(&self, callback: F)
    where
        F: Fn(u32) + Send + Sync + 'static,
    {
        let h = *self.handle.lock().unwrap();
        if h.is_null() {
            return;
        }
        let boxed: Box<NotifyFn> = Box::new(Box::new(callback));
        let raw = Box::into_raw(boxed) as *mut c_void;
        let mut prev: u32 = 0;
        let rc = unsafe {
            WlanRegisterNotification(
                h,
                WLAN_NOTIFICATION_SOURCE_ACM | WLAN_NOTIFICATION_SOURCE_MSM,
                1,
                Some(wlan_cb),
                raw,
                ptr::null_mut(),
                &mut prev,
            )
        };
        if rc == 0 {
            let mut slot = self.notify_ctx.lock().unwrap();
            *slot = raw as usize;
        } else {
            unsafe { drop(Box::from_raw(raw as *mut NotifyFn)) };
        }
    }

    fn primary_interface(&self, h: HANDLE) -> Option<(GUID, u32)> {
        let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = ptr::null_mut();
        let rc = unsafe { WlanEnumInterfaces(h, ptr::null_mut(), &mut list_ptr) };
        if rc != 0 || list_ptr.is_null() {
            return None;
        }
        let res = unsafe {
            let count = (*list_ptr).dwNumberOfItems as usize;
            if count == 0 {
                None
            } else {
                let first = &*(*list_ptr).InterfaceInfo.as_ptr();
                Some((first.InterfaceGuid, first.isState))
            }
        };
        unsafe { WlanFreeMemory(list_ptr as *mut c_void) };
        res
    }

    pub fn query_radio_state(&self, guid: &GUID) -> RadioStatus {
        let h = *self.handle.lock().unwrap();
        if h.is_null() {
            return RadioStatus::default();
        }
        let mut data_size: u32 = 0;
        let mut data_ptr: *mut c_void = ptr::null_mut();
        let mut op_type: u32 = 0;
        let rc = unsafe {
            WlanQueryInterface(
                h,
                guid,
                WLAN_INTF_OPCODE_RADIO_STATE,
                ptr::null_mut(),
                &mut data_size,
                &mut data_ptr,
                &mut op_type,
            )
        };
        if rc != 0 || data_ptr.is_null() {
            return RadioStatus::default();
        }
        let status = unsafe {
            let rs = &*(data_ptr as *const WLAN_RADIO_STATE);
            let n = (rs.dwNumberOfPhys as usize).min(WLAN_MAX_PHY_INDEX);
            let mut out = RadioStatus {
                query_ok: true,
                any_sw_off: false,
                any_hw_off: false,
                off_phy_indices: Vec::new(),
                on_phy_indices: Vec::new(),
            };
            for i in 0..n {
                let phy = rs.PhyRadioState[i];
                if phy.dot11HardwareRadioState == DOT11_RADIO_STATE_OFF {
                    out.any_hw_off = true;
                }
                if phy.dot11SoftwareRadioState == DOT11_RADIO_STATE_OFF {
                    out.any_sw_off = true;
                    out.off_phy_indices.push(phy.dwPhyIndex);
                } else {
                    out.on_phy_indices.push(phy.dwPhyIndex);
                }
            }
            out
        };
        unsafe { WlanFreeMemory(data_ptr) };
        status
    }

    /// Turn software radio back ON for every PHY whose software switch is OFF.
    /// Returns Ok(true) if at least one PHY was turned ON, Ok(false) if already ON.
    pub fn enable_software_radio(&self, guid: &GUID) -> Result<bool, String> {
        let h = *self.handle.lock().unwrap();
        if h.is_null() {
            return Err("WLAN 服务句柄不可用".into());
        }
        let rs = self.query_radio_state(guid);
        if !rs.query_ok {
            return Err("查询 Wi-Fi 无线电状态失败".into());
        }
        if rs.off_phy_indices.is_empty() {
            if rs.any_hw_off {
                return Err("无线网卡硬件开关已关闭，请先开启物理/Fn Wi-Fi 开关".into());
            }
            return Ok(false);
        }
        let mut enabled_any = false;
        let mut last_err = 0u32;
        for phy_idx in rs.off_phy_indices {
            let desired = WLAN_PHY_RADIO_STATE {
                dwPhyIndex: phy_idx,
                dot11SoftwareRadioState: DOT11_RADIO_STATE_ON,
                dot11HardwareRadioState: 0, // ignored on set per Windows API spec
            };
            let rc = unsafe {
                WlanSetInterface(
                    h,
                    guid,
                    WLAN_INTF_OPCODE_RADIO_STATE,
                    std::mem::size_of::<WLAN_PHY_RADIO_STATE>() as u32,
                    &desired as *const _ as *const c_void,
                    ptr::null_mut(),
                )
            };
            if rc == 0 {
                enabled_any = true;
            } else {
                last_err = rc;
            }
        }
        if enabled_any {
            Ok(true)
        } else {
            Err(format!("开启 Wi-Fi 开关失败 (code={})，请检查飞行模式或系统权限", last_err))
        }
    }

    /// Turn software radio OFF for every PHY currently ON (used before turning back ON to refresh NIC/session).
    /// Returns Ok(true) if at least one PHY was turned OFF, Ok(false) if already OFF.
    pub fn disable_software_radio(&self, guid: &GUID) -> Result<bool, String> {
        let h = *self.handle.lock().unwrap();
        if h.is_null() {
            return Err("WLAN 服务句柄不可用".into());
        }
        let rs = self.query_radio_state(guid);
        if !rs.query_ok {
            return Err("查询 Wi-Fi 无线电状态失败".into());
        }
        if rs.on_phy_indices.is_empty() {
            return Ok(false);
        }
        let mut disabled_any = false;
        let mut last_err = 0u32;
        for phy_idx in rs.on_phy_indices {
            let desired = WLAN_PHY_RADIO_STATE {
                dwPhyIndex: phy_idx,
                dot11SoftwareRadioState: DOT11_RADIO_STATE_OFF,
                dot11HardwareRadioState: 0,
            };
            let rc = unsafe {
                WlanSetInterface(
                    h,
                    guid,
                    WLAN_INTF_OPCODE_RADIO_STATE,
                    std::mem::size_of::<WLAN_PHY_RADIO_STATE>() as u32,
                    &desired as *const _ as *const c_void,
                    ptr::null_mut(),
                )
            };
            if rc == 0 {
                disabled_any = true;
            } else {
                last_err = rc;
            }
        }
        if disabled_any {
            Ok(true)
        } else {
            Err(format!("关闭 Wi-Fi 开关失败 (code={})", last_err))
        }
    }

    pub fn query_status(&self) -> WifiStatus {
        let h = *self.handle.lock().unwrap();
        if h.is_null() {
            return WifiStatus::default();
        }
        let Some((guid, state)) = self.primary_interface(h) else {
            return WifiStatus::default();
        };
        if state != WLAN_INTERFACE_STATE_CONNECTED {
            let rs = self.query_radio_state(&guid);
            return WifiStatus {
                has_adapter: true,
                connected: false,
                sw_radio_off: rs.any_sw_off,
                hw_radio_off: rs.any_hw_off,
                interface_guid: guid,
                ..Default::default()
            };
        }
        let mut data_size: u32 = 0;
        let mut data_ptr: *mut c_void = ptr::null_mut();
        let mut op_type: u32 = 0;
        let rc = unsafe {
            WlanQueryInterface(
                h,
                &guid,
                WLAN_INTF_OPCODE_CURRENT_CONNECTION,
                ptr::null_mut(),
                &mut data_size,
                &mut data_ptr,
                &mut op_type,
            )
        };
        if rc != 0 || data_ptr.is_null() {
            let rs = self.query_radio_state(&guid);
            return WifiStatus {
                has_adapter: true,
                connected: false,
                sw_radio_off: rs.any_sw_off,
                hw_radio_off: rs.any_hw_off,
                interface_guid: guid,
                ..Default::default()
            };
        }
        let status = unsafe {
            let conn = &*(data_ptr as *const WLAN_CONNECTION_ATTRIBUTES);
            let ssid_len = (conn.wlanAssociationAttributes.dot11Ssid.uSSIDLength as usize).min(32);
            let ssid = String::from_utf8_lossy(
                &conn.wlanAssociationAttributes.dot11Ssid.ucSSID[..ssid_len],
            )
            .into_owned();
            let profile = ffi::from_wide_slice(&conn.strProfileName);
            WifiStatus {
                has_adapter: true,
                connected: conn.isState == WLAN_INTERFACE_STATE_CONNECTED,
                sw_radio_off: false,
                hw_radio_off: false,
                interface_guid: guid,
                ssid,
                profile,
                signal: conn.wlanAssociationAttributes.wlanSignalQuality,
            }
        };
        unsafe { WlanFreeMemory(data_ptr) };
        status
    }

    pub fn list_saved_profiles(&self) -> Vec<String> {
        let h = *self.handle.lock().unwrap();
        if h.is_null() {
            return Vec::new();
        }
        let Some((guid, _)) = self.primary_interface(h) else {
            return Vec::new();
        };
        let mut list_ptr: *mut WLAN_PROFILE_INFO_LIST = ptr::null_mut();
        let rc = unsafe { WlanGetProfileList(h, &guid, ptr::null_mut(), &mut list_ptr) };
        if rc != 0 || list_ptr.is_null() {
            return Vec::new();
        }
        let mut out = Vec::new();
        unsafe {
            let count = (*list_ptr).dwNumberOfItems as usize;
            let base = (*list_ptr).ProfileInfo.as_ptr();
            for i in 0..count {
                let p = &*base.add(i);
                let name = ffi::from_wide_slice(&p.strProfileName);
                if !name.is_empty() && !out.contains(&name) {
                    out.push(name);
                }
            }
            WlanFreeMemory(list_ptr as *mut c_void);
        }
        out
    }

    pub fn list_visible_ssids(&self) -> Vec<(String, u32)> {
        let h = *self.handle.lock().unwrap();
        if h.is_null() {
            return Vec::new();
        }
        let Some((guid, _)) = self.primary_interface(h) else {
            return Vec::new();
        };
        let mut list_ptr: *mut WLAN_AVAILABLE_NETWORK_LIST = ptr::null_mut();
        let rc = unsafe {
            WlanGetAvailableNetworkList(h, &guid, 0, ptr::null_mut(), &mut list_ptr)
        };
        if rc != 0 || list_ptr.is_null() {
            return Vec::new();
        }
        let mut pairs: Vec<(String, u32)> = Vec::new();
        unsafe {
            let count = (*list_ptr).dwNumberOfItems as usize;
            let base = (*list_ptr).Network.as_ptr();
            for i in 0..count {
                let net = &*base.add(i);
                let len = (net.dot11Ssid.uSSIDLength as usize).min(32);
                if len == 0 {
                    continue;
                }
                let ssid = String::from_utf8_lossy(&net.dot11Ssid.ucSSID[..len]).into_owned();
                if let Some(existing) = pairs.iter_mut().find(|(n, _)| n == &ssid) {
                    if net.wlanSignalQuality > existing.1 {
                        existing.1 = net.wlanSignalQuality;
                    }
                } else {
                    pairs.push((ssid, net.wlanSignalQuality));
                }
            }
            WlanFreeMemory(list_ptr as *mut c_void);
        }
        pairs.sort_by(|a, b| b.1.cmp(&a.1));
        pairs
    }

    pub fn connect_profile(&self, guid: &GUID, profile_name: &str) -> Result<(), String> {
        let h = *self.handle.lock().unwrap();
        if h.is_null() {
            return Err("WLAN 服务句柄不可用".into());
        }
        let prof_w = ffi::to_wide(profile_name);
        let params = WLAN_CONNECTION_PARAMETERS {
            wlanConnectionMode: WLAN_CONNECTION_MODE_PROFILE,
            strProfile: prof_w.as_ptr(),
            pDot11Ssid: ptr::null(),
            pDesiredBssidList: ptr::null(),
            dot11BssType: DOT11_BSS_TYPE_INFRASTRUCTURE,
            dwFlags: 0,
        };
        let rc = unsafe { WlanConnect(h, guid, &params, ptr::null_mut()) };
        if rc == 0 {
            Ok(())
        } else {
            Err(format!("WlanConnect 失败 (code={})", rc))
        }
    }

    pub fn pick_candidates(&self, primary: &str, backups: &[String]) -> Vec<String> {
        let mut raw = Vec::new();
        if !primary.trim().is_empty() {
            raw.push(primary.trim().to_string());
        }
        for b in backups {
            let s = b.trim();
            if !s.is_empty() && !raw.iter().any(|x| x == s) {
                raw.push(s.to_string());
            }
        }
        if raw.is_empty() {
            return Vec::new();
        }
        let saved = self.list_saved_profiles();
        let saved_only: Vec<String> = raw
            .into_iter()
            .filter(|s| saved.is_empty() || saved.iter().any(|p| p == s))
            .collect();
        if saved_only.is_empty() {
            return Vec::new();
        }
        let visible = self.list_visible_ssids();
        if visible.is_empty() {
            return saved_only;
        }
        let mut vis_first = Vec::new();
        let mut rest = Vec::new();
        for s in saved_only {
            if let Some((_, sig)) = visible.iter().find(|(n, _)| n == &s) {
                vis_first.push((s, *sig));
            } else {
                rest.push(s);
            }
        }
        // Prefer strongest visible signal among campus candidates, keep configured priority tie-break
        vis_first.sort_by(|a, b| b.1.cmp(&a.1));
        let mut out: Vec<String> = vis_first.into_iter().map(|(s, _)| s).collect();
        out.extend(rest);
        out
    }
}

unsafe impl Send for WlanEngine {}
unsafe impl Sync for WlanEngine {}

impl Drop for WlanEngine {
    fn drop(&mut self) {
        let h = *self.handle.lock().unwrap();
        if !h.is_null() {
            let mut prev: u32 = 0;
            unsafe {
                WlanRegisterNotification(
                    h,
                    WLAN_NOTIFICATION_SOURCE_NONE,
                    1,
                    None,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    &mut prev,
                );
                WlanCloseHandle(h, ptr::null_mut());
            }
        }
        let raw = *self.notify_ctx.lock().unwrap();
        if raw != 0 {
            unsafe { drop(Box::from_raw(raw as *mut NotifyFn)) };
        }
    }
}
