//! Safe update checks for TinyDroid-Next. This first slice fetches and validates the release manifest and can download
//! and verify a pending program. It never replaces a running program and never touches storage/data.
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

const REPO: &str = "SrwR16/tinydroid-next";
const DEFAULT_URL: &str = "https://github.com/SrwR16/tinydroid-next/releases/latest/download/update.json";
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
#[cfg(not(target_os = "linux"))]
mod http {
    pub fn get(_url: &str, _max: usize) -> Result<Vec<u8>, String> { Err("update checks are not implemented on this platform yet".into()) }
}

fn check_file(data: &str, text: &str) { let dir = Path::new(data).join("update"); let _ = std::fs::create_dir_all(&dir); let _ = std::fs::write(dir.join("check.txt"), text); }
pub fn run(data: &str, download: bool) -> Result<String, String> {
    let url = std::env::var("TINYDROID_UPDATE_URL").unwrap_or_else(|_| DEFAULT_URL.to_string());
    let body = http::get(&url, MANIFEST_LIMIT).map_err(|e| format!("{e}\nThe release page is https://github.com/{REPO}/releases"))?;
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
    std::fs::rename(&part, &bin).map_err(|e| format!("{}: {e}", bin.display()))?;
    std::fs::write(dir.join("pending"), format!("version={}\ntag={}\nasset={}\nsha256={}\n", m.version, m.tag, asset.name, asset.sha256)).map_err(|e| format!("{}: {e}", dir.join("pending").display()))?;
    msg.push_str("\nDownloaded and verified to storage/update/asset.bin. Apply support is the next step; nothing has been replaced.\n");
    Ok(msg)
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
}
