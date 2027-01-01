//! Safe update checks for TinyDroid-Next. This first slice fetches and validates the release manifest and can download
//! and verify a pending program. It never replaces a running program and never touches storage/data.
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

const REPO: &str = "SrwR16/tinydroid-next";
const DEFAULT_URL: &str = "https://github.com/SrwR16/tinydroid-next/releases/latest/download/update.json";
/// Public keys that release manifests may be signed with. The second file is for key rotation:
/// ship it with the old key in one release, sign the next release with the new key.
const UPDATE_KEYS: &str = concat!(include_str!("../../assets/update-key.pub"), "\n", include_str!("../../assets/update-key-next.pub"));
const MANIFEST_LIMIT: usize = 1 << 20;
const ASSET_LIMIT: usize = 128 << 20;

#[derive(Debug, Clone, PartialEq)]
enum J { Null, Bool(bool), Num(f64), Str(String), Arr(Vec<J>), Obj(BTreeMap<String, J>) }

struct P<'a> { b: &'a [u8], i: usize }
impl<'a> P<'a> {
    fn ws(&mut self) { while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() { self.i += 1; } }
    fn value(&mut self) -> Result<J, String> {
        self.ws();
        let c = *self.b.get(self.i).ok_or("unexpected end of JSON")?;
        match c {
            b'{' => { self.i += 1; let mut m = BTreeMap::new(); self.ws(); if self.b.get(self.i) == Some(&b'}') { self.i += 1; return Ok(J::Obj(m)); } loop { self.ws(); let k = self.string()?; self.ws(); if self.b.get(self.i) != Some(&b':') { return Err("expected ':'".into()); } self.i += 1; let v = self.value()?; m.insert(k, v); self.ws(); match self.b.get(self.i) { Some(b',') => self.i += 1, Some(b'}') => { self.i += 1; return Ok(J::Obj(m)); } _ => return Err("expected ',' or '}'".into()) } } }
            b'[' => { self.i += 1; let mut v = vec![]; self.ws(); if self.b.get(self.i) == Some(&b']') { self.i += 1; return Ok(J::Arr(v)); } loop { v.push(self.value()?); self.ws(); match self.b.get(self.i) { Some(b',') => self.i += 1, Some(b']') => { self.i += 1; return Ok(J::Arr(v)); } _ => return Err("expected ',' or ']'".into()) } } }
            b'"' => Ok(J::Str(self.string()?)),
            b't' => { if self.b[self.i..].starts_with(b"true") { self.i += 4; Ok(J::Bool(true)) } else { Err("bad literal".into()) } }
            b'f' => { if self.b[self.i..].starts_with(b"false") { self.i += 5; Ok(J::Bool(false)) } else { Err("bad literal".into()) } }
            b'n' => { if self.b[self.i..].starts_with(b"null") { self.i += 4; Ok(J::Null) } else { Err("bad literal".into()) } }
            b'-' | b'0'..=b'9' => { let s = self.i; while self.i < self.b.len() && matches!(self.b[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') { self.i += 1; } let t = std::str::from_utf8(&self.b[s..self.i]).map_err(|_| "bad number")?; Ok(J::Num(t.parse().map_err(|_| "bad number")?)) }
            _ => Err("unexpected character in JSON".into()),
        }
    }
    fn string(&mut self) -> Result<String, String> {
        if self.b.get(self.i) != Some(&b'"') { return Err("expected string".into()); }
        self.i += 1;
        let mut o = String::new();
        loop {
            let c = *self.b.get(self.i).ok_or("unterminated string")?;
            self.i += 1;
            match c {
                b'"' => return Ok(o),
                b'\\' => {
                    let e = *self.b.get(self.i).ok_or("bad escape")?; self.i += 1;
                    match e {
                        b'"' => o.push('"'), b'\\' => o.push('\\'), b'/' => o.push('/'), b'b' => o.push('\u{8}'), b'f' => o.push('\u{c}'), b'n' => o.push('\n'), b'r' => o.push('\r'), b't' => o.push('\t'),
                        b'u' => {
                            let h = self.b.get(self.i..self.i + 4).ok_or("bad unicode escape")?;
                            let n = u16::from_str_radix(std::str::from_utf8(h).map_err(|_| "bad unicode escape")?, 16).map_err(|_| "bad unicode escape")?;
                            self.i += 4;
                            o.push(char::from_u32(n as u32).ok_or("bad unicode escape")?);
                        }
                        _ => return Err("bad escape".into()),
                    }
                }
                0..=31 => return Err("control character in string".into()),
                _ => o.push(c as char),
            }
        }
    }
}
fn parse_json(s: &str) -> Result<J, String> { let mut p = P { b: s.as_bytes(), i: 0 }; let v = p.value()?; p.ws(); if p.i != p.b.len() { return Err("trailing data in JSON".into()); } Ok(v) }
fn obj<'a>(j: &'a J, k: &str) -> Result<&'a J, String> { match j { J::Obj(m) => m.get(k).ok_or_else(|| format!("manifest is missing {k}")), _ => Err("manifest is not an object".into()) } }
fn str_of<'a>(j: &'a J, k: &str) -> Result<&'a str, String> { match obj(j, k)? { J::Str(s) => Ok(s), _ => Err(format!("{k} is not a string")) } }
fn num_of(j: &J, k: &str) -> Result<u64, String> { match obj(j, k)? { J::Num(n) if *n >= 0. && n.fract() == 0. => Ok(*n as u64), _ => Err(format!("{k} is not a whole number")) } }

#[derive(Debug, Clone)]
pub struct Asset { pub name: String, pub url: String, pub size: u64, pub sha256: String }
#[derive(Debug, Clone)]
pub struct Manifest { pub version: String, pub tag: String, pub notes_url: String, pub min_version: String, pub image_version: String, pub assets: BTreeMap<String, Asset> }
impl Manifest {
    fn parse(s: &str) -> Result<Manifest, String> {
        let j = parse_json(s)?;
        let version = str_of(&j, "version")?.trim_start_matches('v').to_string();
        let tag = str_of(&j, "tag")?.to_string();
        if tag != format!("v{version}") { return Err("manifest tag does not match its version".into()); }
        if !valid_version(&version) { return Err("manifest version is not a semantic version".into()); }
        let notes_url = str_of(&j, "notes_url")?.to_string();
        let min_version = str_of(&j, "min_version")?.trim_start_matches('v').to_string();
        let image_version = str_of(&j, "image_version")?.to_string();
        let mut assets = BTreeMap::new();
        let J::Obj(am) = obj(&j, "assets")? else { return Err("assets is not an object".into()) };
        for (platform, v) in am {
            let name = str_of(v, "name")?.to_string();
            if name.is_empty() || name.contains('/') || name.contains('\\') || name.contains("..") || name.starts_with('.') { return Err("asset name is not safe".into()); }
            let url = str_of(v, "url")?.to_string();
            let size = num_of(v, "size")?;
            if size == 0 || size > ASSET_LIMIT as u64 { return Err("asset size is out of range".into()); }
            let sha256 = str_of(v, "sha256")?.to_ascii_lowercase();
            if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) { return Err("asset sha256 is not a hex digest".into()); }
            assets.insert(platform.clone(), Asset { name, url, size, sha256 });
        }
        Ok(Manifest { version, tag, notes_url, min_version, image_version, assets })
    }
    fn for_platform(&self) -> Result<&Asset, String> {
        let p = if cfg!(target_os = "linux") { "linux-x86_64" } else if cfg!(windows) { "windows-x86_64" } else { return Err("updates are not available on this platform".into()) };
        self.assets.get(p).ok_or_else(|| format!("release has no asset for {p}"))
    }
}
fn valid_version(v: &str) -> bool { let core = v.split('-').next().unwrap_or(""); let p: Vec<&str> = core.split('.').collect(); p.len() == 3 && p.iter().all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit())) }
fn ver_parts(v: &str) -> (u64, u64, u64) { let p: Vec<u64> = v.trim_start_matches('v').split('-').next().unwrap_or("").split('.').map(|x| x.parse().unwrap_or(0)).collect(); (p.first().copied().unwrap_or(0), p.get(1).copied().unwrap_or(0), p.get(2).copied().unwrap_or(0)) }
pub fn newer(a: &str, b: &str) -> bool { ver_parts(a) > ver_parts(b) }
fn sha256_hex(d: &[u8]) -> String { let mut h = tinydroid_core::crypto::Hash::new(tinydroid_core::crypto::SHA256); h.update(d); h.finish().iter().map(|b| format!("{b:02x}")).collect() }
fn authority_host(u: &str) -> Option<(String, String)> {
    let (scheme, rest) = u.split_once("://")?;
    let auth = rest.split('/').next().unwrap_or("");
    if auth.is_empty() || auth.contains('@') { return None; }
    let host = auth.split(':').next().unwrap_or("").to_ascii_lowercase();
    if host.is_empty() { return None; }
    Some((scheme.to_ascii_lowercase(), host))
}
fn allowed_url(u: &str) -> bool {
    let Some((scheme, host)) = authority_host(u) else { return false };
    if scheme == "https" && matches!(host.as_str(), "github.com" | "objects.githubusercontent.com" | "release-assets.githubusercontent.com") { return true; }
    // local fixture server for tests only
    scheme == "http" && matches!(host.as_str(), "127.0.0.1" | "localhost") && std::env::var_os("TINYDROID_UPDATE_TEST").is_some()
}
fn host_of(u: &str) -> Option<String> { authority_host(u).map(|(_, host)| host) }

