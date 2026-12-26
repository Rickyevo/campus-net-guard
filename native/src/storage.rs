//! Thread-safe persistent config, DPAPI password, stats, append-only JSONL history, and CSV export.

use crate::constants::{event_label, DEFAULT_AC_ID, DEFAULT_PORTAL_URL, DEFAULT_PRIMARY_WIFI};
use crate::crypto::{dpapi_protect, dpapi_unprotect};
use crate::ffi::{self, GetLocalTime, MoveFileExW, MOVEFILE_REPLACE_EXISTING, SYSTEMTIME};
use crate::json::{self, Json};
use std::collections::BTreeMap;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct Config {
    pub portal_url: String,
    pub username: String,
    pub password_dpapi: String,
    pub remember_password: bool,
    pub domain: String,
    pub custom_domain: String,
    pub ac_id: String,
    pub auto_detect_acid: bool,
    pub wifi_enabled: bool,
    pub primary_wifi: String,
    pub backup_wifis: Vec<String>,
    pub ignored_wifis: Vec<String>,
    pub force_campus_wifi: bool,
    pub check_interval_sec: u32,
    pub wifi_wait_sec: u32,
    pub auto_reconnect: bool,
    pub start_minimized: bool,
    pub show_notifications: bool,
    pub max_history_records: usize,
    pub paused: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            portal_url: DEFAULT_PORTAL_URL.to_string(),
            username: String::new(),
            password_dpapi: String::new(),
            remember_password: true,
            domain: String::new(),
            custom_domain: String::new(),
            ac_id: DEFAULT_AC_ID.to_string(),
            auto_detect_acid: true,
            wifi_enabled: true,
            primary_wifi: DEFAULT_PRIMARY_WIFI.to_string(),
            backup_wifis: Vec::new(),
            ignored_wifis: Vec::new(),
            force_campus_wifi: false,
            check_interval_sec: 30, // Longer default because kernel events catch drops in <5ms
            wifi_wait_sec: 12,
            auto_reconnect: true,
            start_minimized: true,
            show_notifications: true,
            max_history_records: 5000,
            paused: false,
        }
    }
}

impl Config {
    pub fn effective_domain(&self) -> String {
        if self.domain == "__custom__" {
            let mut d = self.custom_domain.trim().to_string();
            if !d.is_empty() && !d.starts_with('@') {
                d.insert(0, '@');
            }
            d
        } else {
            self.domain.trim().to_string()
        }
    }

    fn from_json(j: &Json) -> Self {
        let mut c = Self::default();
        if let Some(s) = j.get("portal_url").and_then(|v| v.as_str()) {
            c.portal_url = s.to_string();
        }
        if let Some(s) = j.get("username").and_then(|v| v.as_str()) {
            c.username = s.to_string();
        }
        if let Some(s) = j.get("password_dpapi").and_then(|v| v.as_str()) {
            c.password_dpapi = s.to_string();
        }
        if let Some(b) = j.get("remember_password").and_then(|v| v.as_bool()) {
            c.remember_password = b;
        }
        if let Some(s) = j.get("domain").and_then(|v| v.as_str()) {
            c.domain = s.to_string();
        }
        if let Some(s) = j.get("custom_domain").and_then(|v| v.as_str()) {
            c.custom_domain = s.to_string();
        }
        if let Some(s) = j.get("ac_id").and_then(|v| v.as_str()) {
            c.ac_id = s.to_string();
        }
        if let Some(b) = j.get("auto_detect_acid").and_then(|v| v.as_bool()) {
            c.auto_detect_acid = b;
        }
        if let Some(b) = j.get("wifi_enabled").and_then(|v| v.as_bool()) {
            c.wifi_enabled = b;
        }
        if let Some(s) = j.get("primary_wifi").and_then(|v| v.as_str()) {
            c.primary_wifi = s.to_string();
        }
        if let Some(arr) = j.get("backup_wifis") {
            c.backup_wifis = arr.as_string_vec();
        }
        if let Some(arr) = j.get("ignored_wifis") {
            c.ignored_wifis = arr.as_string_vec();
        }
        if let Some(b) = j.get("force_campus_wifi").and_then(|v| v.as_bool()) {
            c.force_campus_wifi = b;
        }
        if let Some(n) = j.get("check_interval_sec").and_then(|v| v.as_i64()) {
            c.check_interval_sec = n.clamp(5, 600) as u32;
        }
        if let Some(n) = j.get("wifi_wait_sec").and_then(|v| v.as_i64()) {
            c.wifi_wait_sec = n.clamp(4, 60) as u32;
        }
        if let Some(b) = j.get("auto_reconnect").and_then(|v| v.as_bool()) {
            c.auto_reconnect = b;
        }
        if let Some(b) = j.get("start_minimized").and_then(|v| v.as_bool()) {
            c.start_minimized = b;
        }
        if let Some(b) = j.get("show_notifications").and_then(|v| v.as_bool()) {
            c.show_notifications = b;
        }
        if let Some(n) = j.get("max_history_records").and_then(|v| v.as_i64()) {
            c.max_history_records = n.clamp(200, 50000) as usize;
        }
        if let Some(b) = j.get("paused").and_then(|v| v.as_bool()) {
            c.paused = b;
        }
        c
    }

    fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert("portal_url".into(), Json::Str(self.portal_url.clone()));
        m.insert("username".into(), Json::Str(self.username.clone()));
        m.insert("password_dpapi".into(), Json::Str(self.password_dpapi.clone()));
        m.insert("remember_password".into(), Json::Bool(self.remember_password));
        m.insert("domain".into(), Json::Str(self.domain.clone()));
        m.insert("custom_domain".into(), Json::Str(self.custom_domain.clone()));
        m.insert("ac_id".into(), Json::Str(self.ac_id.clone()));
        m.insert("auto_detect_acid".into(), Json::Bool(self.auto_detect_acid));
        m.insert("wifi_enabled".into(), Json::Bool(self.wifi_enabled));
        m.insert("primary_wifi".into(), Json::Str(self.primary_wifi.clone()));
        m.insert(
            "backup_wifis".into(),
            Json::Arr(self.backup_wifis.iter().map(|s| Json::Str(s.clone())).collect()),
        );
        m.insert(
            "ignored_wifis".into(),
            Json::Arr(self.ignored_wifis.iter().map(|s| Json::Str(s.clone())).collect()),
        );
        m.insert("force_campus_wifi".into(), Json::Bool(self.force_campus_wifi));
        m.insert("check_interval_sec".into(), Json::Num(self.check_interval_sec as f64));
        m.insert("wifi_wait_sec".into(), Json::Num(self.wifi_wait_sec as f64));
        m.insert("auto_reconnect".into(), Json::Bool(self.auto_reconnect));
        m.insert("start_minimized".into(), Json::Bool(self.start_minimized));
        m.insert("show_notifications".into(), Json::Bool(self.show_notifications));
        m.insert("max_history_records".into(), Json::Num(self.max_history_records as f64));
        m.insert("paused".into(), Json::Bool(self.paused));
        Json::Obj(m)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Stats {
    pub app_starts: u64,
    pub system_wakes: u64,
    pub disconnect_count: u64,
    pub wifi_reconnects: u64,
    pub auth_successes: u64,
    pub auth_failures: u64,
    pub last_start_time: String,
    pub last_wake_time: String,
    pub last_shutdown_time: String,
    pub last_success_time: String,
    pub last_disconnect_time: String,
}

impl Stats {
    fn from_json(j: &Json) -> Self {
        Self {
            app_starts: j.get("app_starts").and_then(|v| v.as_u64()).unwrap_or(0),
            system_wakes: j.get("system_wakes").and_then(|v| v.as_u64()).unwrap_or(0),
            disconnect_count: j.get("disconnect_count").and_then(|v| v.as_u64()).unwrap_or(0),
            wifi_reconnects: j.get("wifi_reconnects").and_then(|v| v.as_u64()).unwrap_or(0),
            auth_successes: j.get("auth_successes").and_then(|v| v.as_u64()).unwrap_or(0),
            auth_failures: j.get("auth_failures").and_then(|v| v.as_u64()).unwrap_or(0),
            last_start_time: j.get("last_start_time").and_then(|v| v.as_str()).unwrap_or("").into(),
            last_wake_time: j.get("last_wake_time").and_then(|v| v.as_str()).unwrap_or("").into(),
            last_shutdown_time: j.get("last_shutdown_time").and_then(|v| v.as_str()).unwrap_or("").into(),
            last_success_time: j.get("last_success_time").and_then(|v| v.as_str()).unwrap_or("").into(),
            last_disconnect_time: j.get("last_disconnect_time").and_then(|v| v.as_str()).unwrap_or("").into(),
        }
    }

