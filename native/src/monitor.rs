//! Event-driven reconnect engine woken by WLAN, IPv4, power, session, and manual OS events.

use crate::constants::is_fatal_auth_error;
use crate::ffi::{
    CancelMibChangeNotify2, CloseHandle, CreateEventW, GetTickCount64,
    NotifyIpInterfaceChange, NotifyUnicastIpAddressChange, SetEvent, WaitForSingleObject,
    AF_INET, HANDLE, WAIT_OBJECT_0,
};
use crate::srun::{get_local_ip_toward, parse_portal_host_port, SrunClient};
use crate::storage::{now_str, Config, Storage};
use crate::wifi::WlanEngine;
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeReason {
    Boot = 0,
    Periodic = 1,
    Manual = 2,
    WlanEvent = 3,
    IpChange = 4,
    SystemWake = 5,
    SessionUnlock = 6,
    ConfigChanged = 7,
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub state: &'static str, // online | connecting | offline | paused | error
    pub status_text: String,
    pub wifi_ssid: String,
    pub wifi_signal: u32,
    pub has_wifi: bool,
    pub local_ip: String,
    pub portal_online: bool,
    pub portal_user: String,
    pub portal_domain: String,
    pub portal_bytes_in: u64,
    pub portal_bytes_out: u64,
    pub portal_billing: String,
    pub last_check_time: String,
    pub last_verify: String,
    pub last_error: String,
    pub online_since: String,
    pub paused: bool,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            state: "connecting",
            status_text: "正在初始化...".into(),
            wifi_ssid: String::new(),
            wifi_signal: 0,
            has_wifi: true,
            local_ip: String::new(),
            portal_online: false,
            portal_user: String::new(),
            portal_domain: String::new(),
            portal_bytes_in: 0,
            portal_bytes_out: 0,
            portal_billing: String::new(),
            last_check_time: String::new(),
            last_verify: String::new(),
            last_error: String::new(),
            online_since: String::new(),
            paused: false,
        }
    }
}

struct WakeState {
    event: HANDLE,
    pending_mask: AtomicU32,
    last_net_event_ms: AtomicU64,
}

unsafe impl Send for WakeState {}
unsafe impl Sync for WakeState {}

impl WakeState {
    fn new() -> Self {
        let ev = unsafe { CreateEventW(ptr::null_mut(), 0, 0, ptr::null()) };
        Self {
            event: ev,
            pending_mask: AtomicU32::new(1 << (WakeReason::Boot as u32)),
            last_net_event_ms: AtomicU64::new(0),
        }
    }

    fn wake(&self, reason: WakeReason) {
        self.pending_mask
            .fetch_or(1u32 << (reason as u32), Ordering::Release);
        if !self.event.is_null() {
            unsafe { SetEvent(self.event) };
        }
    }

    fn wake_debounced_net(&self, reason: WakeReason) {
        let now = unsafe { GetTickCount64() };
        let prev = self.last_net_event_ms.load(Ordering::Relaxed);
        if now.saturating_sub(prev) < 350 {
            return;
        }
        self.last_net_event_ms.store(now, Ordering::Relaxed);
        self.wake(reason);
    }

    fn take_mask(&self) -> u32 {
        self.pending_mask.swap(0, Ordering::AcqRel)
    }

    fn wait_ms(&self, ms: u32) -> bool {
        if self.event.is_null() {
            thread::sleep(Duration::from_millis(ms as u64));
            return false;
        }
        unsafe { WaitForSingleObject(self.event, ms) == WAIT_OBJECT_0 }
    }
}

impl Drop for WakeState {
    fn drop(&mut self) {
        if !self.event.is_null() {
            unsafe { CloseHandle(self.event) };
            self.event = ptr::null_mut();
        }
    }
}

unsafe extern "system" fn ip_iface_cb(ctx: *mut c_void, _row: *mut c_void, _kind: u32) {
    if !ctx.is_null() {
        let ws = &*(ctx as *const WakeState);
        ws.wake_debounced_net(WakeReason::IpChange);
    }
}

unsafe extern "system" fn unicast_ip_cb(ctx: *mut c_void, _row: *mut c_void, _kind: u32) {
    if !ctx.is_null() {
        let ws = &*(ctx as *const WakeState);
        ws.wake_debounced_net(WakeReason::IpChange);
    }
}

pub type SnapshotCb = Box<dyn Fn(&Snapshot) + Send + Sync>;
pub type NotifyCb = Box<dyn Fn(&str, &str, bool) + Send + Sync>;
pub type TrimCb = Box<dyn Fn() + Send + Sync>;