#[cfg(target_os = "linux")]
mod http {
    use super::*;
    use std::ffi::{c_char, c_int, c_long, c_void, CStr, CString};
    use std::sync::OnceLock;
    type Init = unsafe extern "C" fn() -> *mut c_void;
    type Setopt = unsafe extern "C" fn(*mut c_void, c_int, ...) -> c_int;
    type Perform = unsafe extern "C" fn(*mut c_void) -> c_int;
    type Cleanup = unsafe extern "C" fn(*mut c_void);
    type Getinfo = unsafe extern "C" fn(*mut c_void, c_int, ...) -> c_int;
    type Strerror = unsafe extern "C" fn(c_int) -> *const c_char;
    type Global = unsafe extern "C" fn(c_long) -> c_int;
    struct Lib { init: Init, setopt: Setopt, perform: Perform, cleanup: Cleanup, getinfo: Getinfo, strerror: Strerror }
    fn lib() -> Option<&'static Lib> {
        static L: OnceLock<Option<Lib>> = OnceLock::new();
        L.get_or_init(|| unsafe {
            let h = libc::dlopen(c"libcurl.so.4".as_ptr(), libc::RTLD_NOW);
            if h.is_null() { return None; }
            let f = |n: &std::ffi::CStr| Some(libc::dlsym(h, n.as_ptr())).filter(|p| !p.is_null());
            let global: Global = std::mem::transmute(f(c"curl_global_init")?);
            global(3);
            Some(Lib { init: std::mem::transmute(f(c"curl_easy_init")?), setopt: std::mem::transmute(f(c"curl_easy_setopt")?), perform: std::mem::transmute(f(c"curl_easy_perform")?), cleanup: std::mem::transmute(f(c"curl_easy_cleanup")?), getinfo: std::mem::transmute(f(c"curl_easy_getinfo")?), strerror: std::mem::transmute(f(c"curl_easy_strerror")?) })
        }).as_ref()
    }
    struct Sink { v: Vec<u8>, max: usize, over: bool }
    unsafe extern "C" fn write_cb(p: *mut c_char, size: usize, n: usize, user: *mut c_void) -> usize {
        let s = &mut *(user as *mut Sink);
        let n = size.saturating_mul(n);
        if s.v.len().saturating_add(n) > s.max { s.over = true; return 0; }
        s.v.extend_from_slice(std::slice::from_raw_parts(p as *const u8, n));
        n
    }
    pub fn get(url: &str, max: usize) -> Result<Vec<u8>, String> {
        if !allowed_url(url) { return Err(format!("update URL is not allowed: {url}")); }
        let l = lib().ok_or("libcurl.so.4 is not available for update checks")?;
        let u = CString::new(url).map_err(|_| "URL has a null byte")?;
        let ua = CString::new(format!("TinyDroid-Next/{}", env!("CARGO_PKG_VERSION"))).unwrap();
        let mut sink = Sink { v: vec![], max, over: false };
        unsafe {
            let h = (l.init)();
            if h.is_null() { return Err("curl_easy_init failed".into()); }
            let set = |opt: c_int, val: *const c_void| (l.setopt)(h, opt, val);
            let setl = |opt: c_int, val: c_long| (l.setopt)(h, opt, val);
            set(10002, u.as_ptr() as *const c_void); // CURLOPT_URL
            set(10018, ua.as_ptr() as *const c_void); // CURLOPT_USERAGENT
            set(20011, write_cb as *const () as *const c_void); // WRITEFUNCTION
            set(10001, &mut sink as *mut Sink as *const c_void); // WRITEDATA
            setl(52, 1); // FOLLOWLOCATION
            setl(68, 5); // MAXREDIRS
            setl(45, 1); // FAILONERROR
            setl(13, 30); // TIMEOUT
            setl(78, 10); // CONNECTTIMEOUT
            setl(64, 1); // SSL_VERIFYPEER
            setl(81, 2); // SSL_VERIFYHOST
            let proto: c_long = if std::env::var_os("TINYDROID_UPDATE_TEST").is_some() { 3 } else { 2 }; // HTTPS only; HTTP+HTTPS for local fixtures
            setl(181, proto); // CURLOPT_PROTOCOLS
            (l.setopt)(h, 30117, max as i64); // CURLOPT_MAXFILESIZE_LARGE
            let code = (l.perform)(h);
            let mut resp: c_long = 0;
            (l.getinfo)(h, 0x20_0002, &mut resp as *mut c_long);
            let mut eff: *mut c_char = std::ptr::null_mut();
            (l.getinfo)(h, 0x10_0001, &mut eff as *mut *mut c_char);
            let eff = if eff.is_null() { String::new() } else { CStr::from_ptr(eff).to_string_lossy().into_owned() };
            (l.cleanup)(h);
            if code != 0 { let s = CStr::from_ptr((l.strerror)(code)).to_string_lossy().into_owned(); return Err(format!("update download failed: {s}")); }
            if sink.over { return Err("update response is too large".into()); }
            if resp != 200 { return Err(format!("update server answered HTTP {resp}")); }
            if !allowed_url(&eff) { return Err(format!("update redirect left the allowed hosts: {}", host_of(&eff).unwrap_or_default())); }
            Ok(sink.v)
        }
    }
}
#[cfg(windows)]
mod http {
    use super::*;
    use std::ffi::{c_char, c_void, CStr, CString};
    type H = isize;
    type Open = unsafe extern "system" fn(*const c_char, u32, *const c_char, *const c_char, u32) -> H;
    type OpenUrl = unsafe extern "system" fn(H, *const c_char, *const c_char, u32, u32, usize) -> H;
    type Read = unsafe extern "system" fn(H, *mut u8, u32, *mut u32) -> i32;
    type Close = unsafe extern "system" fn(H) -> i32;
    type Query = unsafe extern "system" fn(H, u32, *mut c_void, *mut u32, *mut u32) -> i32;
    struct F { open: Open, open_url: OpenUrl, read: Read, close: Close, query: Query }
    fn load() -> Option<F> {
        let f = |n: &CStr| crate::os::api::far("wininet.dll", n);
        let (o, u, r, c, q) = (f(c"InternetOpenA"), f(c"InternetOpenUrlA"), f(c"InternetReadFile"), f(c"InternetCloseHandle"), f(c"HttpQueryInfoA"));
        if [o, u, r, c, q].contains(&0) { return None; }
        unsafe { Some(F { open: std::mem::transmute(o), open_url: std::mem::transmute(u), read: std::mem::transmute(r), close: std::mem::transmute(c), query: std::mem::transmute(q) }) }
    }
    fn resolve(base: &str, loc: &str) -> String {
        if loc.starts_with("https://") || loc.starts_with("http://") { return loc.to_string(); }
        let Some((scheme, rest)) = base.split_once("://") else { return loc.to_string(); };
        let auth = rest.split('/').next().unwrap_or("");
        if loc.starts_with("//") { format!("{scheme}:{loc}") }
        else if loc.starts_with('/') { format!("{scheme}://{auth}{loc}") }
        else { format!("{}/{}", base.rsplit_once('/').map_or(base, |x| x.0), loc) }
    }
    unsafe fn fetch(f: &F, session: H, url: &str, max: usize) -> Result<Vec<u8>, String> {
        let mut cur = url.to_string();
        for _ in 0..6 {
            let c = CString::new(cur.clone()).map_err(|_| "URL has a null byte")?;
            let mut flags = 0x8000_0000u32 | 0x0400_0000 | 0x0200_0000 | 0x0000_0200; // reload, no cache write, no auto redirect, no UI
            if cur.starts_with("https://") { flags |= 0x0080_0000; }
            let h = (f.open_url)(session, c.as_ptr(), std::ptr::null(), 0, flags, 0);
            if h == 0 { return Err(format!("update request failed for {}", host_of(&cur).unwrap_or_default())); }
            let mut status = 0u32;
            let mut len = 4u32;
            let mut idx = 0u32;
            if (f.query)(h, 19 | 0x2000_0000, &mut status as *mut u32 as *mut c_void, &mut len, &mut idx) == 0 {
                (f.close)(h);
                return Err("update server sent no HTTP status".into());
            }
            if [301, 302, 303, 307, 308].contains(&status) {
                let mut buf = [0u8; 2048];
                let mut blen = buf.len() as u32;
                let mut i = 0u32;
                let q = (f.query)(h, 33, buf.as_mut_ptr() as *mut c_void, &mut blen, &mut i);
                (f.close)(h);
                if q == 0 { return Err("update server redirected without a location".into()); }
                let loc = String::from_utf8_lossy(&buf[..blen as usize]).trim_matches('\0').trim().to_string();
                let next = resolve(&cur, &loc);
                if !allowed_url(&next) { return Err(format!("update redirect left the allowed hosts: {}", host_of(&next).unwrap_or_default())); }
                cur = next;
                continue;
            }
            if status != 200 { (f.close)(h); return Err(format!("update server answered HTTP {status}")); }
            let mut out = Vec::new();
            let mut chunk = [0u8; 8192];
            let mut got = 0u32;
            loop {
                if (f.read)(h, chunk.as_mut_ptr(), chunk.len() as u32, &mut got) == 0 {
                    (f.close)(h);
                    return Err("update download failed".into());
                }
                if got == 0 { break; }
                if out.len() + got as usize > max { (f.close)(h); return Err("update response is too large".into()); }
                out.extend_from_slice(&chunk[..got as usize]);
            }
            (f.close)(h);
            return Ok(out);
        }
        Err("too many update redirects".into())
    }
    pub fn get(url: &str, max: usize) -> Result<Vec<u8>, String> {
        if !allowed_url(url) { return Err(format!("update URL is not allowed: {url}")); }
        let f = load().ok_or("wininet.dll is not available for update checks")?;
        let agent = CString::new(format!("TinyDroid-Next/{}", env!("CARGO_PKG_VERSION"))).unwrap();
        unsafe {
            let session = (f.open)(agent.as_ptr(), 0, std::ptr::null(), std::ptr::null(), 0);
            if session == 0 { return Err("cannot start WinINet for update checks".into()); }
            let r = fetch(&f, session, url, max);
            (f.close)(session);
            r
        }
    }
}
#[cfg(not(any(target_os = "linux", windows)))]
mod http {
    pub fn get(_url: &str, _max: usize) -> Result<Vec<u8>, String> { Err("update checks are not implemented on this platform yet".into()) }
}