    fn to_json(&self) -> Json {
        let mut m = BTreeMap::new();
        m.insert("app_starts".into(), Json::Num(self.app_starts as f64));
        m.insert("system_wakes".into(), Json::Num(self.system_wakes as f64));
        m.insert("disconnect_count".into(), Json::Num(self.disconnect_count as f64));
        m.insert("wifi_reconnects".into(), Json::Num(self.wifi_reconnects as f64));
        m.insert("auth_successes".into(), Json::Num(self.auth_successes as f64));
        m.insert("auth_failures".into(), Json::Num(self.auth_failures as f64));
        m.insert("last_start_time".into(), Json::Str(self.last_start_time.clone()));
        m.insert("last_wake_time".into(), Json::Str(self.last_wake_time.clone()));
        m.insert("last_shutdown_time".into(), Json::Str(self.last_shutdown_time.clone()));
        m.insert("last_success_time".into(), Json::Str(self.last_success_time.clone()));
        m.insert("last_disconnect_time".into(), Json::Str(self.last_disconnect_time.clone()));
        Json::Obj(m)
    }
}

#[derive(Debug, Clone)]
pub struct HistoryRecord {
    pub time: String,
    pub event: String,
    pub label: String,
    pub result: String,
    pub wifi: String,
    pub ip: String,
    pub duration_ms: String,
    pub detail: String,
}

pub fn now_str() -> String {
    let mut st = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut st) };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
    )
}

pub fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub fn format_bytes(bytes: u64) -> String {
    let mut val = bytes as f64;
    for unit in ["B", "KB", "MB", "GB", "TB"] {
        if val < 1000.0 || unit == "TB" {
            return if unit == "B" {
                format!("{} B", bytes)
            } else {
                format!("{:.2} {}", val, unit)
            };
        }
        val /= 1000.0;
    }
    format!("{} B", bytes)
}

pub fn get_data_dir() -> PathBuf {
    let base = env::var("LOCALAPPDATA")
        .or_else(|_| env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    let p = PathBuf::from(base).join("CampusReconnect");
    let _ = fs::create_dir_all(&p);
    p
}

fn atomic_write(path: &Path, contents: &str) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("tmp");
    if fs::write(&tmp, contents.as_bytes()).is_ok() {
        let src_w = ffi::to_wide(&tmp.to_string_lossy());
        let dst_w = ffi::to_wide(&path.to_string_lossy());
        unsafe {
            MoveFileExW(src_w.as_ptr(), dst_w.as_ptr(), MOVEFILE_REPLACE_EXISTING);
        }
    }
}

struct Inner {
    config: Config,
    stats: Stats,
    writes_since_trim: u32,
}

pub struct Storage {
    pub data_dir: PathBuf,
    config_file: PathBuf,
    history_file: PathBuf,
    stats_file: PathBuf,
    log_file: PathBuf,
    inner: Mutex<Inner>,
}

impl Storage {
    pub fn new(custom_dir: Option<PathBuf>) -> Self {
        let data_dir = custom_dir.unwrap_or_else(get_data_dir);
        let _ = fs::create_dir_all(&data_dir);
        let config_file = data_dir.join("config.json");
        let history_file = data_dir.join("history.jsonl");
        let stats_file = data_dir.join("stats.json");
        let log_file = data_dir.join("app.log");

        let config = fs::read_to_string(&config_file)
            .ok()
            .and_then(|s| json::parse(&s).ok())
            .map(|j| Config::from_json(&j))
            .unwrap_or_default();

        let stats = fs::read_to_string(&stats_file)
            .ok()
            .and_then(|s| json::parse(&s).ok())
            .map(|j| Stats::from_json(&j))
            .unwrap_or_default();

        Self {
            data_dir,
            config_file,
            history_file,
            stats_file,
            log_file,
            inner: Mutex::new(Inner {
                config,
                stats,
                writes_since_trim: 0,
            }),
        }
    }

