//! Ultra-low-latency WinHTTP keep-alive client for Srun4k portal + captive probes.

use crate::constants::{translate_srun_code, CONNECTIVITY_PROBES};
use crate::crypto::{build_chksum, build_srun_info, hmac_md5_hex};
use crate::ffi::{
    self, closesocket, connect, getsockname, socket, WinHttpCloseHandle, WinHttpConnect,
    WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
    WinHttpSetTimeouts, WSAStartup, AF_INET, HINTERNET, IPPROTO_UDP, SOCKADDR_IN, SOCK_DGRAM,
    WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_DISABLE_REDIRECTS, WINHTTP_FLAG_REFRESH,
    WINHTTP_FLAG_SECURE, WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE, WSADATA,
};
use crate::json::{self, Json};
use std::ffi::c_void;
use std::ptr;
use std::sync::{Mutex, Once};
use std::time::{SystemTime, UNIX_EPOCH};

static WSA_INIT: Once = Once::new();

pub fn is_valid_campus_ip(ip: &str) -> bool {
    if ip.is_empty() {
        return false;
    }
    // Reject loopback, APIPA, and Clash/Mihomo fake-IP TUN ranges (198.18.0.0/15)
    !(ip.starts_with("127.")
        || ip.starts_with("169.254.")
        || ip.starts_with("198.18.")
        || ip.starts_with("198.19.")
        || ip == "0.0.0.0")
}

pub fn get_local_ip_toward(host_ipv4: &str) -> String {
    WSA_INIT.call_once(|| unsafe {
        let mut wsa: WSADATA = std::mem::zeroed();
        WSAStartup(0x0202, &mut wsa);
    });
    let parts: Vec<u8> = host_ipv4
        .split('.')
        .filter_map(|p| p.parse::<u8>().ok())
        .collect();
    let target = if parts.len() == 4 {
        [parts[0], parts[1], parts[2], parts[3]]
    } else {
        return String::new();
    };
    unsafe {
        let s = socket(AF_INET as i32, SOCK_DGRAM, IPPROTO_UDP);
        if s == !0usize {
            return String::new();
        }
        let addr = SOCKADDR_IN {
            sin_family: AF_INET,
            sin_port: 80u16.to_be(),
            sin_addr: target,
            sin_zero: [0; 8],
        };
        let mut out = String::new();
        if connect(s, &addr, std::mem::size_of::<SOCKADDR_IN>() as i32) == 0 {
            let mut local = SOCKADDR_IN::default();
            let mut len = std::mem::size_of::<SOCKADDR_IN>() as i32;
            if getsockname(s, &mut local, &mut len) == 0 {
                let ip = local.sin_addr;
                if ip != [0, 0, 0, 0] {
                    let cand = format!("{}.{}.{}.{}", ip[0], ip[1], ip[2], ip[3]);
                    if is_valid_campus_ip(&cand) {
                        out = cand;
                    }
                }
            }
        }
        closesocket(s);
        out
    }
}

pub fn parse_portal_url(url: &str) -> (String, u16, bool) {
    let trimmed = url.trim();
    let (is_https, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        (false, r)
    } else {
        (false, trimmed)
    };
    let hostport = rest.split('/').next().unwrap_or("");
    let default_port = if is_https { 443 } else { 80 };
    if let Some((h, p)) = hostport.rsplit_once(':') {
        let port = p.parse::<u16>().unwrap_or(default_port);
        (h.to_string(), port, is_https)
    } else {
        (hostport.to_string(), default_port, is_https)
    }
}

pub fn parse_portal_host_port(url: &str) -> (String, u16) {
    let (h, p, _) = parse_portal_url(url);
    (h, p)
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push('%');
                out.push(b"0123456789ABCDEF"[(b >> 4) as usize] as char);
                out.push(b"0123456789ABCDEF"[(b & 0x0F) as usize] as char);
            }
        }
    }
    out
}