fn hex_bytes<const N: usize>(s: &str) -> Option<[u8; N]> {
    let s = s.trim();
    if s.len() != N * 2 { return None; }
    let mut out = [0u8; N];
    for i in 0..N { out[i] = u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()?; }
    Some(out)
}
fn verify_signature(public_hex: &str, msg: &[u8], sig: &[u8]) -> bool {
    let Some(sig) = <&[u8; 64]>::try_from(sig).ok() else { return false };
    public_hex.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).any(|line| {
        let Some(pk) = hex_bytes::<32>(line) else { return false };
        crate::ed25519::verify(&pk, msg, sig)
    })
}
fn check_file(data: &str, text: &str) { let dir = Path::new(data).join("update"); let _ = std::fs::create_dir_all(&dir); let _ = std::fs::write(dir.join("check.txt"), text); }
pub fn run(data: &str, download: bool) -> Result<String, String> {
    let url = std::env::var("TINYDROID_UPDATE_URL").unwrap_or_else(|_| DEFAULT_URL.to_string());
    let body = http::get(&url, MANIFEST_LIMIT).map_err(|e| format!("{e}\nThe release page is https://github.com/{REPO}/releases"))?;
    let sig_url = format!("{url}.sig");
    let sig = http::get(&sig_url, 128).map_err(|e| format!("update signature is missing or cannot be read: {e}\nThe release page is https://github.com/{REPO}/releases"))?;
    if !verify_signature(UPDATE_KEYS, &body, &sig) {
        return Err("update manifest signature is invalid; refusing to use this release".into());
    }
    let text = String::from_utf8(body).map_err(|_| "update manifest is not UTF-8")?;
    let m = Manifest::parse(&text)?;
    let current = env!("CARGO_PKG_VERSION");
    if m.version == current || !newer(&m.version, current) {
        let msg = format!("TinyDroid-Next {current} is up to date (newest release is {}).\n{}", m.version, m.notes_url);
        check_file(data, &format!("checked\ncurrent {current}\nlatest {}\nup_to_date\n", m.version));
        return Ok(msg);
    }
    if newer(&m.min_version, current) {
        let msg = format!("TinyDroid-Next {current} is too old for an in-place update to {}. Download the full package from {} and keep only your storage folder.\n", m.version, m.notes_url);
        check_file(data, &format!("checked\ncurrent {current}\nlatest {}\nfull_package_required\n", m.version));
        return Err(msg);
    }
    let asset = m.for_platform()?;
    if !allowed_url(&asset.url) { return Err(format!("asset URL is not allowed: {}", asset.url)); }
    let mut msg = format!("Update available: TinyDroid-Next {} (current {}).\nAsset: {} ({} bytes)\nSHA256: {}\nNotes: {}", m.version, current, asset.name, asset.size, asset.sha256, m.notes_url);
    check_file(data, &format!("checked\ncurrent {current}\nlatest {}\navailable\nasset {}\n", m.version, asset.name));
    if !download { return Ok(msg); }
    let dir = Path::new(data).join("update");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let part = dir.join("asset.part");
    let bin = dir.join("asset.bin");
    let body = http::get(&asset.url, asset.size as usize + 1)?;
    if body.len() as u64 != asset.size { return Err(format!("asset size mismatch: got {} bytes, expected {}", body.len(), asset.size)); }
    let got = sha256_hex(&body);
    if got != asset.sha256 { return Err(format!("asset hash mismatch: got {got}, expected {}", asset.sha256)); }
    { let mut f = std::fs::File::create(&part).map_err(|e| format!("{}: {e}", part.display()))?; f.write_all(&body).map_err(|e| format!("{}: {e}", part.display()))?; f.sync_all().map_err(|e| format!("{}: {e}", part.display()))?; }
    put_file(&part, &bin)?;
    std::fs::write(dir.join("pending"), format!("version={}\ntag={}\nasset={}\nsha256={}\n", m.version, m.tag, asset.name, asset.sha256)).map_err(|e| format!("{}: {e}", dir.join("pending").display()))?;
    msg.push_str("\nDownloaded and verified to storage/update/asset.bin. Run --apply-update after closing TinyDroid-Next to put it in place; nothing has been replaced yet.\n");
    Ok(msg)
}

