//! Zero-dependency, near-zero-allocation MD5, HMAC-MD5, SHA-1, XXTEA xencode, Base64, and Win32 DPAPI.

use crate::ffi::{
    self, CryptProtectData, CryptUnprotectData, LocalFree, CRYPTPROTECT_UI_FORBIDDEN, DATA_BLOB,
};
use std::ptr;

const STD_ALPHA: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const SRUN_ALPHA: &[u8; 64] = b"LVoJPiCN2R8G90yg+hmFHuacZ1OWMnrsSTXkYpUq/3dlbfKwv6xztjI7DeBE45QA";
const HEX_LOWER: &[u8; 16] = b"0123456789abcdef";

#[inline]
pub fn hex_encode<const N: usize>(bytes: &[u8; N]) -> String {
    let mut out = String::with_capacity(N * 2);
    for &b in bytes {
        out.push(HEX_LOWER[(b >> 4) as usize] as char);
        out.push(HEX_LOWER[(b & 0x0F) as usize] as char);
    }
    out
}

pub fn base64_encode_with(data: &[u8], alpha: &[u8; 64]) -> String {
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    let mut i = 0;
    while i < data.len() {
        let a = data[i] as u32;
        let has_b = i + 1 < data.len();
        let has_c = i + 2 < data.len();
        let b = if has_b { data[i + 1] as u32 } else { 0 };
        let c = if has_c { data[i + 2] as u32 } else { 0 };
        let triple = (a << 16) | (b << 8) | c;
        out.push(alpha[((triple >> 18) & 0x3F) as usize] as char);
        out.push(alpha[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if has_b {
            alpha[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if has_c {
            alpha[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
        i += 3;
    }
    out
}

pub fn base64_std_encode(data: &[u8]) -> String {
    base64_encode_with(data, STD_ALPHA)
}

pub fn base64_std_decode(s: &str) -> Option<Vec<u8>> {
    #[inline]
    fn val(b: u8) -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some((b - b'A') as u32),
            b'a'..=b'z' => Some((b - b'a' + 26) as u32),
            b'0'..=b'9' => Some((b - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.is_empty() {
        return Some(Vec::new());
    }
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks(4) {
        if chunk.len() < 2 {
            return None;
        }
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        out.push(((a << 2) | (b >> 4)) as u8);
        if chunk.len() >= 3 && chunk[2] != b'=' {
            let c = val(chunk[2])?;
            out.push((((b & 0x0F) << 4) | (c >> 2)) as u8);
            if chunk.len() >= 4 && chunk[3] != b'=' {
                let d = val(chunk[3])?;
                out.push((((c & 0x03) << 6) | d) as u8);
            }
        }
    }
    Some(out)
}

// ---------- MD5 (RFC 1321) ----------

const MD5_S: [u32; 64] = [
    7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
    5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
    4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
    6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
];

const MD5_K: [u32; 64] = [
    0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
    0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
    0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
    0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
    0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
    0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
    0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
    0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
];

pub fn md5(msg: &[u8]) -> [u8; 16] {
    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    let bit_len = (msg.len() as u64).wrapping_mul(8);
    let mut buf = Vec::with_capacity(msg.len() + 72);
    buf.extend_from_slice(msg);
    buf.push(0x80);
    while buf.len() % 64 != 56 {
        buf.push(0);
    }
    buf.extend_from_slice(&bit_len.to_le_bytes());

    for chunk in buf.chunks_exact(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | (!b & d), i),
                16..=31 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f = f.wrapping_add(a).wrapping_add(MD5_K[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(MD5_S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..16].copy_from_slice(&d0.to_le_bytes());
    out
}

pub fn hmac_md5_hex(key: &[u8], msg: &[u8]) -> String {
    let mut k_pad = [0u8; 64];
    if key.len() > 64 {
        let digest = md5(key);
        k_pad[..16].copy_from_slice(&digest);
    } else {
        k_pad[..key.len()].copy_from_slice(key);
    }
    let mut inner = Vec::with_capacity(64 + msg.len());
    for &b in &k_pad {
        inner.push(b ^ 0x36);
    }
    inner.extend_from_slice(msg);
    let inner_hash = md5(&inner);

    let mut outer = [0u8; 80];
    for (i, &b) in k_pad.iter().enumerate() {
        outer[i] = b ^ 0x5c;
    }
    outer[64..80].copy_from_slice(&inner_hash);
    hex_encode(&md5(&outer))
}

// ---------- SHA-1 (FIPS 180-4) ----------

pub fn sha1_hex(msg: &[u8]) -> String {
    let mut h0: u32 = 0x67452301;
    let mut h1: u32 = 0xEFCDAB89;
    let mut h2: u32 = 0x98BADCFE;
    let mut h3: u32 = 0x10325476;
    let mut h4: u32 = 0xC3D2E1F0;

    let bit_len = (msg.len() as u64).wrapping_mul(8);
    let mut buf = Vec::with_capacity(msg.len() + 72);
    buf.extend_from_slice(msg);
    buf.push(0x80);
    while buf.len() % 64 != 56 {
        buf.push(0);
    }
    buf.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in buf.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A827999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDCu32),
                _ => (b ^ c ^ d, 0xCA62C1D6u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    let mut out = [0u8; 20];
    out[0..4].copy_from_slice(&h0.to_be_bytes());
    out[4..8].copy_from_slice(&h1.to_be_bytes());
    out[8..12].copy_from_slice(&h2.to_be_bytes());
    out[12..16].copy_from_slice(&h3.to_be_bytes());
    out[16..20].copy_from_slice(&h4.to_be_bytes());
    hex_encode(&out)
}

// ---------- Srun4k XXTEA xencode ----------

fn srun_s(msg: &str, include_length: bool) -> Vec<u32> {
    let units: Vec<u32> = msg.encode_utf16().map(|c| c as u32).collect();
    let len = units.len();
    let mut v = Vec::with_capacity(len / 4 + 2);
    let mut i = 0;
    while i < len {
        let mut word = units[i];
        if i + 1 < len {
            word |= units[i + 1] << 8;
        }
        if i + 2 < len {
            word |= units[i + 2] << 16;
        }
        if i + 3 < len {
            word |= units[i + 3] << 24;
        }
        v.push(word);
        i += 4;
    }
    if include_length {
        v.push(len as u32);
    }
    v
}

pub fn xencode(msg: &str, key: &str) -> Vec<u8> {
    if msg.is_empty() {
        return Vec::new();
    }
    let mut v = srun_s(msg, true);
    let mut k = srun_s(key, false);
    if k.len() < 4 {
        k.resize(4, 0);
    }
    let n = v.len() - 1;
    let mut z = v[n];
    let c: u32 = 0x9E3779B9;
    let q = 6 + 52 / (n + 1);
    let mut d: u32 = 0;
    for _ in 0..q {
        d = d.wrapping_add(c);
        let e = ((d >> 2) & 3) as usize;
        for p in 0..n {
            let y = v[p + 1];
            let m = ((z >> 5) ^ (y << 2))
                .wrapping_add(((y >> 3) ^ (z << 4)) ^ (d ^ y))
                .wrapping_add(k[(p & 3) ^ e] ^ z);
            v[p] = v[p].wrapping_add(m);
            z = v[p];
        }
        let y = v[0];
        let p = n;
        let m = ((z >> 5) ^ (y << 2))
            .wrapping_add(((y >> 3) ^ (z << 4)) ^ (d ^ y))
            .wrapping_add(k[(p & 3) ^ e] ^ z);
        v[n] = v[n].wrapping_add(m);
        z = v[n];
    }
    let mut out = Vec::with_capacity(v.len() * 4);
    for w in v {
        out.extend_from_slice(&w.to_le_bytes());
    }
    out
}

pub fn build_srun_info(username: &str, password: &str, ip: &str, acid: &str, token: &str) -> String {
    let mut raw = String::with_capacity(128);
    raw.push_str("{\"username\":");
    crate::json::write_escaped(username, &mut raw);
    raw.push_str(",\"password\":");
    crate::json::write_escaped(password, &mut raw);
    raw.push_str(",\"ip\":");
    crate::json::write_escaped(ip, &mut raw);
    raw.push_str(",\"acid\":");
    crate::json::write_escaped(acid, &mut raw);
    raw.push_str(",\"enc_ver\":\"srun_bx1\"}");

    let encoded = xencode(&raw, token);
    let mut out = String::with_capacity(7 + (encoded.len() + 2) / 3 * 4);
    out.push_str("{SRBX1}");
    out.push_str(&base64_encode_with(&encoded, SRUN_ALPHA));
    out
}

pub fn build_chksum(
    token: &str,
    username: &str,
    hmd5: &str,
    acid: &str,
    ip: &str,
    n: u32,
    auth_type: u32,
    info: &str,
) -> String {
    let mut s = String::with_capacity(token.len() * 7 + info.len() + 128);
    s.push_str(token);
    s.push_str(username);
    s.push_str(token);
    s.push_str(hmd5);
    s.push_str(token);
    s.push_str(acid);
    s.push_str(token);
    s.push_str(ip);
    s.push_str(token);
    s.push_str(&n.to_string());
    s.push_str(token);
    s.push_str(&auth_type.to_string());
    s.push_str(token);
    s.push_str(info);
    sha1_hex(s.as_bytes())
}

// ---------- Windows DPAPI (100% compatible with Python version) ----------

pub fn dpapi_protect(plaintext: &str) -> Result<String, String> {
    if plaintext.is_empty() {
        return Ok(String::new());
    }
    let raw = plaintext.as_bytes();
    let in_blob = DATA_BLOB {
        cbData: raw.len() as u32,
        pbData: raw.as_ptr() as *mut u8,
    };
    let mut out_blob = DATA_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };
    let descr = ffi::to_wide("CampusReconnect");
    let ok = unsafe {
        CryptProtectData(
            &in_blob,
            descr.as_ptr(),
            ptr::null(),
            ptr::null_mut(),
            ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 {
        return Err("CryptProtectData failed".into());
    }
    let slice = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
    let b64 = base64_std_encode(slice);
    unsafe { LocalFree(out_blob.pbData as *mut _) };
    Ok(b64)
}

pub fn dpapi_unprotect(token: &str) -> Result<String, String> {
    if token.is_empty() {
        return Ok(String::new());
    }
    let raw = base64_std_decode(token).ok_or_else(|| "invalid base64".to_string())?;
    if raw.is_empty() {
        return Ok(String::new());
    }
    let in_blob = DATA_BLOB {
        cbData: raw.len() as u32,
        pbData: raw.as_ptr() as *mut u8,
    };
    let mut out_blob = DATA_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &in_blob,
            ptr::null_mut(),
            ptr::null(),
            ptr::null_mut(),
            ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 {
        return Err("CryptUnprotectData failed".into());
    }
    let slice = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
    let res = String::from_utf8_lossy(slice).into_owned();
    unsafe { LocalFree(out_blob.pbData as *mut _) };
    Ok(res)
}