fn parse_jsonp(text: &str) -> Result<Json, String> {
    let s = text.trim();
    if s.starts_with('{') && s.ends_with('}') {
        return json::parse(s);
    }
    let start = s.find('(').ok_or_else(|| format!("非 JSONP 响应: {}", &s[..s.len().min(80)]))?;
    let end = s.rfind(')').ok_or_else(|| "JSONP 缺少 ')'".to_string())?;
    if end <= start {
        return Err("JSONP 格式错误".into());
    }
    json::parse(&s[start + 1..end])
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

#[derive(Debug, Clone)]
pub struct AuthResult {
    pub ok: bool,
    pub code: String,
    pub message: String,
    pub ip: String,
    pub ac_id: String,
}

#[derive(Debug, Clone, Default)]
pub struct PortalUserInfo {
    pub online: bool,
    pub user_name: String,
    pub domain: String,
    pub online_ip: String,
    pub bytes_in: u64,
    pub bytes_out: u64,
    pub billing_name: String,
}

#[derive(Debug, Clone, Default)]
pub struct IspDiscovery {
    pub ac_id: String,
    pub active_domain: String,
    pub options: Vec<(String, String)>, // (display_label, suffix_value)
}

pub fn normalize_domain_suffix(raw: &str) -> String {
    let mut d = raw.trim().to_string();
    if !d.is_empty() && !d.starts_with('@') {
        d.insert(0, '@');
    }
    d
}

fn extract_attr_value(tag_attrs: &str, attr_name: &str) -> Option<String> {
    let lower = tag_attrs.to_ascii_lowercase();
    let mut start = 0usize;
    while let Some(rel) = lower[start..].find(attr_name) {
        let idx = start + rel;
        let before_ok = idx == 0
            || matches!(
                lower.as_bytes()[idx - 1],
                b' ' | b'\t' | b'\r' | b'\n'
            );
        let after = idx + attr_name.len();
        if before_ok && after < lower.len() {
            let tail = &lower[after..];
            let trimmed = tail.trim_start();
            if trimmed.starts_with('=') {
                let offset = after + (tail.len() - trimmed.len()) + 1;
                let vtail = &tag_attrs[offset..];
                let vtrim = vtail.trim_start();
                if let Some(&q) = vtrim.as_bytes().first() {
                    if q == b'"' || q == b'\'' {
                        if let Some(end) = vtrim[1..].find(q as char) {
                            return Some(vtrim[1..1 + end].replace("&amp;", "&").trim().to_string());
                        }
                    } else {
                        let end = vtrim
                            .find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
                            .unwrap_or(vtrim.len());
                        return Some(vtrim[..end].replace("&amp;", "&").trim().to_string());
                    }
                }
            }
        }
        start = after;
    }
    None
}

fn strip_html_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&nbsp;", " ")
        .trim()
        .to_string()
}