/// Called after the new program has repaired the image and opened the device.
/// A pending boot marker means a helper is waiting to see whether this version starts.
pub fn booted(data: &str) {
    let dir = Path::new(data).join("update");
    if dir.join("boot").exists() {
        let _ = std::fs::write(dir.join("healthy"), format!("version={}\npid={}\n", env!("CARGO_PKG_VERSION"), std::process::id()));
        let _ = std::fs::remove_file(dir.join("boot"));
    }
}

fn fail(dir: &Path, msg: impl AsRef<str>) -> i32 {
    let msg = msg.as_ref();
    let _ = std::fs::write(dir.join("error.txt"), format!("{msg}\n"));
    eprintln!("update: {msg}");
    1
}

/// Start a freshly replaced program. Linux can report ETXTBSY for a moment after a write;
/// Windows can report a sharing violation while a scanner is still looking at the file.
fn spawn_program(target: &str, args: &[&str]) -> std::io::Result<std::process::Child> {
    let mut last = None;
    for i in 0..50 {
        match std::process::Command::new(target).args(args).spawn() {
            Ok(c) => return Ok(c),
            Err(e) => {
                let retry = e.raw_os_error() == Some(26) || (cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)));
                if !retry || i == 49 { return Err(e); }
                last = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
    }
    Err(last.unwrap())
}
fn helper_name() -> &'static str { if cfg!(windows) { "helper.exe" } else { "helper" } }
#[cfg(unix)]
fn set_executable(p: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).map_err(|e| format!("cannot mark {} executable: {e}", p.display()))
}
#[cfg(not(unix))]
fn set_executable(_p: &Path) -> Result<(), String> { Ok(()) }
#[cfg(not(windows))]
fn put_file(from: &Path, to: &Path) -> Result<(), String> { std::fs::rename(from, to).map_err(|e| format!("{} -> {}: {e}", from.display(), to.display())) }
#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" { fn MoveFileExW(a: *const u16, b: *const u16, f: u32) -> i32; }
#[cfg(windows)]
fn put_file(from: &Path, to: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    let a: Vec<u16> = from.as_os_str().encode_wide().chain([0]).collect();
    let b: Vec<u16> = to.as_os_str().encode_wide().chain([0]).collect();
    let mut last = String::new();
    for i in 0..50 {
        if unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), 1 | 8) } != 0 { return Ok(()); }
        last = std::io::Error::last_os_error().to_string();
        if i < 49 { std::thread::sleep(std::time::Duration::from_millis(100)); }
    }
    Err(format!("{} -> {}: {last}", from.display(), to.display()))
}
#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" { fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize; fn WaitForSingleObject(h: isize, ms: u32) -> u32; fn CloseHandle(h: isize) -> i32; }
#[cfg(windows)]
fn wait_parent(pid: u32, _dir: &Path) -> Result<(), String> {
    if pid == 0 { return Ok(()); }
    unsafe {
        let h = OpenProcess(0x0010_0000, 0, pid);
        if h == 0 { return Ok(()); }
        let r = WaitForSingleObject(h, 30_000);
        CloseHandle(h);
        if r == 0 { Ok(()) } else { Err(format!("the running program (process {pid}) did not close")) }
    }
}

