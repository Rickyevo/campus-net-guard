//! Zero-subprocess Windows Registry auto-start helper (HKCU\...\Run).

use crate::constants::APP_ID;
use crate::ffi::{
    self, RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
};
use std::env;
use std::ptr;

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

pub fn launch_command(tray_only: bool) -> String {
    let exe = env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    if tray_only {
        format!("\"{}\" --tray", exe)
    } else {
        format!("\"{}\" --show", exe)
    }
}

pub fn is_enabled() -> bool {
    let sub = ffi::to_wide(RUN_KEY);
    let name = ffi::to_wide(APP_ID);
    let mut hkey = ptr::null_mut();
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return false;
        }
        let mut size: u32 = 0;
        let rc = RegQueryValueExW(
            hkey,
            name.as_ptr(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            &mut size,
        );
        RegCloseKey(hkey);
        rc == 0
    }
}

pub fn set_enabled(enabled: bool) -> Result<&'static str, String> {
    let sub = ffi::to_wide(RUN_KEY);
    let name = ffi::to_wide(APP_ID);
    let mut hkey = ptr::null_mut();
    unsafe {
        let rc = RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_SET_VALUE, &mut hkey);
        if rc != 0 {
            return Err(format!("打开注册表启动项失败 (code={})", rc));
        }
        let res = if enabled {
            let cmd = ffi::to_wide(&launch_command(true));
            let byte_len = (cmd.len() * 2) as u32;
            let rc2 = RegSetValueExW(
                hkey,
                name.as_ptr(),
                0,
                REG_SZ,
                cmd.as_ptr() as *const u8,
                byte_len,
            );
            if rc2 == 0 {
                Ok("已开启开机自动启动")
            } else {
                Err(format!("写入启动项失败 (code={})", rc2))
            }
        } else {
            let _ = RegDeleteValueW(hkey, name.as_ptr());
            Ok("已关闭开机自动启动")
        };
        RegCloseKey(hkey);
        res
    }
}