pub struct Monitor {
    pub storage: Arc<Storage>,
    pub wlan: Arc<WlanEngine>,
    pub srun: Arc<SrunClient>,
    wake: Arc<WakeState>,
    stop: AtomicBool,
    paused: AtomicBool,
    force_once: AtomicBool,
    no_cred_notified: AtomicBool,
    snapshot: Mutex<Snapshot>,
    on_snapshot: Mutex<Option<SnapshotCb>>,
    on_notify: Mutex<Option<NotifyCb>>,
    on_idle_trim: Mutex<Option<TrimCb>>,
    last_resume_ms: AtomicU64,
    ip_iface_handle: Mutex<usize>,
    ip_addr_handle: Mutex<usize>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl Monitor {
    pub fn new(storage: Arc<Storage>) -> Arc<Self> {
        let initially_paused = storage.get_config().paused;
        Arc::new(Self {
            storage,
            wlan: Arc::new(WlanEngine::new()),
            srun: Arc::new(SrunClient::new()),
            wake: Arc::new(WakeState::new()),
            stop: AtomicBool::new(false),
            paused: AtomicBool::new(initially_paused),
            force_once: AtomicBool::new(false),
            no_cred_notified: AtomicBool::new(false),
            snapshot: Mutex::new(Snapshot {
                state: if initially_paused { "paused" } else { "connecting" },
                status_text: if initially_paused {
                    "已暂停自动守护".into()
                } else {
                    "正在初始化...".into()
                },
                paused: initially_paused,
                ..Default::default()
            }),
            on_snapshot: Mutex::new(None),
            on_notify: Mutex::new(None),
            on_idle_trim: Mutex::new(None),
            last_resume_ms: AtomicU64::new(0),
            ip_iface_handle: Mutex::new(0),
            ip_addr_handle: Mutex::new(0),
            worker: Mutex::new(None),
        })
    }

    pub fn set_callbacks(
        &self,
        on_snapshot: SnapshotCb,
        on_notify: NotifyCb,
        on_idle_trim: TrimCb,
    ) {
        *self.on_snapshot.lock().unwrap() = Some(on_snapshot);
        *self.on_notify.lock().unwrap() = Some(on_notify);
        *self.on_idle_trim.lock().unwrap() = Some(on_idle_trim);
    }

    pub fn start(self: &Arc<Self>) {
        // 1. Register zero-polling kernel WLAN push notifications
        let w_clone = Arc::clone(&self.wake);
        self.wlan.register_notifications(move |_code| {
            w_clone.wake_debounced_net(WakeReason::WlanEvent);
        });

        // 2. Register zero-polling kernel IPv4 interface/address change notifications
        let raw_ctx = Arc::as_ptr(&self.wake) as *mut c_void;
        let mut h_if: HANDLE = ptr::null_mut();
        let rc1 = unsafe {
            NotifyIpInterfaceChange(AF_INET, Some(ip_iface_cb), raw_ctx, 0, &mut h_if)
        };
        if rc1 == 0 {
            *self.ip_iface_handle.lock().unwrap() = h_if as usize;
        }
        let mut h_ip: HANDLE = ptr::null_mut();
        let rc2 = unsafe {
            NotifyUnicastIpAddressChange(AF_INET, Some(unicast_ip_cb), raw_ctx, 0, &mut h_ip)
        };
        if rc2 == 0 {
            *self.ip_addr_handle.lock().unwrap() = h_ip as usize;
        }

        // 3. Start single dedicated lightweight monitor thread
        let me = Arc::clone(self);
        let jh = thread::Builder::new()
            .name("Monitor".into())
            .stack_size(256 * 1024) // Slim 256 KB thread stack instead of 2 MB default
            .spawn(move || me.run_loop())
            .expect("spawn monitor");
        *self.worker.lock().unwrap() = Some(jh);
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Release);
        self.wake.wake(WakeReason::Periodic);
        if let Some(jh) = self.worker.lock().unwrap().take() {
            let _ = jh.join();
        }
        let h_if = *self.ip_iface_handle.lock().unwrap();
        if h_if != 0 {
            unsafe { CancelMibChangeNotify2(h_if as HANDLE) };
            *self.ip_iface_handle.lock().unwrap() = 0;
        }
        let h_ip = *self.ip_addr_handle.lock().unwrap();
        if h_ip != 0 {
            unsafe { CancelMibChangeNotify2(h_ip as HANDLE) };
            *self.ip_addr_handle.lock().unwrap() = 0;
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        self.snapshot.lock().unwrap().clone()
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Acquire)
    }

    pub fn set_paused(&self, paused: bool, reason: &str) {
        self.paused.store(paused, Ordering::Release);
        self.storage.set_paused(paused);
        if paused {
            self.update_snap(|s| {
                s.state = "paused";
                s.paused = true;
                s.status_text = if reason.is_empty() {
                    "已暂停自动守护".into()
                } else {
                    reason.into()
                };
            });
            self.storage.record_event(
                "auth_pause",
                "已暂停",
                "",
                "",
                None,
                if reason.is_empty() { "用户手动暂停" } else { reason },
            );
        } else {
            self.update_snap(|s| {
                s.state = "connecting";
                s.paused = false;
                s.status_text = "正在恢复检测...".into();
            });
            self.wake.wake(WakeReason::Manual);
        }
    }

    pub fn trigger_manual_reconnect(&self) {
        self.paused.store(false, Ordering::Release);
        self.storage.set_paused(false);
        self.force_once.store(true, Ordering::Release);
        self.no_cred_notified.store(false, Ordering::Release);
        self.srun.invalidate_cache();
        self.storage
            .record_event("manual_reconnect", "已触发", "", "", None, "用户点击立即重连");
        self.update_snap(|s| {
            s.state = "connecting";
            s.paused = false;
            s.status_text = "正在手动重连...".into();
        });
        self.wake.wake(WakeReason::Manual);
    }

    pub fn trigger_logout(self: &Arc<Self>) {
        let me = Arc::clone(self);
        thread::Builder::new()
            .stack_size(192 * 1024)
            .spawn(move || {
                let cfg = me.storage.get_config();
                let res = me.srun.logout(
                    &cfg.portal_url,
                    &cfg.username,
                    &cfg.effective_domain(),
                    &cfg.ac_id,
                );
                me.storage.record_event(
                    "manual_logout",
                    if res.ok { "成功" } else { "失败" },
                    "",
                    &res.ip,
                    None,
                    &res.message,
                );
                me.set_paused(true, "已手动注销（守护已暂停）");
                me.update_snap(|s| {
                    s.portal_online = false;
                    s.last_error = if res.ok { String::new() } else { res.message.clone() };
                });
                me.notify("注销下线", &res.message, !res.ok);
            })
            .ok();
    }

    pub fn notify_config_changed(&self) {
        self.no_cred_notified.store(false, Ordering::Release);
        self.srun.invalidate_cache();
        self.wake.wake(WakeReason::ConfigChanged);
    }

    pub fn on_suspend(&self) {
        self.storage
            .record_event("system_suspend", "已休眠", "", "", None, "系统进入睡眠/待机");
    }

    pub fn on_resume(&self) {
        let now = unsafe { GetTickCount64() };
        let prev = self.last_resume_ms.load(Ordering::Relaxed);
        if now.saturating_sub(prev) < 3000 {
            return;
        }
        self.last_resume_ms.store(now, Ordering::Relaxed);
        self.srun.invalidate_cache();
        self.storage
            .record_event("system_wake", "已唤醒", "", "", None, "系统恢复运行，立即检测网络");
        self.wake.wake(WakeReason::SystemWake);
    }

    pub fn on_session_event(&self, kind: &str) {
        let (ev, desc) = if kind == "unlock" {
            ("session_unlock", "解锁屏幕，触发快速联网检查")
        } else {
            ("session_logon", "用户登录，触发联网检查")
        };
        self.storage.record_event(ev, "触发", "", "", None, desc);
        self.wake.wake(WakeReason::SessionUnlock);
    }