#[cfg(target_os = "linux")]
fn parent_alive(pid: u32) -> bool {
    let s = match std::fs::read_to_string(format!("/proc/{pid}/stat")) { Ok(s) => s, Err(_) => return false };
    // the state follows the name in parentheses; a zombie has already ended
    s.rsplit_once(") ").and_then(|(_, rest)| rest.split(' ').next()).is_some_and(|state| state != "Z" && state != "X")
}
#[cfg(target_os = "linux")]
fn wait_parent(pid: u32, _dir: &Path) -> Result<(), String> {
    if pid == 0 { return Ok(()); }
    for _ in 0..300 {
        if !parent_alive(pid) { return Ok(()); }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err(format!("the running program (process {pid}) did not close"))
}

/// Swap in the verified program after the old process has gone. This runs in a
/// copy of the old program kept in storage/update/helper, so it can restore the
/// old program if the new one does not reach the healthy marker.
#[cfg(any(target_os = "linux", windows))]
pub fn apply_helper(args: &[String]) -> i32 {
    // --apply-helper <pid> <data> <target> <sha256> -- <launch args...>
    let (pid, data, target, sha) = match (args.get(1), args.get(2), args.get(3), args.get(4)) {
        (Some(p), Some(d), Some(t), Some(s)) => (p.parse::<u32>().unwrap_or(u32::MAX), d.as_str(), t.as_str(), s.as_str()),
        _ => { eprintln!("update: bad apply helper arguments"); return 2; }
    };
    let launch: Vec<&str> = args.iter().skip_while(|a| a.as_str() != "--").skip(1).map(String::as_str).collect();
    let dir = Path::new(data).join("update");
    let boot = dir.join("boot");
    let healthy = dir.join("healthy");
    let asset = dir.join("asset.bin");
    let pending = dir.join("pending");
    let _ = std::fs::remove_file(dir.join("error.txt"));
    let fail = |m: String| fail(&dir, m);
    if let Err(e) = wait_parent(pid, &dir) { return fail(e); }
    let data_bytes = match std::fs::read(&asset) { Ok(b) => b, Err(e) => return fail(format!("cannot read {}: {e}", asset.display())) };
    if sha256_hex(&data_bytes) != sha { return fail("downloaded file no longer matches its SHA256".into()); }
    let next = std::path::PathBuf::from(format!("{target}.next"));
    let prev = std::path::PathBuf::from(format!("{target}.previous"));
    if let Err(e) = std::fs::copy(&asset, &next) { return fail(format!("cannot write {}: {e}", next.display())); }
    if let Err(e) = set_executable(&next) { let _ = std::fs::remove_file(&next); return fail(e); }
    if let Ok(f) = std::fs::OpenOptions::new().write(true).open(&next) { let _ = f.sync_all(); }
    let _ = std::fs::remove_file(&healthy);
    if let Err(e) = std::fs::write(&boot, format!("sha256={sha}\n")) { let _ = std::fs::remove_file(&next); return fail(format!("cannot write boot marker: {e}")); }
    if let Err(e) = put_file(Path::new(target), &prev) { let _ = std::fs::remove_file(&next); let _ = std::fs::remove_file(&boot); return fail(format!("cannot move the current program aside: {e}")); }
    if let Err(e) = put_file(&next, Path::new(target)) {
        let _ = put_file(&prev, Path::new(target));
        let _ = std::fs::remove_file(&next);
        let _ = std::fs::remove_file(&boot);
        return fail(format!("cannot put the new program in place: {e}"));
    }
    let mut child = match spawn_program(target, &launch) {
        Ok(c) => c,
        Err(e) => {
            let _ = put_file(&prev, Path::new(target));
            let _ = std::fs::remove_file(&boot);
            return fail(format!("cannot start the new program: {e}"));
        }
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let mut started = false;
    loop {
        if healthy.exists() { started = true; break; }
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(_) => break,
        }
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let _ = std::fs::remove_file(dir.join(helper_name()));
    if started {
        let _ = std::fs::remove_file(&boot);
        let _ = std::fs::remove_file(&pending);
        let _ = std::fs::remove_file(&asset);
        return 0;
    }
    let _ = std::fs::remove_file(&healthy);
    let _ = std::fs::remove_file(&boot);
    if let Err(e) = put_file(&prev, Path::new(target)) {
        return fail(format!("the new program did not start, and the old program could not be restored: {e}"));
    }
    let _ = spawn_program(target, &launch);
    fail("the new program did not start; the previous program was restored".into())
}

/// Put <program>.previous back after the current process exits. Used when a
/// new version starts but behaves badly in ways the health marker cannot see.
#[cfg(any(target_os = "linux", windows))]
pub fn rollback_helper(args: &[String]) -> i32 {
    // --rollback-helper <pid> <data> <target> -- <launch args...>
    let (pid, data, target) = match (args.get(1), args.get(2), args.get(3)) {
        (Some(p), Some(d), Some(t)) => (p.parse::<u32>().unwrap_or(u32::MAX), d.as_str(), t.as_str()),
        _ => { eprintln!("update: bad rollback helper arguments"); return 2; }
    };
    let launch: Vec<&str> = args.iter().skip_while(|a| a.as_str() != "--").skip(1).map(String::as_str).collect();
    let dir = Path::new(data).join("update");
    let boot = dir.join("boot");
    let healthy = dir.join("healthy");
    let prev = std::path::PathBuf::from(format!("{target}.previous"));
    let aside = std::path::PathBuf::from(format!("{target}.rolled-back"));
    let _ = std::fs::remove_file(dir.join("error.txt"));
    let fail = |m: String| fail(&dir, m);
    if let Err(e) = wait_parent(pid, &dir) { return fail(e); }
    if !prev.is_file() || prev.metadata().map_or(true, |m| m.len() == 0) { return fail("there is no previous program to roll back to".into()); }
    let _ = std::fs::remove_file(&healthy);
    if let Err(e) = std::fs::write(&boot, "rollback\n") { return fail(format!("cannot write boot marker: {e}")); }
    let _ = std::fs::remove_file(&aside);
    if let Err(e) = put_file(Path::new(target), &aside) { let _ = std::fs::remove_file(&boot); return fail(format!("cannot move the current program aside: {e}")); }
    if let Err(e) = put_file(&prev, Path::new(target)) {
        let _ = put_file(&aside, Path::new(target));
        let _ = std::fs::remove_file(&boot);
        return fail(format!("cannot restore the previous program: {e}"));
    }
    let mut child = match spawn_program(target, &launch) {
        Ok(c) => c,
        Err(e) => {
            let _ = put_file(Path::new(target), &prev);
            let _ = put_file(&aside, Path::new(target));
            let _ = std::fs::remove_file(&boot);
            return fail(format!("cannot start the previous program: {e}"));
        }
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let mut started = false;
    loop {
        if healthy.exists() { started = true; break; }
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(_) => break,
        }
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let _ = std::fs::remove_file(dir.join(helper_name()));
    if started {
        let _ = std::fs::remove_file(&boot);
        let _ = std::fs::remove_file(&aside);
        return 0;
    }
    let _ = std::fs::remove_file(&healthy);
    let _ = std::fs::remove_file(&boot);
    if let Err(e) = put_file(&aside, Path::new(target)) {
        return fail(format!("the previous program did not start, and the current program could not be restored: {e}"));
    }
    fail("the previous program did not start; the current program was restored".into())
}

/// Start the helper that replaces this program after this process exits.
#[cfg(any(target_os = "linux", windows))]
pub fn apply(data: &str) -> Result<String, String> {
    let dir = Path::new(data).join("update");
    let pending = dir.join("pending");
    let text = std::fs::read_to_string(&pending).map_err(|e| format!("{}: {e}", pending.display()))?;
    let sha = text.lines().find_map(|l| l.strip_prefix("sha256=")).ok_or("pending update has no sha256")?.to_string();
    if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) { return Err("pending update has a bad sha256".into()); }
    let asset = dir.join("asset.bin");
    let bytes = std::fs::read(&asset).map_err(|e| format!("{}: {e}", asset.display()))?;
    if sha256_hex(&bytes) != sha { return Err("downloaded file no longer matches its SHA256".into()); }
    let target = std::env::current_exe().map_err(|e| format!("cannot find the current program: {e}"))?;
    if !target.is_file() { return Err(format!("current program {} is not a file", target.display())); }
    let data_abs = std::path::absolute(data).map_err(|e| format!("{data}: {e}"))?;
    let helper = dir.join(helper_name());
    let part = dir.join("helper.part");
    std::fs::copy(&target, &part).map_err(|e| format!("cannot copy the helper: {e}"))?;
    set_executable(&part)?;
    put_file(&part, &helper).map_err(|e| format!("cannot place the helper: {e}"))?;
    let launch = std::env::args().skip(1).filter(|a| !matches!(a.as_str(), "--apply-update" | "--download-update" | "--check-update")).collect::<Vec<_>>();
    let mut cmd = std::process::Command::new(&helper);
    cmd.arg("--apply-helper").arg(std::process::id().to_string()).arg(&data_abs).arg(&target).arg(&sha).arg("--").args(&launch);
    cmd.spawn().map_err(|e| format!("cannot start the update helper: {e}"))?;
    let _ = std::fs::remove_file(dir.join("error.txt"));
    Ok(format!("Update helper started for {}. Close TinyDroid-Next now if it is open. The helper checks the file, keeps the previous program, and restores it if the new one does not start healthy.", text.lines().find_map(|l| l.strip_prefix("version=")).unwrap_or("the new version")))
}

/// Start the helper that restores <program>.previous after this process exits.
#[cfg(any(target_os = "linux", windows))]
pub fn rollback(data: &str) -> Result<String, String> {
    let target = std::env::current_exe().map_err(|e| format!("cannot find the current program: {e}"))?;
    let prev = std::path::PathBuf::from(format!("{}.previous", target.display()));
    if !prev.is_file() { return Err(format!("no previous program at {}", prev.display())); }
    let dir = Path::new(data).join("update");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let data_abs = std::path::absolute(data).map_err(|e| format!("{data}: {e}"))?;
    let helper = dir.join(helper_name());
    let part = dir.join("helper.part");
    std::fs::copy(&target, &part).map_err(|e| format!("cannot copy the helper: {e}"))?;
    set_executable(&part)?;
    put_file(&part, &helper).map_err(|e| format!("cannot place the helper: {e}"))?;
    let launch = std::env::args().skip(1).filter(|a| !matches!(a.as_str(), "--rollback" | "--apply-update" | "--download-update" | "--check-update")).collect::<Vec<_>>();
    let mut cmd = std::process::Command::new(&helper);
    cmd.arg("--rollback-helper").arg(std::process::id().to_string()).arg(&data_abs).arg(&target).arg("--").args(&launch);
    cmd.spawn().map_err(|e| format!("cannot start the rollback helper: {e}"))?;
    let _ = std::fs::remove_file(dir.join("error.txt"));
    Ok(format!("Rollback helper started for {}. Close TinyDroid-Next now if it is open. It restores {} and starts it again.", target.display(), prev.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_and_manifest() {
        assert!(newer("0.12.0", "0.11.5") && newer("1.0.0", "0.99.99") && !newer("0.11.5", "0.11.5") && !newer("0.11.4", "0.11.5"));
        assert!(valid_version("0.11.5") && !valid_version("0.11") && !valid_version("v1.2.3"));
        let s = r#"{"version":"0.12.0","tag":"v0.12.0","notes_url":"https://github.com/SrwR16/tinydroid-next/releases/tag/v0.12.0","min_version":"0.11.0","image_version":"1","assets":{"linux-x86_64":{"name":"tinydroid-0.12.0-linux-x86_64","url":"https://github.com/SrwR16/tinydroid-next/releases/download/v0.12.0/tinydroid-0.12.0-linux-x86_64","size":42,"sha256":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"}}}"#;
        let m = Manifest::parse(s).unwrap();
        assert_eq!(m.version, "0.12.0");
        assert_eq!(m.for_platform().unwrap().size, 42);
        assert!(Manifest::parse(&s.replace("0.12.0-linux", "../evil")).is_err());
        assert!(Manifest::parse(&s.replace("v0.12.0", "v0.12.1")).is_err());
        assert!(!allowed_url("https://example.com/update.json") && !allowed_url("http://github.com/x"));
        assert!(!allowed_url("https://github.com@evil.example/update.json") && !allowed_url("https://github.com:443@evil.example/x"));
        assert!(allowed_url("https://github.com/SrwR16/tinydroid-next/releases/latest/download/update.json"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn apply_helper_swaps_and_rolls_back() {
        use std::os::unix::fs::PermissionsExt;
        // the asset must be what the helper swaps in; make the new script be the asset
        let base = std::env::temp_dir().join(format!("tinydroid-update-ok-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let data = base.join("data");
        let dir = data.join("update");
        std::fs::create_dir_all(&dir).unwrap();
        let target = base.join("tinydroid");
        std::fs::write(&target, "#!/bin/sh\necho old >> \"$1\"\n").unwrap();
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).unwrap();
        let launch = base.join("launch.log");
        let script = format!("#!/bin/sh\necho \"version={}\\npid=1\\n\" > \"{}/healthy\"\nsleep 0.2\n", env!("CARGO_PKG_VERSION"), dir.display());
        std::fs::write(dir.join("asset.bin"), script.as_bytes()).unwrap();
        let sha = sha256_hex(script.as_bytes());
        std::fs::write(dir.join("pending"), format!("version=0.12.0\nsha256={sha}\n")).unwrap();
        let args = vec!["--apply-helper".into(), "0".into(), data.to_string_lossy().into_owned(), target.to_string_lossy().into_owned(), sha, "--".into(), launch.to_string_lossy().into_owned()];
        assert_eq!(apply_helper(&args), 0);
        assert!(dir.join("healthy").exists());
        assert!(!dir.join("pending").exists() && !dir.join("asset.bin").exists());
        assert!(std::fs::read_to_string(&target).unwrap().contains("version="));
        assert!(base.join("tinydroid.previous").exists());
        // a new program that exits at once is rolled back
        let base2 = std::env::temp_dir().join(format!("tinydroid-update-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base2);
        let data2 = base2.join("data");
        let dir2 = data2.join("update");
        std::fs::create_dir_all(&dir2).unwrap();
        let target2 = base2.join("tinydroid");
        let old = "#!/bin/sh\necho old-restarted >> \"$1\"\n";
        std::fs::write(&target2, old).unwrap();
        std::fs::set_permissions(&target2, std::fs::Permissions::from_mode(0o755)).unwrap();
        let launch2 = base2.join("launch.log");
        let bad = "#!/bin/sh\nexit 1\n";
        std::fs::write(dir2.join("asset.bin"), bad).unwrap();
        let sha2 = sha256_hex(bad.as_bytes());
        std::fs::write(dir2.join("pending"), format!("version=0.12.0\nsha256={sha2}\n")).unwrap();
        let args2 = vec!["--apply-helper".into(), "0".into(), data2.to_string_lossy().into_owned(), target2.to_string_lossy().into_owned(), sha2, "--".into(), launch2.to_string_lossy().into_owned()];
        assert_eq!(apply_helper(&args2), 1);
        assert_eq!(std::fs::read_to_string(&target2).unwrap(), old);
        assert!(dir2.join("error.txt").exists());
        assert!(!dir2.join("boot").exists() && !dir2.join("healthy").exists());
        std::thread::sleep(std::time::Duration::from_millis(200));
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&base2);
    }

    #[test]
    fn signatures_are_checked() {
        let pk = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";
        let sig = {
            let h = "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b";
            hex_bytes::<64>(h).unwrap()
        };
        assert!(verify_signature(pk, b"", &sig));
        assert!(!verify_signature(pk, b"x", &sig));
        assert!(!verify_signature("not a key", b"", &sig));
        assert!(UPDATE_KEYS.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).all(|l| hex_bytes::<32>(l).is_some()));
        assert!(verify_signature(&format!("{pk}\n{}", "0".repeat(64)), b"", &sig));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn rollback_restores_previous_or_keeps_current() {
        use std::os::unix::fs::PermissionsExt;
        fn make(name: &str, target_body: &str, prev_body: &str) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf, Vec<String>) {
            let base = std::env::temp_dir().join(format!("tinydroid-rollback-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&base);
            let data = base.join("data");
            std::fs::create_dir_all(data.join("update")).unwrap();
            let target = base.join("tinydroid");
            std::fs::write(&target, target_body).unwrap();
            std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).unwrap();
            let prev = base.join("tinydroid.previous");
            std::fs::write(&prev, prev_body).unwrap();
            std::fs::set_permissions(&prev, std::fs::Permissions::from_mode(0o755)).unwrap();
            let launch = base.join("launch.log");
            let args = vec!["--rollback-helper".into(), "0".into(), data.to_string_lossy().into_owned(), target.to_string_lossy().into_owned(), "--".into(), launch.to_string_lossy().into_owned()];
            (base, data, target, args)
        }
        let base = std::env::temp_dir().join(format!("tinydroid-rollback-ok-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let data = base.join("data");
        let dir = data.join("update");
        std::fs::create_dir_all(&dir).unwrap();
        let target = base.join("tinydroid");
        let old = format!("#!/bin/sh\necho \"version={}\\npid=1\\n\" > \"{}/healthy\"\nsleep 0.2\n", env!("CARGO_PKG_VERSION"), dir.display());
        std::fs::write(&target, "#!/bin/sh\nexit 1\n").unwrap();
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).unwrap();
        let prev = base.join("tinydroid.previous");
        std::fs::write(&prev, &old).unwrap();
        std::fs::set_permissions(&prev, std::fs::Permissions::from_mode(0o755)).unwrap();
        let launch = base.join("launch.log");
        let args = vec!["--rollback-helper".into(), "0".into(), data.to_string_lossy().into_owned(), target.to_string_lossy().into_owned(), "--".into(), launch.to_string_lossy().into_owned()];
        assert_eq!(rollback_helper(&args), 0);
        assert_eq!(std::fs::read_to_string(&target).unwrap(), old);
        assert!(!prev.exists() && !base.join("tinydroid.rolled-back").exists());
        let _ = std::fs::remove_dir_all(&base);
        let (base2, data2, target2, args2) = make("bad", "#!/bin/sh\necho current\n", "#!/bin/sh\nexit 1\n");
        assert_eq!(rollback_helper(&args2), 1);
        assert_eq!(std::fs::read_to_string(&target2).unwrap(), "#!/bin/sh\necho current\n");
        assert!(data2.join("update").join("error.txt").exists());
        let _ = std::fs::remove_dir_all(&base2);
    }
}