    pub fn get_config(&self) -> Config {
        self.inner.lock().unwrap().config.clone()
    }

    pub fn save_config(&self, cfg: Config) {
        let text = cfg.to_json().to_string_pretty();
        let mut g = self.inner.lock().unwrap();
        g.config = cfg;
        atomic_write(&self.config_file, &text);
    }

    pub fn set_paused(&self, paused: bool) {
        let mut g = self.inner.lock().unwrap();
        g.config.paused = paused;
        let text = g.config.to_json().to_string_pretty();
        atomic_write(&self.config_file, &text);
    }

    pub fn set_password(&self, plaintext: &str, remember: bool) {
        let token = if remember && !plaintext.is_empty() {
            dpapi_protect(plaintext).unwrap_or_default()
        } else {
            String::new()
        };
        let mut g = self.inner.lock().unwrap();
        g.config.remember_password = remember;
        g.config.password_dpapi = token;
        let text = g.config.to_json().to_string_pretty();
        atomic_write(&self.config_file, &text);
    }

    pub fn get_password(&self) -> String {
        let token = self.inner.lock().unwrap().config.password_dpapi.clone();
        if token.is_empty() {
            return String::new();
        }
        dpapi_unprotect(&token).unwrap_or_default()
    }

    pub fn get_stats(&self) -> Stats {
        self.inner.lock().unwrap().stats.clone()
    }

    pub fn record_event(
        &self,
        event: &str,
        result: &str,
        wifi: &str,
        ip: &str,
        duration_ms: Option<u64>,
        detail: &str,
    ) {
        let ts = now_str();
        let label = event_label(event);
        let mut m = BTreeMap::new();
        m.insert("time".into(), Json::Str(ts.clone()));
        m.insert("epoch".into(), Json::Num((now_epoch() * 1000.0).round() / 1000.0));
        m.insert("event".into(), Json::Str(event.to_string()));
        m.insert("label".into(), Json::Str(label.to_string()));
        m.insert("result".into(), Json::Str(result.to_string()));
        m.insert("wifi".into(), Json::Str(wifi.to_string()));
        m.insert("ip".into(), Json::Str(ip.to_string()));
        m.insert(
            "duration_ms".into(),
            match duration_ms {
                Some(d) => Json::Num(d as f64),
                None => Json::Str(String::new()),
            },
        );
        m.insert("detail".into(), Json::Str(detail.to_string()));
        let line = format!("{}\n", Json::Obj(m).to_string_compact());

        let mut log_line = format!("{} [{}] {}", ts, label, result);
        if !wifi.is_empty() {
            log_line.push_str(" | Wi-Fi=");
            log_line.push_str(wifi);
        }
        if !ip.is_empty() {
            log_line.push_str(" | IP=");
            log_line.push_str(ip);
        }
        if let Some(d) = duration_ms {
            log_line.push_str(&format!(" | {}ms", d));
        }
        if !detail.is_empty() {
            log_line.push_str(" | ");
            log_line.push_str(detail);
        }
        log_line.push('\n');

        let mut g = self.inner.lock().unwrap();
        let mut stats_changed = true;
        match event {
            "app_start" => {
                g.stats.app_starts += 1;
                g.stats.last_start_time = ts;
            }
            "system_wake" => {
                g.stats.system_wakes += 1;
                g.stats.last_wake_time = ts;
            }
            "system_shutdown" => {
                g.stats.last_shutdown_time = ts;
            }
            "disconnect" => {
                g.stats.disconnect_count += 1;
                g.stats.last_disconnect_time = ts;
            }
            "wifi_connect" => {
                g.stats.wifi_reconnects += 1;
            }
            "auth_success" => {
                g.stats.auth_successes += 1;
                g.stats.last_success_time = ts;
            }
            "auth_fail" => {
                g.stats.auth_failures += 1;
            }
            _ => stats_changed = false,
        }
        if stats_changed {
            atomic_write(&self.stats_file, &g.stats.to_json().to_string_pretty());
        }

        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&self.history_file) {
            let _ = f.write_all(line.as_bytes());
        }
        self.write_log_locked(&log_line);