    pub fn on_shutdown(&self) {
        self.storage
            .record_event("system_shutdown", "关机/重启", "", "", None, "收到系统关机/重启事件");
    }

    fn update_snap<F: FnOnce(&mut Snapshot)>(&self, f: F) {
        let snap = {
            let mut g = self.snapshot.lock().unwrap();
            f(&mut g);
            g.paused = self.paused.load(Ordering::Acquire);
            g.clone()
        };
        if let Some(cb) = self.on_snapshot.lock().unwrap().as_ref() {
            cb(&snap);
        }
    }

    fn notify(&self, title: &str, msg: &str, warning: bool) {
        if !self.storage.get_config().show_notifications {
            return;
        }
        if let Some(cb) = self.on_notify.lock().unwrap().as_ref() {
            cb(title, msg, warning);
        }
    }

    fn trim_idle(&self) {
        if let Some(cb) = self.on_idle_trim.lock().unwrap().as_ref() {
            cb();
        }
    }

    fn run_loop(&self) {
        let mut last_online: Option<bool> = None;
        let mut last_ssid = String::new();
        let mut last_portal_poll = Instant::now() - Duration::from_secs(120);
        let mut backoff_sec: u32 = 3;
        let mut online_since = String::new();
        let mut trimmed_for_idle = false;
        let mut consecutive_auth_fails: u32 = 0;
        let mut recovery_stage: u8 = 0; // 0=normal(2 fails->toggle Wi-Fi), 1=post-toggle(1 fail->bounce SSID), 2=post-bounce

        while !self.stop.load(Ordering::Acquire) {
            let mask = self.wake.take_mask();
            let force = self.force_once.swap(false, Ordering::AcqRel);
            let is_wake = (mask & (1 << (WakeReason::SystemWake as u32))) != 0;
            let is_net_ev = (mask & ((1 << (WakeReason::WlanEvent as u32)) | (1 << (WakeReason::IpChange as u32)))) != 0;
            let is_boot_or_cfg = (mask & ((1 << (WakeReason::Boot as u32)) | (1 << (WakeReason::ConfigChanged as u32)) | (1 << (WakeReason::Manual as u32)))) != 0;

            if (mask & (1 << (WakeReason::Manual as u32))) != 0 {
                consecutive_auth_fails = 0;
                recovery_stage = 0;
            }
            if is_wake {
                // Short event-interruptible settle window — returns instantly once WLAN/IP fires
                let _ = self.wake.wait_ms(400);
                backoff_sec = 3;
                last_online = None;
                consecutive_auth_fails = 0;
                recovery_stage = 0;
            } else if is_net_ev {
                backoff_sec = 3;
            }

            let cfg = self.storage.get_config();
            let mut wait_ms = cfg.check_interval_sec.max(5) * 1000;

            if self.paused.load(Ordering::Acquire) && !force {
                let wifi = self.wlan.query_status();
                let (host, _) = parse_portal_host_port(&cfg.portal_url);
                let ip = get_local_ip_toward(&host);
                let (online, _) = self.srun.check_internet(1500);
                self.update_snap(|s| {
                    s.state = "paused";
                    s.status_text = format!(
                        "已暂停自动守护{}",
                        if online { "（当前可上网）" } else { "（当前未联网）" }
                    );
                    s.wifi_ssid = wifi.ssid;
                    s.wifi_signal = wifi.signal;
                    s.has_wifi = wifi.has_adapter;
                    if !ip.is_empty() || !s.portal_online {
                        s.local_ip = ip;
                    }
                    s.last_check_time = now_str();
                });
            } else {
                let next_ms = self.cycle(
                    &cfg,
                    force,
                    is_boot_or_cfg || is_wake || is_net_ev,
                    &mut last_online,
                    &mut last_ssid,
                    &mut last_portal_poll,
                    &mut backoff_sec,
                    &mut online_since,
                    &mut consecutive_auth_fails,
                    &mut recovery_stage,
                );
                if let Some(ms) = next_ms {
                    wait_ms = ms;
                }
            }

            // Trim unused working-set pages once when settling into steady idle (avoids periodic fault churn)
            if !trimmed_for_idle {
                self.trim_idle();
                trimmed_for_idle = true;
            } else if is_wake || is_net_ev {
                trimmed_for_idle = false;
            }
            let _ = self.wake.wait_ms(wait_ms);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn cycle(
        &self,
        cfg: &Config,
        force: bool,
        force_portal_poll: bool,
        last_online: &mut Option<bool>,
        last_ssid: &mut String,
        last_portal_poll: &mut Instant,
        backoff_sec: &mut u32,
        online_since: &mut String,
        consecutive_auth_fails: &mut u32,
        recovery_stage: &mut u8,
    ) -> Option<u32> {
        let (host, _) = parse_portal_host_port(&cfg.portal_url);
        let mut wifi = self.wlan.query_status();
        let mut local_ip = get_local_ip_toward(&host);

        if wifi.ssid != *last_ssid {
            *last_ssid = wifi.ssid.clone();
            self.srun.invalidate_cache(); // SSID changed -> re-detect AC_ID once
        }

        let is_ignored_wifi = cfg.ignored_wifis.iter().any(|i| i.trim() == wifi.ssid && !wifi.ssid.is_empty());

        // Optional force-campus-wifi mode (always target primary_wifi to avoid ping-ponging to backup SSID)
        let primary_trimmed = cfg.primary_wifi.trim();
        if cfg.wifi_enabled && cfg.force_campus_wifi && wifi.has_adapter && !primary_trimmed.is_empty() && wifi.ssid != primary_trimmed && !is_ignored_wifi {
            self.ensure_primary_wifi(cfg, primary_trimmed, &host);
            wifi = self.wlan.query_status();
            local_ip = get_local_ip_toward(&host);
        }

        // Step 1: fast probe on steady heartbeat; strict multi-step verify on boot/wake/manual/reconnect
        let (online, verify_summary, verified_portal) = if !force && *last_online == Some(true) && !force_portal_poll {
            let (fast_ok, _fast_detail) = self.srun.check_internet(1600);
            if fast_ok {
                (true, String::new(), None)
            } else {
                // Confirm with full multi-step verification before declaring disconnect (avoids single-CDN blip)
                let rep = self.srun.verify_real_connectivity(&cfg.portal_url, true, 1600);
                (rep.ok, rep.summary, Some(rep.user_info))
            }
        } else if !force {
            let rep = self.srun.verify_real_connectivity(&cfg.portal_url, true, 1600);
            (rep.ok, rep.summary, Some(rep.user_info))
        } else {
            (false, "手动触发重连与验证".into(), None)
        };
        let ts = now_str();
        if online && !force {
            if *last_online == Some(false) {
                self.storage.record_event("online", "已恢复", &wifi.ssid, &local_ip, None, &verify_summary);
                self.notify(
                    "网络已恢复（已核验）",
                    &format!("{} · {}", if wifi.ssid.is_empty() { "有线网络" } else { &wifi.ssid }, verify_summary),
                    false,
                );
            }
            if *last_online != Some(true) {
                *online_since = ts.clone();
            }
            *last_online = Some(true);
            *backoff_sec = 3;
            *consecutive_auth_fails = 0;
            *recovery_stage = 0;

            if let Some(info) = verified_portal {
                *last_portal_poll = Instant::now();
                if info.online && !info.domain.trim().is_empty() && cfg.effective_domain().is_empty() {
                    let detected = crate::srun::normalize_domain_suffix(&info.domain);
                    let mut updated = cfg.clone();
                    updated.domain = "__custom__".into();
                    updated.custom_domain = detected.clone();
                    self.storage.save_config(updated);
                    self.storage.record_event(
                        "settings_saved",
                        "自动识别",
                        &wifi.ssid,
                        &info.online_ip,
                        None,
                        &format!("已从当前在线会话自动识别运营商后缀: {}", detected),
                    );
                }
                self.update_snap(|s| {
                    s.portal_online = info.online;
                    if info.online {
                        s.portal_user = info.user_name;
                        s.portal_domain = info.domain;
                        s.portal_bytes_in = info.bytes_in;
                        s.portal_bytes_out = info.bytes_out;
                        s.portal_billing = info.billing_name;
                        if !info.online_ip.is_empty() {
                            s.local_ip = info.online_ip;
                        }
                    }
                });
            } else if last_portal_poll.elapsed() >= Duration::from_secs(90) {
                *last_portal_poll = Instant::now();
                let info = self.srun.get_user_info(&cfg.portal_url);
                if info.online && !info.domain.trim().is_empty() && cfg.effective_domain().is_empty() {
                    let detected = crate::srun::normalize_domain_suffix(&info.domain);
                    let mut updated = cfg.clone();
                    updated.domain = "__custom__".into();
                    updated.custom_domain = detected.clone();
                    self.storage.save_config(updated);
                    self.storage.record_event(
                        "settings_saved",
                        "自动识别",
                        &wifi.ssid,
                        &info.online_ip,
                        None,
                        &format!("已从当前在线会话自动识别运营商后缀: {}", detected),
                    );
                }
                self.update_snap(|s| {
                    s.portal_online = info.online;
                    if info.online {
                        s.portal_user = info.user_name;
                        s.portal_domain = info.domain;
                        s.portal_bytes_in = info.bytes_in;
                        s.portal_bytes_out = info.bytes_out;
                        s.portal_billing = info.billing_name;
                        if !info.online_ip.is_empty() {
                            s.local_ip = info.online_ip;
                        }
                    }
                });
            }

            self.update_snap(|s| {
                s.state = "online";
                s.status_text = "已联网（已通过真实性验证）".into();
                s.wifi_ssid = wifi.ssid;
                s.wifi_signal = wifi.signal;
                s.has_wifi = wifi.has_adapter;
                if !(s.portal_online && !s.local_ip.is_empty()) && !local_ip.is_empty() {
                    s.local_ip = local_ip;
                }
                s.last_check_time = ts;
                if !verify_summary.is_empty() {
                    s.last_verify = verify_summary;
                }
                s.last_error.clear();
                s.online_since = online_since.clone();
            });
            return None;
        }
        let probe_detail = verify_summary;

        // Offline!
        if *last_online != Some(false) {
            // Reset keep-alive socket immediately when kicked offline so retry opens a fresh TCP connection
            self.srun.reset_connection();
            self.storage.record_event(
                "disconnect",
                "已断网",
                &wifi.ssid,
                &local_ip,
                None,
                if force { "手动触发重连检查" } else { &probe_detail },
            );
        }
        *last_online = Some(false);
        online_since.clear();

        if !cfg.auto_reconnect && !force {
            self.update_snap(|s| {
                s.state = "offline";
                s.status_text = "已断网（自动重连已关闭）".into();
                s.wifi_ssid = wifi.ssid;
                s.wifi_signal = wifi.signal;
                s.has_wifi = wifi.has_adapter;
                s.local_ip = local_ip;
                s.last_check_time = ts;
                s.last_error = probe_detail;
            });
            return None;
        }

        self.update_snap(|s| {
            s.state = "connecting";
            s.status_text = "检测到断网，正在极速重连...".into();
            s.wifi_ssid = wifi.ssid.clone();
            s.wifi_signal = wifi.signal;
            s.has_wifi = wifi.has_adapter;
            s.local_ip = local_ip.clone();
            s.last_check_time = ts.clone();
            s.last_error = probe_detail.clone();
        });

        // Step 1: Turn Wi-Fi software radio back ON automatically if it was turned OFF
        let mut radio_turned_on = false;
        if cfg.wifi_enabled && wifi.has_adapter && (wifi.sw_radio_off || wifi.hw_radio_off) {
            match self.ensure_wifi_radio_on(&wifi.interface_guid) {
                Ok(turned_on) => {
                    if turned_on {
                        radio_turned_on = true;
                        wifi = self.wlan.query_status();
                        local_ip = get_local_ip_toward(&host);
                        // If no primary Wi-Fi is specified, give Windows AutoConfig a moment to connect
                        if primary_trimmed.is_empty() && !wifi.connected {
                            let deadline = Instant::now() + Duration::from_millis(3500);
                            while Instant::now() < deadline && !self.stop.load(Ordering::Acquire) {
                                let _ = self.wake.wait_ms(300);
                                wifi = self.wlan.query_status();
                                if wifi.connected {
                                    break;
                                }
                            }
                            local_ip = get_local_ip_toward(&host);
                        }
                    }
                }
                Err(msg) => {
                    self.storage.record_event("wifi_fail", "开关异常", "", "", None, &msg);
                    self.update_snap(|s| {
                        s.state = "offline";
                        s.status_text = msg.clone();
                        s.last_error = msg;
                    });
                    return Some(15_000);
                }
            }
        }

        // Step 2: Wi-Fi connect if needed (always prefer primary_wifi for authentication, never stay on bounce Wi-Fi)
        let need_wifi = cfg.wifi_enabled
            && wifi.has_adapter
            && !primary_trimmed.is_empty()
            && (!wifi.connected
                || (wifi.ssid != primary_trimmed && !is_ignored_wifi));
        if need_wifi {
            let (ok_w, new_ip) = self.ensure_primary_wifi(cfg, primary_trimmed, &host);
            wifi = self.wlan.query_status();
            local_ip = if !new_ip.is_empty() { new_ip } else { get_local_ip_toward(&host) };
            self.update_snap(|s| {
                s.wifi_ssid = wifi.ssid.clone();
                s.wifi_signal = wifi.signal;
                s.local_ip = local_ip.clone();
            });
            if !ok_w && !wifi.connected {
                let w = *backoff_sec;
                *backoff_sec = (*backoff_sec * 2).min(30);
                self.update_snap(|s| {
                    s.state = "offline";
                    s.status_text = format!("未连上校园网 Wi-Fi，{}s 后重试", w);
                });
                return Some(w * 1000);
            }
        } else if cfg.wifi_enabled && wifi.connected && is_ignored_wifi {
            self.storage.record_event("wifi_skip", "已跳过", &wifi.ssid, &local_ip, None, "当前 Wi-Fi 在忽略列表中");
        }

        // Strict re-verify after radio recovery / Wi-Fi association (in case MAC auth already granted real internet)
        if (need_wifi || radio_turned_on) && !force {
            let rep = self.srun.verify_real_connectivity(&cfg.portal_url, true, 1400);
            if rep.ok {
                *last_online = Some(true);
                *online_since = now_str();
                *backoff_sec = 3;
                *consecutive_auth_fails = 0;
                *recovery_stage = 0;
                self.storage.record_event("online", "已恢复", &wifi.ssid, &local_ip, None, &format!("连接 Wi-Fi 后直接联网；{}", rep.summary));
                self.update_snap(|s| {
                    s.state = "online";
                    s.status_text = "已联网（已通过真实性验证）".into();
                    s.last_verify = rep.summary;
                    s.last_error.clear();
                    s.online_since = online_since.clone();
                });
                self.notify("网络已恢复", &format!("已连接 {} 并通过真实联网验证", wifi.ssid), false);
                return None;
            }
        }

        // Step 2: Srun4k portal auth
        let password = self.storage.get_password();
        if cfg.portal_url.trim().is_empty() || cfg.username.trim().is_empty() || password.is_empty() {
            if !self.no_cred_notified.swap(true, Ordering::AcqRel) {
                self.notify("请先完成配置", "打开「账号与设置」填写认证网址、账号和密码即可自动重连", true);
            }
            self.update_snap(|s| {
                s.state = "offline";
                s.status_text = "未配置认证网址、账号或密码，请前往设置".into();
                s.last_error = "缺少必要配置".into();
            });
            return Some(20_000);
        }

        self.update_snap(|s| {
            s.state = "connecting";
            s.status_text = "正在提交深澜认证...".into();
        });
        let domain = cfg.effective_domain();
        let t0 = Instant::now();
        let res = self.srun.login(
            &cfg.portal_url,
            &cfg.username,
            &password,
            &domain,
            &cfg.ac_id,
            cfg.auto_detect_acid,
        );
        let elapsed_ms = t0.elapsed().as_millis() as u64;
        let used_ip = if !res.ip.is_empty() { res.ip.clone() } else { local_ip };

        if res.ok {
            // Strict post-login verification loop (double HTTP probes + real TLS handshake + portal check)
            self.update_snap(|s| {
                s.state = "connecting";
                s.status_text = "认证已提交，正在验证真实外网连通...".into();
            });
            let mut last_rep = self.srun.verify_real_connectivity(&cfg.portal_url, true, 1500);
            let mut tries = 1;
            while !last_rep.ok && tries < 3 && !self.stop.load(Ordering::Acquire) {
                let _ = self.wake.wait_ms(400);
                last_rep = self.srun.verify_real_connectivity(&cfg.portal_url, true, 1500);
                tries += 1;
            }
            let total_ms = t0.elapsed().as_millis() as u64;

            if last_rep.ok {
                let detail = format!(
                    "{} (AC_ID={}, 域={})；{}",
                    res.message,
                    res.ac_id,
                    if domain.is_empty() { "无" } else { &domain },
                    last_rep.summary
                );
                self.storage.record_event(
                    "auth_success",
                    "已验证",
                    &wifi.ssid,
                    &used_ip,
                    Some(total_ms),
                    &detail,
                );
                *last_online = Some(true);
                *backoff_sec = 3;
                *consecutive_auth_fails = 0;
                *recovery_stage = 0;
                *online_since = now_str();
                *last_portal_poll = Instant::now();
                let info = last_rep.user_info;
                self.update_snap(|s| {
                    s.state = "online";
                    s.status_text = "已联网（已通过真实性验证）".into();
                    s.local_ip = if info.online && !info.online_ip.is_empty() { info.online_ip.clone() } else { used_ip };
                    s.last_check_time = now_str();
                    s.last_verify = last_rep.summary;
                    s.last_error.clear();
                    s.online_since = online_since.clone();
                    if info.online {
                        s.portal_online = true;
                        s.portal_user = info.user_name;
                        s.portal_domain = info.domain;
                        s.portal_bytes_in = info.bytes_in;
                        s.portal_bytes_out = info.bytes_out;
                        s.portal_billing = info.billing_name;
                    }
                });
                self.notify(
                    "校园网已重连（已验证）",
                    &format!("Wi-Fi: {} | 认证+验证总耗时 {}ms", if wifi.ssid.is_empty() { "有线" } else { &wifi.ssid }, total_ms),
                    false,
                );
                return None;
            }

            // CRITICAL: Srun claimed OK, but real internet verification FAILED (zombie/fake-online session)!
            // Count this as a failed reconnect so the 2-fail backup-Wi-Fi bounce automatically heals it!
            *consecutive_auth_fails += 1;
            let attempt = *consecutive_auth_fails;
            let detail = format!(
                "第 {} 次重连验证未通过（门户返回 {}）：{}",
                attempt, res.message, last_rep.summary
            );
            self.srun.reset_connection();
            self.storage.record_event(
                "auth_fail",
                "验证失败",
                &wifi.ssid,
                &used_ip,
                Some(total_ms),
                &detail,
            );
            if let Some(next_ms) = self.try_escalated_recovery(
                cfg,
                &wifi,
                primary_trimmed,
                &host,
                attempt,
                consecutive_auth_fails,
                recovery_stage,
                backoff_sec,
            ) {
                return Some(next_ms);
            }
            let wait = 3;
            self.update_snap(|s| {
                s.state = "offline";
                s.status_text = format!("第 {} 次验证未通过，{}s 后重试", attempt, wait);
                s.last_verify = last_rep.summary;
                s.last_error = detail;
            });
            return Some(wait * 1000);
        }

        *consecutive_auth_fails += 1;
        let attempt = *consecutive_auth_fails;
        let detail = format!("第 {} 次重连失败 [{}] {}", attempt, res.code, res.message);
        self.storage.record_event(
            "auth_fail",
            "失败",
            &wifi.ssid,
            &used_ip,
            Some(elapsed_ms),
            &detail,
        );

        if is_fatal_auth_error(&res.code) {
            self.paused.store(true, Ordering::Release);
            self.storage.set_paused(true);
            self.storage.record_event(
                "auth_pause",
                "自动暂停",
                &wifi.ssid,
                &used_ip,
                None,
                &format!("避免重复失败锁号: {}", detail),
            );
            self.update_snap(|s| {
                s.state = "error";
                s.paused = true;
                s.status_text = format!("已暂停：{}", res.message);
                s.last_error = detail;
            });
            self.notify("自动重连已暂停", &format!("{}。请检查账号密码后恢复。", res.message), true);
            return None;
        }

        // Recovery ladder:
        // 1) After 2 consecutive failures: toggle Wi-Fi software radio OFF & back ON once
        // 2) If re-auth still fails: hop to backup Wi-Fi (no auth) and bounce back to primary_wifi
        if let Some(next_ms) = self.try_escalated_recovery(
            cfg,
            &wifi,
            primary_trimmed,
            &host,
            attempt,
            consecutive_auth_fails,
            recovery_stage,
            backoff_sec,
        ) {
            return Some(next_ms);
        }

        let wait = if res.code == "E2532" || res.code == "speed_limit_error" {
            11
        } else if attempt == 1 {
            3 // Fast 2nd attempt before triggering Wi-Fi bounce
        } else {
            let w = *backoff_sec;
            *backoff_sec = (*backoff_sec * 2).min(30);
            w
        };
        self.update_snap(|s| {
            s.state = "offline";
            s.status_text = format!("第 {} 次认证失败（{}），{}s 后重试", attempt, res.message, wait);
            s.last_error = detail;
        });
        Some(wait * 1000)
    }

    #[allow(clippy::too_many_arguments)]
    fn try_escalated_recovery(
        &self,
        cfg: &Config,
        wifi: &crate::wifi::WifiStatus,
        primary_trimmed: &str,
        host: &str,
        attempt: u32,
        consecutive_auth_fails: &mut u32,
        recovery_stage: &mut u8,
        backoff_sec: &mut u32,
    ) -> Option<u32> {
        if !cfg.wifi_enabled || !wifi.has_adapter {
            return None;
        }
        let mut toggle_just_failed = false;
        // Stage 0 -> after 2 failed attempts: toggle Wi-Fi OFF & back ON once
        if *recovery_stage == 0 && attempt >= 2 {
            *recovery_stage = 1;
            if self.cycle_wifi_radio(cfg, &wifi.interface_guid, primary_trimmed, host) {
                *consecutive_auth_fails = 0;
                self.srun.reset_connection();
                *backoff_sec = 3;
                self.update_snap(|s| {
                    s.state = "connecting";
                    s.status_text = "开关 Wi-Fi 刷新完成，立即重新认证并验证...".into();
                });
                return Some(600);
            }
            toggle_just_failed = true;
        }

        // Stage 1 -> after post-toggle re-auth fails (or toggle unavailable): bounce via backup Wi-Fi
        if *recovery_stage == 1 && (attempt >= 1 || toggle_just_failed) && !primary_trimmed.is_empty() {
            if let Some(bounce_ssid) = cfg
                .backup_wifis
                .iter()
                .map(|s| s.trim())
                .find(|s| !s.is_empty() && *s != primary_trimmed)
            {
                *consecutive_auth_fails = 0;
                *recovery_stage = 2;
                if self.bounce_wifi_to_refresh(cfg, bounce_ssid, primary_trimmed, host) {
                    self.srun.reset_connection();
                    *backoff_sec = 3;
                    self.update_snap(|s| {
                        s.state = "connecting";
                        s.status_text = format!("已从 {} 切回 {}，立即重新认证并验证...", bounce_ssid, primary_trimmed);
                    });
                    return Some(600);
                }
            } else {
                *recovery_stage = 0;
            }
        } else if *recovery_stage >= 2 && attempt >= 1 {
            *recovery_stage = 0;
        }
        None
    }

    fn cycle_wifi_radio(
        &self,
        cfg: &Config,
        guid: &crate::ffi::GUID,
        primary_ssid: &str,
        portal_host: &str,
    ) -> bool {
        self.storage.record_event(
            "wifi_bounce",
            "开关刷新",
            primary_ssid,
            "",
            None,
            "连续 2 次重连失败，先关闭再重新打开 Wi-Fi 刷新网卡会话",
        );
        self.update_snap(|s| {
            s.state = "connecting";
            s.status_text = "重连失败2次，正在关闭并重开 Wi-Fi 刷新...".into();
        });
        let t0 = Instant::now();
        match self.wlan.disable_software_radio(guid) {
            Ok(true) => {
                let off_deadline = Instant::now() + Duration::from_millis(2500);
                while Instant::now() < off_deadline && !self.stop.load(Ordering::Acquire) {
                    let rs = self.wlan.query_radio_state(guid);
                    if rs.query_ok && rs.any_sw_off {
                        break;
                    }
                    let _ = self.wake.wait_ms(200);
                }
                let _ = self.wake.wait_ms(900); // let AP drop stale association cleanly
            }
            Ok(false) => {
                // Already OFF — proceed directly to turning it back ON
            }
            Err(e) => {
                self.storage.record_event("wifi_fail", "开关失败", primary_ssid, "", None, &e);
                return false;
            }
        }

        // Always attempt to turn Wi-Fi back ON unconditionally (even if stop arrived mid-toggle)
        let on_res = self.ensure_wifi_radio_on(guid);
        if let Err(e) = on_res {
            self.storage.record_event("wifi_fail", "恢复开启失败", primary_ssid, "", None, &e);
            return false;
        }

        // Reconnect to primary_ssid (or let Windows AutoConfig reconnect when primary_ssid is empty)
        let (ok, ip, sig) = if !primary_ssid.is_empty() {
            self.update_snap(|s| {
                s.state = "connecting";
                s.status_text = format!("Wi-Fi 已重开，正在连接 {}...", primary_ssid);
            });
            self.connect_and_wait_ssid(
                guid,
                primary_ssid,
                portal_host,
                (cfg.wifi_wait_sec.max(6) as u64) * 1000,
                2500,
            )
        } else {
            let dl = Instant::now() + Duration::from_millis(4500);
            let mut got = (false, String::new(), 0);
            while Instant::now() < dl && !self.stop.load(Ordering::Acquire) {
                let st = self.wlan.query_status();
                if st.connected {
                    got = (true, get_local_ip_toward(portal_host), st.signal);
                    break;
                }
                let _ = self.wake.wait_ms(250);
            }
            got
        };
        let ms = t0.elapsed().as_millis() as u64;
        if ok {
            self.storage.record_event(
                "wifi_connect",
                "已重连",
                primary_ssid,
                &ip,
                Some(ms),
                &format!("开关 Wi-Fi 刷新后已重连 (信号 {}%)，准备重新认证", sig),
            );
            true
        } else {
            self.storage.record_event(
                "wifi_fail",
                "失败",
                primary_ssid,
                "",
                Some(ms),
                "开关 Wi-Fi 后重连超时",
            );
            false
        }
    }

    fn ensure_wifi_radio_on(&self, guid: &crate::ffi::GUID) -> Result<bool, String> {
        let rs = self.wlan.query_radio_state(guid);
        if !rs.query_ok {
            return Ok(false);
        }
        if !rs.any_sw_off {
            if rs.any_hw_off {
                return Err("无线网卡硬件开关已关闭，请开启物理/Fn Wi-Fi 开关".into());
            }
            return Ok(false);
        }
        self.storage.record_event(
            "wifi_radio_on",
            "开启中",
            "",
            "",
            None,
            "检测到 Wi-Fi 已关闭，正在自动重新打开...",
        );
        self.update_snap(|s| {
            s.state = "connecting";
            s.status_text = "检测到 Wi-Fi 已关闭，正在自动开启...".into();
        });
        let t0 = Instant::now();
        let turned_on = self.wlan.enable_software_radio(guid)?;
        if !turned_on {
            return Ok(false);
        }
        // Wait up to 4.5s for driver/service to report radio back ON
        let deadline = Instant::now() + Duration::from_millis(4500);
        let mut ready = false;
        let mut hw_still_off = false;
        while Instant::now() < deadline && !self.stop.load(Ordering::Acquire) {
            let cur = self.wlan.query_radio_state(guid);
            if cur.query_ok && !cur.any_sw_off {
                hw_still_off = cur.any_hw_off;
                ready = true;
                break;
            }
            let _ = self.wake.wait_ms(250);
        }
        let ms = t0.elapsed().as_millis() as u64;
        if !ready {
            return Err("Wi-Fi 开关未能恢复（可能开启了飞行模式或被系统阻止）".into());
        }
        if hw_still_off {
            return Err("Wi-Fi 软件开关已打开，但无线网卡硬件开关仍关闭".into());
        }
        let _ = self.wake.wait_ms(450); // brief settle before connect scan
        self.storage.record_event(
            "wifi_radio_on",
            "已开启",
            "",
            "",
            Some(ms),
            "Wi-Fi 开关已自动恢复",
        );
        Ok(true)
    }

    fn connect_and_wait_ssid(
        &self,
        guid: &crate::ffi::GUID,
        target_ssid: &str,
        portal_host: &str,
        timeout_ms: u64,
        wait_for_ip_ms: u64,
    ) -> (bool, String, u32) {
        let cur = self.wlan.query_status();
        if !(cur.connected && cur.ssid == target_ssid) {
            if let Err(e) = self.wlan.connect_profile(guid, target_ssid) {
                // Retry once shortly if adapter just woke up from radio-off (code 21/5023)
                if e.contains("code=21)") || e.contains("code=5023)") {
                    let _ = self.wake.wait_ms(600);
                    if let Err(e2) = self.wlan.connect_profile(guid, target_ssid) {
                        self.storage.record_event("wifi_fail", "失败", target_ssid, "", None, &e2);
                        return (false, String::new(), 0);
                    }
                } else {
                    self.storage.record_event("wifi_fail", "失败", target_ssid, "", None, &e);
                    return (false, String::new(), 0);
                }
            }
        }
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        let mut connected_at: Option<Instant> = None;
        while Instant::now() < deadline && !self.stop.load(Ordering::Acquire) {
            let st = self.wlan.query_status();
            if st.connected && st.ssid == target_ssid {
                let ip = get_local_ip_toward(portal_host);
                if !ip.is_empty() {
                    return (true, ip, st.signal);
                }
                let start_wait = *connected_at.get_or_insert_with(Instant::now);
                // Don't hang forever if TUN proxy masks local IP; proceed so get_challenge fills client_ip
                if start_wait.elapsed().as_millis() as u64 >= wait_for_ip_ms {
                    return (true, String::new(), st.signal);
                }
            }
            let _ = self.wake.wait_ms(250);
        }
        (false, String::new(), 0)
    }

    fn ensure_primary_wifi(&self, cfg: &Config, primary_ssid: &str, portal_host: &str) -> (bool, String) {
        let st_init = self.wlan.query_status();
        if st_init.has_adapter && (st_init.sw_radio_off || st_init.hw_radio_off) {
            if let Err(msg) = self.ensure_wifi_radio_on(&st_init.interface_guid) {
                self.storage.record_event("wifi_fail", "开关异常", primary_ssid, "", None, &msg);
                return (false, String::new());
            }
        }
        let saved = self.wlan.list_saved_profiles();
        if !saved.is_empty() && !saved.iter().any(|p| p == primary_ssid) {
            // Fall back to configured candidates only if primary profile doesn't exist
            return self.ensure_campus_wifi(cfg, portal_host);
        }
        self.update_snap(|s| {
            s.state = "connecting";
            s.status_text = format!("正在连接 Wi-Fi: {}...", primary_ssid);
        });
        let t0 = Instant::now();
        let (ok, ip, sig) = self.connect_and_wait_ssid(
            &st_init.interface_guid,
            primary_ssid,
            portal_host,
            (cfg.wifi_wait_sec.max(4) as u64) * 1000,
            2500,
        );
        let ms = t0.elapsed().as_millis() as u64;
        if ok {
            self.storage.record_event(
                "wifi_connect",
                "成功",
                primary_ssid,
                &ip,
                Some(ms),
                &format!("已连接 {} (信号 {}%)", primary_ssid, sig),
            );
            (true, ip)
        } else {
            self.storage.record_event("wifi_fail", "失败", primary_ssid, "", Some(ms), "连接超时");
            (false, String::new())
        }
    }

    /// Hop to `bounce_ssid` without authenticating, then switch right back to `primary_ssid`
    /// so the campus AC/DHCP drops any stale kicked session.
    fn bounce_wifi_to_refresh(
        &self,
        cfg: &Config,
        bounce_ssid: &str,
        primary_ssid: &str,
        portal_host: &str,
    ) -> bool {
        let saved = self.wlan.list_saved_profiles();
        if !saved.is_empty() && !saved.iter().any(|p| p == bounce_ssid) {
            self.storage.record_event(
                "wifi_fail",
                "跳过刷新",
                bounce_ssid,
                "",
                None,
                &format!("系统未保存 {} 配置，无法切换刷新", bounce_ssid),
            );
            return false;
        }
        let st_init = self.wlan.query_status();
        self.storage.record_event(
            "wifi_bounce",
            "切换刷新",
            bounce_ssid,
            "",
            None,
            &format!("连续 2 次重连失败，先切换至 {}（不认证），再切回 {}", bounce_ssid, primary_ssid),
        );
        self.update_snap(|s| {
            s.state = "connecting";
            s.status_text = format!("重连失败2次，正在切换至 {} 刷新会话...", bounce_ssid);
        });

        let t0 = Instant::now();
        let (ok_hop, _, _) = self.connect_and_wait_ssid(
            &st_init.interface_guid,
            bounce_ssid,
            portal_host,
            6000,
            600,
        );
        if ok_hop {
            // Brief settle on backup Wi-Fi so AC clears previous AP/session binding — never authenticate on it
            let _ = self.wake.wait_ms(1200);
        }

        self.update_snap(|s| {
            s.state = "connecting";
            s.status_text = format!("正在切回 {} ...", primary_ssid);
        });
        let (ok_back, ip_back, sig_back) = self.connect_and_wait_ssid(
            &st_init.interface_guid,
            primary_ssid,
            portal_host,
            (cfg.wifi_wait_sec.max(6) as u64) * 1000,
            2500,
        );
        let ms = t0.elapsed().as_millis() as u64;
        if ok_back {
            self.storage.record_event(
                "wifi_connect",
                "已切回",
                primary_ssid,
                &ip_back,
                Some(ms),
                &format!("已从 {} 切回 {} (信号 {}%)，准备重新认证", bounce_ssid, primary_ssid, sig_back),
            );
            true
        } else {
            self.storage.record_event(
                "wifi_fail",
                "失败",
                primary_ssid,
                "",
                Some(ms),
                &format!("切回 {} 超时", primary_ssid),
            );
            false
        }
    }

    fn ensure_campus_wifi(&self, cfg: &Config, portal_host: &str) -> (bool, String) {
        let candidates = self.wlan.pick_candidates(&cfg.primary_wifi, &cfg.backup_wifis);
        if candidates.is_empty() {
            self.storage.record_event(
                "wifi_fail",
                "失败",
                "",
                "",
                None,
                &format!("未找到已保存的目标 Wi-Fi 配置文件: {}", cfg.primary_wifi),
            );
            return (false, String::new());
        }
        let st_init = self.wlan.query_status();
        let timeout_ms = (cfg.wifi_wait_sec.max(4) as u64) * 1000;

        for ssid in candidates {
            self.update_snap(|s| {
                s.state = "connecting";
                s.status_text = format!("正在原生连接 Wi-Fi: {}...", ssid);
            });
            let t0 = Instant::now();
            if let Err(e) = self.wlan.connect_profile(&st_init.interface_guid, &ssid) {
                self.storage.record_event("wifi_fail", "失败", &ssid, "", Some(t0.elapsed().as_millis() as u64), &e);
                continue;
            }
            // Event-driven wait: wakes the millisecond WLAN association OR DHCP finishes!
            let deadline = Instant::now() + Duration::from_millis(timeout_ms);
            while Instant::now() < deadline && !self.stop.load(Ordering::Acquire) {
                let st = self.wlan.query_status();
                if st.connected && st.ssid == ssid {
                    let ip = get_local_ip_toward(portal_host);
                    if !ip.is_empty() && !ip.starts_with("169.254.") {
                        let ms = t0.elapsed().as_millis() as u64;
                        self.storage.record_event(
                            "wifi_connect",
                            "成功",
                            &ssid,
                            &ip,
                            Some(ms),
                            &format!("已连接 {} (信号 {}%)", ssid, st.signal),
                        );
                        return (true, ip);
                    }
                }
                let _ = self.wake.wait_ms(250);
            }
            let ms = t0.elapsed().as_millis() as u64;
            self.storage.record_event("wifi_fail", "失败", &ssid, "", Some(ms), "连接或获取 IP 超时");
        }
        (false, String::new())
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        let h_if = *self.ip_iface_handle.lock().unwrap();
        if h_if != 0 {
            unsafe { CancelMibChangeNotify2(h_if as HANDLE) };
        }
        let h_ip = *self.ip_addr_handle.lock().unwrap();
        if h_ip != 0 {
            unsafe { CancelMibChangeNotify2(h_ip as HANDLE) };
        }
    }
}
