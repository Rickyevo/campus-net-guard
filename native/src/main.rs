#![windows_subsystem = "windows"]

mod autostart;
mod constants;
mod crypto;
mod ffi;
mod gdip;
mod gui;
mod json;
mod monitor;
mod srun;
mod storage;
mod tray;
mod wifi;

use constants::APP_NAME;
use ffi::{
    DispatchMessageW, GetMessageW, PostMessageW, SetCurrentProcessExplicitAppUserModelID,
    SetProcessDPIAware, TranslateMessage, WaitForSingleObject, MSG, WAIT_OBJECT_0,
};
use monitor::Monitor;
use std::env;
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use storage::Storage;
use tray::{
    cleanup_tray_class, create_tray_window, init_context, post_balloon, post_snapshot_update,
    trim_working_set, SingleInstance, WM_APP_QUIT, WM_APP_SHOW_GUI,
};

fn run_self_test() -> i32 {
    // Verify crypto parity vectors + DPAPI + WLAN + Srun read-only + JSON
    let mut lines = Vec::new();
    let hmd5 = crypto::hmac_md5_hex(b"demo_token_0123456789abcdef", b"DemoPass!123");
    let info = crypto::build_srun_info(
        "demo_user@example",
        "DemoPass!123",
        "10.0.0.2",
        "1",
        "demo_token_0123456789abcdef",
    );
    let chksum = crypto::build_chksum(
        "demo_token_0123456789abcdef",
        "demo_user@example",
        &hmd5,
        "1",
        "10.0.0.2",
        200,
        1,
        &info,
    );
    lines.push(format!("HMD5={}", hmd5));
    lines.push(format!("INFO={}", info));
    lines.push(format!("CHKSUM={}", chksum));

    // DPAPI round-trip
    let enc = crypto::dpapi_protect("DemoSecret!@#123").unwrap_or_default();
    let dec = crypto::dpapi_unprotect(&enc).unwrap_or_default();
    lines.push(format!("DPAPI_OK={}", dec == "DemoSecret!@#123" && !enc.contains("DemoSecret")));

    // Native WLAN timing
    let wlan = wifi::WlanEngine::new();
    let t0 = std::time::Instant::now();
    let ws = wlan.query_status();
    let wlan_us = t0.elapsed().as_micros();
    let rs = wlan.query_radio_state(&ws.interface_guid);
    let profs = wlan.list_saved_profiles();
    lines.push(format!(
        "WLAN_CONNECTED={} SSID={} SIGNAL={} PROFILES={} QUERY_US={}",
        ws.connected,
        ws.ssid,
        ws.signal,
        profs.len(),
        wlan_us
    ));
    lines.push(format!(
        "RADIO_QUERY_OK={} SW_OFF={} HW_OFF={}",
        rs.query_ok, rs.any_sw_off, rs.any_hw_off
    ));

    // WinHTTP probe + optional read-only portal query (pass --portal-url http://... to run live portal checks)
    let args: Vec<String> = env::args().collect();
    let portal_arg = args
        .iter()
        .position(|a| a == "--portal-url")
        .and_then(|pos| args.get(pos + 1))
        .map(|s| s.trim())
        .filter(|s| !s.is_empty());
    if let Some(portal_url) = portal_arg {
        let client = srun::SrunClient::new();
        let t1 = std::time::Instant::now();
        let rep = client.verify_real_connectivity(portal_url, true, 2500);
        let probe_ms = t1.elapsed().as_millis();
        lines.push(format!(
            "VERIFY_OK={} VERIFY_MS={} HTTP={}/{} HTTPS={} PORTAL={} DETAIL={}",
            rep.ok, probe_ms, rep.http_passed, rep.http_total, rep.https_ok, rep.portal_online, rep.summary
        ));

        let t2 = std::time::Instant::now();
        let ui = client.get_user_info(portal_url);
        let rui_ms = t2.elapsed().as_millis();
        lines.push(format!("PORTAL_ONLINE={} DOMAIN={} RUI_MS={}", ui.online, ui.domain, rui_ms));

        let t3 = std::time::Instant::now();
        let (acid, ip) = client.discover_ac_id(portal_url, "1", false);
        let disc_ms = t3.elapsed().as_millis();
        lines.push(format!("AC_ID={} HAS_IP={} DISC_MS={}", acid, !ip.is_empty(), disc_ms));

        let t4 = std::time::Instant::now();
        let isp = client.discover_isp_domains(portal_url, &acid);
        let isp_ms = t4.elapsed().as_millis();
        let labels: Vec<String> = isp.options.iter().map(|(l, v)| format!("{}={}", l, v)).collect();
        lines.push(format!(
            "ISP_ACTIVE={} ISP_COUNT={} ISP_MS={} ISP_OPTS={}",
            isp.active_domain,
            isp.options.len(),
            isp_ms,
            labels.join(" | ")
        ));
    } else {
        let client = srun::SrunClient::new();
        let (ok, detail) = client.check_internet(2000);
        lines.push(format!("INTERNET_OK={} DETAIL={}", ok, detail));
        lines.push("LIVE_PORTAL_TEST=skipped".to_string());
    }

    // Write output to file arg if provided (since GUI subsystem has no console)
    if let Some(pos) = args.iter().position(|a| a == "--self-test-out") {
        if let Some(path) = args.get(pos + 1) {
            let _ = std::fs::write(PathBuf::from(path), lines.join("\n"));
        }
    }
    0
}