        g.writes_since_trim += 1;
        if g.writes_since_trim >= 64 {
            g.writes_since_trim = 0;
            let max_rows = g.config.max_history_records;
            self.trim_history_locked(max_rows);
        }
    }

    fn write_log_locked(&self, line: &str) {
        if let Ok(meta) = fs::metadata(&self.log_file) {
            if meta.len() > 2 * 1024 * 1024 {
                let bak = self.data_dir.join("app.log.1");
                let _ = fs::remove_file(&bak);
                let _ = fs::rename(&self.log_file, &bak);
            }
        }
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&self.log_file) {
            let _ = f.write_all(line.as_bytes());
        }
    }

    fn trim_history_locked(&self, max_rows: usize) {
        if max_rows == 0 {
            return;
        }
        let Ok(meta) = fs::metadata(&self.history_file) else {
            return;
        };
        if meta.len() < (max_rows as u64) * 160 {
            return;
        }
        if let Ok(text) = fs::read_to_string(&self.history_file) {
            let lines: Vec<&str> = text.lines().collect();
            if lines.len() > max_rows {
                let keep = &lines[lines.len() - max_rows..];
                let mut out = keep.join("\n");
                out.push('\n');
                atomic_write(&self.history_file, &out);
            }
        }
    }

    pub fn load_history(&self, limit: usize, filter: &[&str]) -> Vec<HistoryRecord> {
        let _g = self.inner.lock().unwrap();
        let Ok(text) = fs::read_to_string(&self.history_file) else {
            return Vec::new();
        };
        let mut rows = Vec::new();
        for line in text.lines().rev() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Ok(j) = json::parse(trimmed) else {
                continue;
            };
            let ev = j.get("event").and_then(|v| v.as_str()).unwrap_or("");
            if !filter.is_empty() && !filter.contains(&ev) {
                continue;
            }
            let dur = match j.get("duration_ms") {
                Some(Json::Num(n)) => format!("{}", *n as u64),
                Some(Json::Str(s)) => s.clone(),
                _ => String::new(),
            };
            rows.push(HistoryRecord {
                time: j.get("time").and_then(|v| v.as_str()).unwrap_or("").into(),
                event: ev.into(),
                label: j
                    .get("label")
                    .and_then(|v| v.as_str())
                    .unwrap_or_else(|| event_label(ev))
                    .into(),
                result: j.get("result").and_then(|v| v.as_str()).unwrap_or("").into(),
                wifi: j.get("wifi").and_then(|v| v.as_str()).unwrap_or("").into(),
                ip: j.get("ip").and_then(|v| v.as_str()).unwrap_or("").into(),
                duration_ms: dur,
                detail: j.get("detail").and_then(|v| v.as_str()).unwrap_or("").into(),
            });
            if limit > 0 && rows.len() >= limit {
                break;
            }
        }
        rows
    }

    pub fn clear_history(&self) {
        let _g = self.inner.lock().unwrap();
        let _ = fs::write(&self.history_file, b"");
    }

    pub fn export_csv(&self, path: &Path) -> Result<usize, String> {
        let rows = self.load_history(0, &[]);
        let mut out = String::with_capacity(rows.len() * 96 + 64);
        out.push('\u{FEFF}');
        out.push_str("时间,事件类型,事件说明,结果,Wi-Fi,IP地址,耗时(ms),详细信息\r\n");
        let esc = |s: &str| -> String {
            if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s.to_string()
            }
        };
        for r in &rows {
            out.push_str(&format!(
                "{},{},{},{},{},{},{},{}\r\n",
                esc(&r.time),
                esc(&r.event),
                esc(&r.label),
                esc(&r.result),
                esc(&r.wifi),
                esc(&r.ip),
                esc(&r.duration_ms),
                esc(&r.detail),
            ));
        }
        fs::write(path, out.as_bytes()).map_err(|e| e.to_string())?;
        Ok(rows.len())
    }
}