fn parse_domain_select(html: &str) -> Vec<(String, String)> {
    let lower = html.to_ascii_lowercase();
    let mut pos = 0usize;
    let mut out: Vec<(String, String)> = Vec::new();
    while let Some(rel) = lower[pos..].find("<select") {
        let s_start = pos + rel;
        let Some(gt_rel) = lower[s_start..].find('>') else { break };
        let open_end = s_start + gt_rel;
        let attrs = &html[s_start + 7..open_end];
        let is_domain_sel = extract_attr_value(attrs, "id")
            .map(|v| v.eq_ignore_ascii_case("domain"))
            .unwrap_or(false)
            || extract_attr_value(attrs, "name")
                .map(|v| v.eq_ignore_ascii_case("domain"))
                .unwrap_or(false)
            || extract_attr_value(attrs, "class")
                .map(|v| v.split_ascii_whitespace().any(|c| c.eq_ignore_ascii_case("domain")))
                .unwrap_or(false);
        let Some(close_rel) = lower[open_end + 1..].find("</select>") else { break };
        let inner = &html[open_end + 1..open_end + 1 + close_rel];
        pos = open_end + 1 + close_rel + 9;
        if !is_domain_sel {
            continue;
        }
        let inner_lower = inner.to_ascii_lowercase();
        let mut opos = 0usize;
        while let Some(orel) = inner_lower[opos..].find("<option") {
            let o_start = opos + orel;
            let Some(ogt_rel) = inner_lower[o_start..].find('>') else { break };
            let o_open_end = o_start + ogt_rel;
            let o_attrs = &inner[o_start + 7..o_open_end];
            let val = extract_attr_value(o_attrs, "value").unwrap_or_default();
            let o_close = inner_lower[o_open_end + 1..]
                .find("</option>")
                .map(|r| o_open_end + 1 + r)
                .unwrap_or(inner.len());
            let label_raw = strip_html_tags(&inner[o_open_end + 1..o_close]);
            opos = (o_close + 9).min(inner.len());

            if val.is_empty()
                && (label_raw.is_empty()
                    || label_raw.contains("请选择")
                    || label_raw.to_ascii_lowercase().contains("select"))
            {
                continue;
            }
            let norm_val = if val.is_empty() {
                String::new()
            } else {
                normalize_domain_suffix(&val)
            };
            if out.iter().any(|(_, existing)| existing == &norm_val) {
                continue;
            }
            let display = if label_raw.is_empty() {
                norm_val.clone()
            } else if norm_val.is_empty() || label_raw.contains(&norm_val) {
                label_raw
            } else {
                format!("{} ({})", label_raw, norm_val)
            };
            out.push((display, norm_val));
        }
        if !out.is_empty() {
            break;
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct VerifyReport {
    pub ok: bool,
    pub portal_online: bool,
    pub http_passed: usize,
    pub http_total: usize,
    pub https_ok: bool,
    pub summary: String,
    pub user_info: PortalUserInfo,
}

struct CachedConn {
    host: String,
    port: u16,
    is_https: bool,
    h_connect: HINTERNET,
    cached_acid: Option<String>,
}

pub struct SrunClient {
    session: HINTERNET,
    portal_conn: Mutex<CachedConn>,
}

unsafe impl Send for SrunClient {}
unsafe impl Sync for SrunClient {}

impl SrunClient {
    pub fn new() -> Self {
        let ua = ffi::to_wide("Mozilla/5.0");
        let session = unsafe {
            WinHttpOpen(
                ua.as_ptr(),
                WINHTTP_ACCESS_TYPE_NO_PROXY,
                ptr::null(),
                ptr::null(),
                0,
            )
        };
        if !session.is_null() {
            unsafe { WinHttpSetTimeouts(session, 1500, 1500, 1500, 2200) };
        }
        Self {
            session,
            portal_conn: Mutex::new(CachedConn {
                host: String::new(),
                port: 80,
                is_https: false,
                h_connect: ptr::null_mut(),
                cached_acid: None,
            }),
        }
    }

    pub fn invalidate_cache(&self) {
        let mut g = self.portal_conn.lock().unwrap();
        g.cached_acid = None;
    }

    /// Force-close the cached keep-alive WinHTTP handle and clear AC_ID cache.
    /// Prevents stale half-open TCP sockets after being kicked offline or bouncing Wi-Fi.
    pub fn reset_connection(&self) {
        let mut g = self.portal_conn.lock().unwrap();
        if !g.h_connect.is_null() {
            unsafe { WinHttpCloseHandle(g.h_connect) };
            g.h_connect = ptr::null_mut();
        }
        g.cached_acid = None;
    }

    fn http_request_raw(
        h_conn: HINTERNET,
        verb_str: &str,
        path_and_query: &str,
        secure: bool,
        allow_redirect: bool,
        max_bytes: usize,
        timeout_ms: i32,
    ) -> Result<(u32, String, String), String> {
        let verb = ffi::to_wide(verb_str);
        let path_w = ffi::to_wide(path_and_query);
        let flags = WINHTTP_FLAG_REFRESH | if secure { WINHTTP_FLAG_SECURE } else { 0 };
        let h_req = unsafe {
            WinHttpOpenRequest(
                h_conn,
                verb.as_ptr(),
                path_w.as_ptr(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                flags,
            )
        };
        if h_req.is_null() {
            return Err("WinHttpOpenRequest failed".into());
        }
        let res = (|| -> Result<(u32, String, String), String> {
            unsafe {
                WinHttpSetTimeouts(h_req, timeout_ms, timeout_ms, timeout_ms, timeout_ms);
                if !allow_redirect {
                    let feat = WINHTTP_DISABLE_REDIRECTS;
                    WinHttpSetOption(
                        h_req,
                        WINHTTP_OPTION_DISABLE_FEATURE,
                        &feat as *const _ as *const c_void,
                        std::mem::size_of::<u32>() as u32,
                    );
                }
                if WinHttpSendRequest(h_req, ptr::null(), 0, ptr::null(), 0, 0, 0) == 0 {
                    return Err("发送 HTTP 请求失败".into());
                }
                if WinHttpReceiveResponse(h_req, ptr::null_mut()) == 0 {
                    return Err("等待 HTTP 响应超时".into());
                }
            }
            let mut status: u32 = 0;
            let mut sz = std::mem::size_of::<u32>() as u32;
            unsafe {
                WinHttpQueryHeaders(
                    h_req,
                    WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                    ptr::null(),
                    &mut status as *mut _ as *mut c_void,
                    &mut sz,
                    ptr::null_mut(),
                );
            }
            let mut loc = String::new();
            if (300..400).contains(&status) {
                let mut lbuf = [0u16; 256];
                let mut lsz = (lbuf.len() * 2) as u32;
                let ok = unsafe {
                    WinHttpQueryHeaders(
                        h_req,
                        WINHTTP_QUERY_LOCATION,
                        ptr::null(),
                        lbuf.as_mut_ptr() as *mut c_void,
                        &mut lsz,
                        ptr::null_mut(),
                    )
                };
                if ok != 0 {
                    loc = ffi::from_wide_slice(&lbuf);
                }
            }
            let mut body = Vec::with_capacity(max_bytes.min(2048));
            if status != 204 && max_bytes > 0 && verb_str != "HEAD" {
                let mut chunk = [0u8; 2048];
                while body.len() < max_bytes {
                    let mut avail: u32 = 0;
                    if unsafe { WinHttpQueryDataAvailable(h_req, &mut avail) } == 0 || avail == 0 {
                        break;
                    }
                    let want = (avail as usize).min(chunk.len()).min(max_bytes - body.len());
                    let mut read: u32 = 0;
                    if unsafe {
                        WinHttpReadData(h_req, chunk.as_mut_ptr() as *mut c_void, want as u32, &mut read)
                    } == 0
                        || read == 0
                    {
                        break;
                    }
                    body.extend_from_slice(&chunk[..read as usize]);
                }
            }
            Ok((status, loc, String::from_utf8_lossy(&body).into_owned()))
        })();
        unsafe { WinHttpCloseHandle(h_req) };
        res
    }

    fn http_get_raw(
        h_conn: HINTERNET,
        path_and_query: &str,
        allow_redirect: bool,
        max_bytes: usize,
        timeout_ms: i32,
    ) -> Result<(u32, String, String), String> {
        Self::http_request_raw(h_conn, "GET", path_and_query, false, allow_redirect, max_bytes, timeout_ms)
    }

    fn portal_get(&self, portal_url: &str, path_and_query: &str, max_bytes: usize, timeout_ms: i32) -> Result<(u32, String, String), String> {
        if self.session.is_null() {
            return Err("WinHTTP 会话初始化失败".into());
        }
        let (host, port, is_https) = parse_portal_url(portal_url);
        if host.is_empty() {
            return Err("未配置认证网址".into());
        }
        let h_conn = {
            let mut g = self.portal_conn.lock().unwrap();
            if g.h_connect.is_null() || g.host != host || g.port != port || g.is_https != is_https {
                if !g.h_connect.is_null() {
                    unsafe { WinHttpCloseHandle(g.h_connect) };
                }
                let host_w = ffi::to_wide(&host);
                let nc = unsafe { WinHttpConnect(self.session, host_w.as_ptr(), port, 0) };
                if nc.is_null() {
                    g.h_connect = ptr::null_mut();
                    return Err("WinHttpConnect failed".into());
                }
                g.host = host;
                g.port = port;
                g.is_https = is_https;
                g.h_connect = nc;
                g.cached_acid = None;
            }
            g.h_connect
        };
        Self::http_request_raw(h_conn, "GET", path_and_query, is_https, true, max_bytes, timeout_ms)
    }

    /// Quick read-only HTTPS TLS handshake check (cannot be forged by HTTP captive portals).
    pub fn check_https_tls(&self, timeout_ms: i32) -> (bool, String) {
        if self.session.is_null() {
            return (false, "WinHTTP 不可用".into());
        }
        let targets: &[(&str, &str)] = &[
            ("www.baidu.com", "/"),
            ("connect.rom.miui.com", "/generate_204"),
        ];
        let mut last_err = String::new();
        for &(host, path) in targets {
            let host_w = ffi::to_wide(host);
            let h_conn = unsafe { WinHttpConnect(self.session, host_w.as_ptr(), 443, 0) };
            if h_conn.is_null() {
                continue;
            }
            let res = Self::http_request_raw(h_conn, "HEAD", path, true, false, 0, timeout_ms);
            unsafe { WinHttpCloseHandle(h_conn) };
            match res {
                Ok((status, _, _)) if (200..400).contains(&status) => {
                    return (true, format!("HTTPS {} ({})", status, host));
                }
                Ok((status, _, _)) => last_err = format!("{} HTTPS {}", host, status),
                Err(e) => last_err = format!("{} {}", host, e),
            }
        }
        (false, if last_err.is_empty() { "HTTPS 握手失败".into() } else { last_err })
    }

    /// Strict multi-step real-internet verification:
    /// 1) Independent non-redirect HTTP probes (must pass >= 2 distinct endpoints, detects hijack/302)
    /// 2) Real HTTPS TLS certificate-verified HEAD request (cannot be forged by captive portal)
    /// 3) Optional portal online confirmation via rad_user_info (records online_ip / usage)
    pub fn verify_real_connectivity(&self, portal_url: &str, check_portal: bool, timeout_ms: i32) -> VerifyReport {
        let mut http_passed = 0usize;
        let http_total = CONNECTIVITY_PROBES.len();
        let mut captive_redirect: Option<String> = None;
        let mut probe_err = String::new();

        for &(host, port, path, expected_status, expected_sub) in CONNECTIVITY_PROBES {
            if self.session.is_null() {
                break;
            }
            let host_w = ffi::to_wide(host);
            let h_conn = unsafe { WinHttpConnect(self.session, host_w.as_ptr(), port, 0) };
            if h_conn.is_null() {
                continue;
            }
            let res = Self::http_get_raw(h_conn, path, false, 256, timeout_ms);
            unsafe { WinHttpCloseHandle(h_conn) };
            match res {
                Ok((status, loc, body)) => {
                    if status == expected_status as u32
                        && (expected_sub.is_empty() || body.contains(expected_sub))
                    {
                        http_passed += 1;
                        if http_passed >= 2 {
                            break; // 2 independent probes passed -> fast path
                        }
                    } else if (300..400).contains(&status) {
                        captive_redirect = Some(loc);
                        break;
                    } else {
                        probe_err = format!("{}: HTTP {}", host, status);
                    }
                }
                Err(e) => {
                    probe_err = format!("{}: {}", host, e);
                }
            }
        }

        let (https_ok, https_detail) = if captive_redirect.is_none() && http_passed >= 1 {
            self.check_https_tls(timeout_ms + 600)
        } else {
            (false, "跳过 TLS（前置探测未通过）".into())
        };

        let user_info = if check_portal {
            self.get_user_info(portal_url)
        } else {
            PortalUserInfo::default()
        };
        let portal_online = user_info.online;

        // Pass rule: NO captive redirect AND TLS verified AND (>= 2 HTTP probes OR 1 HTTP probe + portal online)
        let ok = captive_redirect.is_none()
            && https_ok
            && (http_passed >= 2 || (http_passed >= 1 && portal_online));

        let summary = if let Some(loc) = captive_redirect {
            format!("认证跳转 ({})", loc)
        } else if ok {
            let p_txt = if check_portal && portal_online {
                "门户在线 · "
            } else {
                ""
            };
            format!("核验通过：{}{}站 · {}", p_txt, http_passed, https_detail.split(" (").next().unwrap_or("HTTPS"))
        } else {
            let mut reasons = Vec::new();
            if http_passed < 2 {
                reasons.push(format!(
                    "HTTP探测仅 {}/{} 通过{}",
                    http_passed,
                    http_total,
                    if probe_err.is_empty() { String::new() } else { format!(" ({})", probe_err) }
                ));
            }
            if !https_ok {
                reasons.push(format!("TLS校验失败 ({})", https_detail));
            }
            reasons.join("；")
        };

        VerifyReport {
            ok,
            portal_online,
            http_passed,
            http_total,
            https_ok,
            summary,
            user_info,
        }
    }

    pub fn check_internet(&self, timeout_ms: i32) -> (bool, String) {
        if self.session.is_null() {
            return (false, "WinHTTP 不可用".into());
        }
        let mut last_err = String::new();
        for &(host, port, path, expected_status, expected_sub) in CONNECTIVITY_PROBES {
            let host_w = ffi::to_wide(host);
            let h_conn = unsafe { WinHttpConnect(self.session, host_w.as_ptr(), port, 0) };
            if h_conn.is_null() {
                continue;
            }
            let res = Self::http_get_raw(h_conn, path, false, 256, timeout_ms);
            unsafe { WinHttpCloseHandle(h_conn) };
            match res {
                Ok((status, loc, body)) => {
                    if status == expected_status as u32
                        && (expected_sub.is_empty() || body.contains(expected_sub))
                    {
                        return (true, format!("{} OK ({})", status, host));
                    }
                    if (300..400).contains(&status) {
                        return (false, format!("检测到认证跳转 ({})", loc));
                    }
                    last_err = format!("{}: HTTP {}", host, status);
                }
                Err(e) => {
                    last_err = format!("{}: {}", host, e);
                }
            }
        }
        (
            false,
            if last_err.is_empty() {
                "无外网响应".into()
            } else {
                last_err
            },
        )
    }

    pub fn get_user_info(&self, portal_url: &str) -> PortalUserInfo {
        if portal_url.trim().is_empty() {
            return PortalUserInfo::default();
        }
        let q = format!("/cgi-bin/rad_user_info?callback=jQuery1&_={}", now_ms());
        let Ok((_, _, body)) = self.portal_get(portal_url, &q, 4096, 2000) else {
            return PortalUserInfo::default();
        };
        let Ok(j) = parse_jsonp(&body) else {
            return PortalUserInfo::default();
        };
        if j.get("error").and_then(|v| v.as_str()) != Some("ok") {
            return PortalUserInfo::default();
        }
        PortalUserInfo {
            online: true,
            user_name: j.get("user_name").and_then(|v| v.as_str()).unwrap_or("").into(),
            domain: j.get("domain").and_then(|v| v.as_str()).unwrap_or("").into(),
            online_ip: j.get("online_ip").and_then(|v| v.as_str()).unwrap_or("").into(),
            bytes_in: j.get("bytes_in").and_then(|v| v.as_u64()).unwrap_or(0),
            bytes_out: j.get("bytes_out").and_then(|v| v.as_u64()).unwrap_or(0),
            billing_name: j.get("billing_name").and_then(|v| v.as_str()).unwrap_or("").into(),
        }
    }

    fn fetch_portal_entry_html(&self, portal_url: &str, fallback: &str, try_pc_fallback: bool) -> (String, String) {
        let mut ac_id = fallback.to_string();
        let mut target_body = String::new();
        let mut next_path = "/".to_string();
        for _hop in 0..3 {
            let Ok((status, loc, body)) = self.portal_get(portal_url, &next_path, 24576, 2000) else {
                break;
            };
            if let Some(p2) = next_path.find("ac_id=") {
                let digits: String = next_path[p2 + 6..].chars().take_while(|c| c.is_ascii_digit()).collect();
                if !digits.is_empty() {
                    ac_id = digits;
                }
            }
            if (300..400).contains(&status) && !loc.is_empty() {
                let loc_clean = loc.replace("&amp;", "&");
                let candidate = if let Some(rest) = loc_clean.strip_prefix("http://").or_else(|| loc_clean.strip_prefix("https://")) {
                    rest.find('/').map(|i| rest[i..].to_string()).unwrap_or_else(|| "/".into())
                } else if loc_clean.starts_with('/') {
                    loc_clean
                } else {
                    format!("/{}", loc_clean.trim_start_matches("./"))
                };
                if candidate.len() < 240 && candidate != next_path {
                    next_path = candidate;
                    continue;
                }
            }
            target_body = body;
            let body_lower = target_body.to_ascii_lowercase();
            if let Some(pos) = body_lower.find("url=") {
                let rest = &target_body[pos + 4..];
                let end = rest.find(['"', '\'', '>', ' ']).unwrap_or(rest.len());
                let next = rest[..end].replace("&amp;", "&");
                if let Some(p2) = next.find("ac_id=") {
                    let digits: String = next[p2 + 6..].chars().take_while(|c| c.is_ascii_digit()).collect();
                    if !digits.is_empty() {
                        ac_id = digits;
                    }
                }
                let candidate = if next.starts_with('/') {
                    next
                } else {
                    format!("/{}", next.trim_start_matches("./"))
                };
                if !candidate.starts_with("/http") && candidate.len() < 240 && candidate != next_path {
                    next_path = candidate;
                    continue;
                }
            }
            break;
        }
        if try_pc_fallback && parse_domain_select(&target_body).is_empty() {
            let pc_path = format!("/srun_portal_pc?ac_id={}", if ac_id.is_empty() { "1" } else { &ac_id });
            if let Ok((_, _, b2)) = self.portal_get(portal_url, &pc_path, 24576, 2000) {
                if !parse_domain_select(&b2).is_empty() {
                    target_body = b2;
                }
            }
        }
        (ac_id, target_body)
    }

    pub fn discover_isp_domains(&self, portal_url: &str, fallback_acid: &str) -> IspDiscovery {
        let (host, _) = parse_portal_host_port(portal_url);
        if host.is_empty() {
            return IspDiscovery {
                ac_id: fallback_acid.to_string(),
                ..Default::default()
            };
        }
        let ui = self.get_user_info(portal_url);
        let active_domain = if ui.online && !ui.domain.trim().is_empty() {
            normalize_domain_suffix(&ui.domain)
        } else {
            String::new()
        };
        let (ac_id, html) = self.fetch_portal_entry_html(portal_url, fallback_acid, true);
        let options = parse_domain_select(&html);
        IspDiscovery {
            ac_id,
            active_domain,
            options,
        }
    }

    pub fn discover_ac_id(&self, portal_url: &str, fallback: &str, use_cache: bool) -> (String, String) {
        let (host, _) = parse_portal_host_port(portal_url);
        if host.is_empty() {
            return (fallback.to_string(), String::new());
        }
        if use_cache {
            if let Some(cached) = self.portal_conn.lock().unwrap().cached_acid.clone() {
                return (cached, get_local_ip_toward(&host));
            }
        }
        let mut ip = String::new();
        let extract_quoted_field = |text: &str, key: &str| -> Option<String> {
            let mut start = 0usize;
            while let Some(rel) = text[start..].find(key) {
                let idx = start + rel;
                let before_ok = idx == 0 || !text.as_bytes()[idx - 1].is_ascii_alphanumeric();
                let after = idx + key.len();
                let after_ok = after < text.len()
                    && matches!(text.as_bytes()[after], b' ' | b'\t' | b':' | b'=');
                if before_ok && after_ok {
                    let tail = &text[after..text.len().min(after + 32)];
                    if let Some(cpos) = tail.find([':', '=']) {
                        let vtail = tail[cpos + 1..].trim_start();
                        let q = vtail.as_bytes().first().copied();
                        if q == Some(b'"') || q == Some(b'\'') {
                            let qc = q.unwrap() as char;
                            if let Some(end) = vtail[1..].find(qc) {
                                return Some(vtail[1..1 + end].to_string());
                            }
                        }
                    }
                }
                start = after;
            }
            None
        };

        let (mut ac_id, target_body) = self.fetch_portal_entry_html(portal_url, fallback, false);
        if !target_body.is_empty() {
            if let Some(pos) = target_body.find("ac_id=") {
                let digits: String = target_body[pos + 6..].chars().take_while(|c| c.is_ascii_digit()).collect();
                if !digits.is_empty() {
                    ac_id = digits;
                }
            } else if let Some(val) = extract_quoted_field(&target_body, "acid") {
                if !val.is_empty() && val.chars().all(|c| c.is_ascii_digit()) {
                    ac_id = val;
                }
            }
            if let Some(cand) = extract_quoted_field(&target_body, "ip") {
                if cand.split('.').count() == 4
                    && cand.chars().all(|c| c.is_ascii_digit() || c == '.')
                    && is_valid_campus_ip(&cand)
                {
                    ip = cand;
                }
            }
        }
        if ip.is_empty() {
            ip = get_local_ip_toward(&host);
        }
        self.portal_conn.lock().unwrap().cached_acid = Some(ac_id.clone());
        (ac_id, ip)
    }

    pub fn login(
        &self,
        portal_url: &str,
        username: &str,
        password: &str,
        domain: &str,
        fallback_acid: &str,
        auto_detect_acid: bool,
    ) -> AuthResult {
        let clean_user = username.trim().replace(' ', "");
        if clean_user.is_empty() {
            return AuthResult { ok: false, code: "empty_user".into(), message: "未填写校园网账号".into(), ip: String::new(), ac_id: fallback_acid.into() };
        }
        if password.is_empty() {
            return AuthResult { ok: false, code: "empty_pass".into(), message: "未填写校园网密码".into(), ip: String::new(), ac_id: fallback_acid.into() };
        }
        let full_username = if clean_user.contains('@') {
            clean_user
        } else {
            let mut d = domain.trim().to_string();
            if !d.is_empty() && !d.starts_with('@') {
                d.insert(0, '@');
            }
            format!("{}{}", clean_user, d)
        };

        let (host, _) = parse_portal_host_port(portal_url);
        let (ac_id, mut ip) = if auto_detect_acid {
            self.discover_ac_id(portal_url, fallback_acid, true)
        } else {
            (fallback_acid.to_string(), get_local_ip_toward(&host))
        };

        // 1. get_challenge (reuses keep-alive TCP socket)
        let chal_q = format!(
            "/cgi-bin/get_challenge?username={}&ip={}&callback=jQuery1&_={}",
            url_encode(&full_username),
            url_encode(&ip),
            now_ms()
        );
        let (_, _, chal_body) = match self.portal_get(portal_url, &chal_q, 4096, 2500) {
            Ok(v) => v,
            Err(e) => {
                return AuthResult {
                    ok: false,
                    code: "challenge_network_error".into(),
                    message: format!("获取令牌失败: {}", e),
                    ip,
                    ac_id,
                }
            }
        };
        let chal_json = match parse_jsonp(&chal_body) {
            Ok(j) => j,
            Err(e) => {
                return AuthResult {
                    ok: false,
                    code: "challenge_parse_error".into(),
                    message: e,
                    ip,
                    ac_id,
                }
            }
        };
        if let Some(cip) = chal_json.get("client_ip").and_then(|v| v.as_str()) {
            if !cip.is_empty() {
                ip = cip.to_string();
            }
        }
        let token = chal_json.get("challenge").and_then(|v| v.as_str()).unwrap_or("");
        if token.is_empty() {
            let (code, msg) = extract_error(&chal_json);
            return AuthResult { ok: false, code, message: format!("获取令牌失败: {}", msg), ip, ac_id };
        }

        // 2. Microsecond native crypto
        let hmd5 = hmac_md5_hex(token.as_bytes(), password.as_bytes());
        let info = build_srun_info(&full_username, password, &ip, &ac_id, token);
        let chksum = build_chksum(token, &full_username, &hmd5, &ac_id, &ip, 200, 1, &info);

        // 3. srun_portal login (reuses same keep-alive socket!)
        let login_q = format!(
            "/cgi-bin/srun_portal?action=login&username={}&password={}&os=Windows+10&name=Windows&double_stack=0&chksum={}&info={}&ac_id={}&ip={}&n=200&type=1&callback=jQuery1&_={}",
            url_encode(&full_username),
            url_encode(&format!("{{MD5}}{}", hmd5)),
            url_encode(&chksum),
            url_encode(&info),
            url_encode(&ac_id),
            url_encode(&ip),
            now_ms()
        );
        let (_, _, login_body) = match self.portal_get(portal_url, &login_q, 4096, 3000) {
            Ok(v) => v,
            Err(e) => {
                return AuthResult {
                    ok: false,
                    code: "login_network_error".into(),
                    message: format!("发送登录请求失败: {}", e),
                    ip,
                    ac_id,
                }
            }
        };
        let res = match parse_jsonp(&login_body) {
            Ok(j) => j,
            Err(e) => {
                return AuthResult { ok: false, code: "login_parse_error".into(), message: e, ip, ac_id }
            }
        };
        let err = res.get("error").and_then(|v| v.as_str()).unwrap_or("").to_ascii_lowercase();
        let rtype = res.get("res").and_then(|v| v.as_str()).unwrap_or("").to_ascii_lowercase();
        let suc = res.get("suc_msg").and_then(|v| v.as_str()).unwrap_or("").to_ascii_lowercase();
        let ecode = res.get("ecode").and_then(|v| v.as_str()).unwrap_or("");

        if err == "ok" || rtype == "ok" || suc == "login_ok" || suc == "ip_already_online_error" {
            let msg = if suc == "ip_already_online_error" { "本机 IP 已在线" } else { "深澜认证成功" };
            return AuthResult {
                ok: true,
                code: if !suc.is_empty() { suc } else if !ecode.is_empty() { ecode.into() } else { "ok".into() },
                message: msg.into(),
                ip,
                ac_id,
            };
        }
        let (code, msg) = extract_error(&res);
        // Always invalidate cached socket/ac_id on failure so next retry fetches cleanly
        self.reset_connection();
        AuthResult { ok: false, code, message: msg, ip, ac_id }
    }

    pub fn logout(&self, portal_url: &str, username: &str, domain: &str, ac_id: &str) -> AuthResult {
        let info = self.get_user_info(portal_url);
        let (host, _) = parse_portal_host_port(portal_url);
        let ip = if !info.online_ip.is_empty() {
            info.online_ip
        } else {
            get_local_ip_toward(&host)
        };
        let user = if !info.user_name.is_empty() {
            info.user_name
        } else {
            let cu = username.trim().replace(' ', "");
            if cu.contains('@') || cu.is_empty() { cu } else { format!("{}{}", cu, domain) }
        };
        let q = format!(
            "/cgi-bin/srun_portal?action=logout&username={}&ip={}&ac_id={}&callback=jQuery1&_={}",
            url_encode(&user),
            url_encode(&ip),
            url_encode(ac_id),
            now_ms()
        );
        match self.portal_get(portal_url, &q, 4096, 2500) {
            Ok((_, _, body)) => match parse_jsonp(&body) {
                Ok(j) => {
                    let ok = j.get("error").and_then(|v| v.as_str()) == Some("ok")
                        || j.get("res").and_then(|v| v.as_str()) == Some("ok");
                    if ok {
                        AuthResult { ok: true, code: "ok".into(), message: "已注销下线".into(), ip, ac_id: ac_id.into() }
                    } else {
                        let (c, m) = extract_error(&j);
                        AuthResult { ok: false, code: c, message: m, ip, ac_id: ac_id.into() }
                    }
                }
                Err(e) => AuthResult { ok: false, code: "parse_error".into(), message: e, ip, ac_id: ac_id.into() },
            },
            Err(e) => AuthResult { ok: false, code: "network_error".into(), message: e, ip, ac_id: ac_id.into() },
        }
    }
}

fn extract_error(j: &Json) -> (String, String) {
    let ecode = j.get("ecode").and_then(|v| v.as_str()).unwrap_or("").trim();
    let emsg = j.get("error_msg").and_then(|v| v.as_str()).unwrap_or("").trim();
    let err = j.get("error").and_then(|v| v.as_str()).unwrap_or("").trim();
    let suc = j.get("suc_msg").and_then(|v| v.as_str()).unwrap_or("").trim();
    for key in [ecode, emsg, err, suc] {
        if !key.is_empty() {
            if let Some(tr) = translate_srun_code(key) {
                return (key.to_string(), tr.to_string());
            }
        }
    }
    let code = [ecode, emsg, err, suc].into_iter().find(|s| !s.is_empty()).unwrap_or("unknown");
    let msg = [emsg, err, suc].into_iter().find(|s| !s.is_empty()).unwrap_or("未知错误");
    (code.to_string(), msg.to_string())
}

impl Drop for SrunClient {
    fn drop(&mut self) {
        let mut g = self.portal_conn.lock().unwrap();
        if !g.h_connect.is_null() {
            unsafe { WinHttpCloseHandle(g.h_connect) };
            g.h_connect = ptr::null_mut();
        }
        if !self.session.is_null() {
            unsafe { WinHttpCloseHandle(self.session) };
            self.session = ptr::null_mut();
        }
    }
}