fn main() {
    std::panic::set_hook(Box::new(|info| {
        let dir = storage::get_data_dir();
        let _ = std::fs::write(dir.join("panic.log"), format!("{}", info));
    }));
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--self-test") {
        std::process::exit(run_self_test());
    }

    let force_show = args.iter().any(|a| a == "--show");
    let force_tray = args.iter().any(|a| a == "--tray");
    let smoke_test = args.iter().any(|a| a == "--smoke-test");

    unsafe {
        SetProcessDPIAware();
        let app_id = ffi::to_wide("CampusReconnect.Native");
        let _ = SetCurrentProcessExplicitAppUserModelID(app_id.as_ptr());
    }

    let lock = SingleInstance::acquire();
    if !lock.is_primary {
        lock.signal_existing();
        return;
    }

    let storage = Arc::new(Storage::new(None));
    let monitor = Monitor::new(Arc::clone(&storage));
    let ctx = init_context(Arc::clone(&storage), Arc::clone(&monitor), !smoke_test);

    let c1 = Arc::clone(&ctx);
    let c2 = Arc::clone(&ctx);
    monitor.set_callbacks(
        Box::new(move |snap| post_snapshot_update(&c1, snap)),
        Box::new(move |t, m, w| post_balloon(&c2, t, m, w)),
        Box::new(|| trim_working_set()),
    );

    let tray_hwnd = create_tray_window(&ctx);
    let quitting = Arc::new(AtomicBool::new(false));

    // Wake listener for second-instance launches
    let wake_ev_val = lock.wake_event as usize;
    let q_clone = Arc::clone(&quitting);
    let hwnd_val = tray_hwnd as usize;
    let wake_thread = if wake_ev_val != 0 && hwnd_val != 0 {
        Some(
            thread::Builder::new()
                .stack_size(128 * 1024)
                .spawn(move || {
                    while !q_clone.load(Ordering::Acquire) {
                        if unsafe { WaitForSingleObject(wake_ev_val as ffi::HANDLE, 500) } == WAIT_OBJECT_0
                            && !q_clone.load(Ordering::Acquire)
                        {
                            unsafe { PostMessageW(hwnd_val as ffi::HWND, WM_APP_SHOW_GUI, 0, 0) };
                        }
                    }
                })
                .ok(),
        )
    } else {
        None
    };

    monitor.start();

    let cfg = storage.get_config();
    let has_creds = !cfg.portal_url.trim().is_empty() && !cfg.username.is_empty() && !cfg.password_dpapi.is_empty();
    if force_show {
        gui::show_or_focus(&ctx, 0);
    } else if !force_tray && !has_creds {
        gui::show_or_focus(&ctx, 1);
    } else if !force_tray && !cfg.start_minimized {
        gui::show_or_focus(&ctx, 0);
    } else {
        trim_working_set();
    }

    if smoke_test && !tray_hwnd.is_null() {
        let hwnd_s = tray_hwnd as usize;
        thread::spawn(move || {
            thread::sleep(std::time::Duration::from_millis(1200));
            unsafe { PostMessageW(hwnd_s as ffi::HWND, WM_APP_QUIT, 0, 0) };
        });
    }

    // Native Win32 message loop — 0% CPU when idle
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    quitting.store(true, Ordering::Release);
    if let Some(Some(t)) = wake_thread {
        let _ = t.join();
    }
    monitor.stop();
    cleanup_tray_class();
    let _ = APP_NAME;
}
