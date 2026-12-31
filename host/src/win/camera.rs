//! The webcam on Windows: Media Foundation Source Reader gives NV12, YUY2 or RGB32 frames,
//! which are converted to NV21 for Android's Camera1 API. Media Foundation is loaded at runtime.
use super::api::far;
use crate::nv21;
use std::ffi::{c_void, CStr};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[repr(C)] #[derive(Clone, Copy)]
struct Guid { d1: u32, d2: u16, d3: u16, d4: [u8; 8] }
const SRC_TYPE: Guid = Guid { d1: 0xc60ac5fe, d2: 0x252a, d3: 0x478f, d4: [0xa0, 0xef, 0xbc, 0x8f, 0xa5, 0xf7, 0xca, 0xd3] };
const SRC_VIDCAP: Guid = Guid { d1: 0x8ac3587a, d2: 0x4ae7, d3: 0x42d8, d4: [0x99, 0xe0, 0x0a, 0x60, 0x13, 0xee, 0xf9, 0x0f] };
const MT_MAJOR: Guid = Guid { d1: 0x48eba18e, d2: 0xf8c9, d3: 0x4687, d4: [0xbf, 0x11, 0x0a, 0x74, 0xc9, 0xf9, 0x6a, 0x8f] };
const MT_SUBTYPE: Guid = Guid { d1: 0xf7e34c9a, d2: 0x42e8, d3: 0x4714, d4: [0xb7, 0x4b, 0xcb, 0x29, 0xd7, 0x2c, 0x35, 0xe5] };
const MT_VIDEO: Guid = Guid { d1: 0x73646976, d2: 0, d3: 0x0010, d4: [0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71] };
const MT_FRAME_SIZE: Guid = Guid { d1: 0x1652c33d, d2: 0xd6b2, d3: 0x4012, d4: [0xb8, 0x34, 0x72, 0x03, 0x08, 0x49, 0xa3, 0x7d] };
const FMT_NV12: Guid = Guid { d1: 0x3231564e, d2: 0, d3: 0x0010, d4: [0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71] };
const FMT_YUY2: Guid = Guid { d1: 0x32595559, d2: 0, d3: 0x0010, d4: [0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71] };
const FMT_RGB32: Guid = Guid { d1: 22, d2: 0, d3: 0x0010, d4: [0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71] };
const FIRST_VIDEO: u32 = 0xffff_fffc;

struct Mf {
    create_attrs: unsafe extern "system" fn(*mut *mut c_void, u32) -> i32,
    create_mt: unsafe extern "system" fn(*mut *mut c_void) -> i32,
    create_device: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32,
    enum_devices: unsafe extern "system" fn(*mut c_void, *mut *mut *mut c_void, *mut u32) -> i32,
    create_reader: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> i32,
    co_task_free: unsafe extern "system" fn(*mut c_void),
}
fn sym(n: &CStr) -> usize {
    let x = far("mfplat.dll", n);
    if x != 0 { return x; }
    let y = far("mf.dll", n);
    if y != 0 { return y; }
    far("mfreadwrite.dll", n)
}
fn ole(n: &CStr) -> usize { let x = far("ole32.dll", n); if x != 0 { x } else { far("combase.dll", n) } }
fn mf() -> Option<&'static Mf> {
    static M: OnceLock<Option<Mf>> = OnceLock::new();
    M.get_or_init(|| unsafe {
        let co_init = ole(c"CoInitializeEx");
        if co_init != 0 {
            let f: unsafe extern "system" fn(*mut c_void, u32) -> i32 = std::mem::transmute(co_init);
            f(std::ptr::null_mut(), 2);
        }
        let start = sym(c"MFStartup");
        let free = ole(c"CoTaskMemFree");
        if start == 0 || free == 0 { return None; }
        let start: unsafe extern "system" fn(u32, u32) -> i32 = std::mem::transmute(start);
        if start(0x0002_0070, 1) < 0 { return None; }
        let f = |n: &CStr| sym(n);
        let arr = [f(c"MFCreateAttributes"), f(c"MFCreateMediaType"), f(c"MFCreateDeviceSource"), f(c"MFEnumDeviceSources"), f(c"MFCreateSourceReaderFromMediaSource")];
        if arr.contains(&0) { return None; }
        Some(Mf {
            create_attrs: std::mem::transmute(arr[0]), create_mt: std::mem::transmute(arr[1]),
            create_device: std::mem::transmute(arr[2]), enum_devices: std::mem::transmute(arr[3]),
            create_reader: std::mem::transmute(arr[4]),
            co_task_free: std::mem::transmute(free),
        })
    }).as_ref()
}
unsafe fn release(p: *mut c_void) {
    if p.is_null() { return; }
    let vt = *(p as *mut *const *const c_void);
    let f: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*vt.add(2));
    f(p);
}
unsafe fn set_guid(o: *mut c_void, k: &Guid, v: &Guid) -> i32 {
    let vt = *(o as *mut *const *const c_void);
    let f: unsafe extern "system" fn(*mut c_void, *const Guid, *const Guid) -> i32 = std::mem::transmute(*vt.add(24));
    f(o, k, v)
}
unsafe fn set_u64(o: *mut c_void, k: &Guid, v: u64) -> i32 {
    let vt = *(o as *mut *const *const c_void);
    let f: unsafe extern "system" fn(*mut c_void, *const Guid, u64) -> i32 = std::mem::transmute(*vt.add(22));
    f(o, k, v)
}
unsafe fn get_u64(o: *mut c_void, k: &Guid, v: &mut u64) -> i32 {
    let vt = *(o as *mut *const *const c_void);
    let f: unsafe extern "system" fn(*mut c_void, *const Guid, *mut u64) -> i32 = std::mem::transmute(*vt.add(8));
    f(o, k, v)
}
unsafe fn reader_select(r: *mut c_void, on: bool) -> i32 {
    let vt = *(r as *mut *const *const c_void);
    let f: unsafe extern "system" fn(*mut c_void, u32, i32) -> i32 = std::mem::transmute(*vt.add(4));
    f(r, FIRST_VIDEO, on as i32)
}
unsafe fn reader_set_type(r: *mut c_void, mt: *mut c_void) -> i32 {
    let vt = *(r as *mut *const *const c_void);
    let f: unsafe extern "system" fn(*mut c_void, u32, *mut u32, *mut c_void) -> i32 = std::mem::transmute(*vt.add(7));
    f(r, FIRST_VIDEO, std::ptr::null_mut(), mt)
}
unsafe fn reader_cur_type(r: *mut c_void, out: &mut *mut c_void) -> i32 {
    let vt = *(r as *mut *const *const c_void);
    let f: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 = std::mem::transmute(*vt.add(6));
    f(r, FIRST_VIDEO, out)
}
unsafe fn reader_read(r: *mut c_void, sample: &mut *mut c_void, flags: &mut u32) -> i32 {
    let vt = *(r as *mut *const *const c_void);
    let f: unsafe extern "system" fn(*mut c_void, u32, u32, *mut u32, *mut u32, *mut i64, *mut *mut c_void) -> i32 = std::mem::transmute(*vt.add(9));
    let mut actual = 0u32;
    let mut ts = 0i64;
    f(r, FIRST_VIDEO, 0, &mut actual, flags, &mut ts, sample)
}
unsafe fn sample_buffer(s: *mut c_void, out: &mut *mut c_void) -> i32 {
    let vt = *(s as *mut *const *const c_void);
    let f: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 = std::mem::transmute(*vt.add(41));
    f(s, out)
}
unsafe fn buf_lock(b: *mut c_void, p: &mut *mut u8, max: &mut u32, cur: &mut u32) -> i32 {
    let vt = *(b as *mut *const *const c_void);
    let f: unsafe extern "system" fn(*mut c_void, *mut *mut u8, *mut u32, *mut u32) -> i32 = std::mem::transmute(*vt.add(3));
    f(b, p, max, cur)
}
unsafe fn buf_unlock(b: *mut c_void) -> i32 {
    let vt = *(b as *mut *const *const c_void);
    let f: unsafe extern "system" fn(*mut c_void) -> i32 = std::mem::transmute(*vt.add(4));
    f(b)
}

#[derive(Default)]
pub struct Cam { reader: *mut c_void, source: *mut c_void, w: u32, h: u32, fmt: u8, again: Option<Instant> }

pub fn count() -> usize {
    let Some(m) = mf() else { return 0; };
    unsafe {
        let mut attrs: *mut c_void = std::ptr::null_mut();
        if (m.create_attrs)(&mut attrs, 1) < 0 || attrs.is_null() { return 0; }
        if set_guid(attrs, &SRC_TYPE, &SRC_VIDCAP) < 0 { release(attrs); return 0; }
        let mut list: *mut *mut c_void = std::ptr::null_mut();
        let mut n = 0u32;
        let hr = (m.enum_devices)(attrs, &mut list, &mut n);
        let count = if hr >= 0 { n as usize } else { 0 };
        if hr >= 0 && !list.is_null() {
            for i in 0..n as usize { release(*list.add(i)); }
            (m.co_task_free)(list as *mut c_void);
        }
        release(attrs);
        count
    }
}

impl Cam {
    pub fn open(&mut self, width: u32, height: u32) -> bool {
        self.close();
        let now = Instant::now();
        if self.again.is_some_and(|a| now < a) { return false; }
        let Some(m) = mf() else { self.again = Some(now + Duration::from_secs(5)); return false; };
        let w = (width.clamp(16, 4096)) & !1;
        let h = (height.clamp(16, 4096)) & !1;
        unsafe {
            let mut attrs: *mut c_void = std::ptr::null_mut();
            if (m.create_attrs)(&mut attrs, 1) < 0 || attrs.is_null() { self.again = Some(now + Duration::from_secs(5)); return false; }
            if set_guid(attrs, &SRC_TYPE, &SRC_VIDCAP) < 0 { release(attrs); self.again = Some(now + Duration::from_secs(5)); return false; }
            let mut source: *mut c_void = std::ptr::null_mut();
            let hr = (m.create_device)(attrs, &mut source);
            release(attrs);
            if hr < 0 || source.is_null() { self.again = Some(now + Duration::from_secs(5)); return false; }
            let mut reader: *mut c_void = std::ptr::null_mut();
            if (m.create_reader)(source, std::ptr::null_mut(), &mut reader) < 0 || reader.is_null() { release(source); self.again = Some(now + Duration::from_secs(5)); return false; }
            reader_select(reader, true);
            let mut chosen = None;
            for (fmt, sub) in [(0u8, FMT_NV12), (1, FMT_YUY2), (2, FMT_RGB32)] {
                for with_size in [true, false] {
                    let mut mt: *mut c_void = std::ptr::null_mut();
                    if (m.create_mt)(&mut mt) < 0 || mt.is_null() { continue; }
                    set_guid(mt, &MT_MAJOR, &MT_VIDEO);
                    set_guid(mt, &MT_SUBTYPE, &sub);
                    if with_size { set_u64(mt, &MT_FRAME_SIZE, ((w as u64) << 32) | h as u64); }
                    let hr = reader_set_type(reader, mt);
                    release(mt);
                    if hr >= 0 {
                        let (mut aw, mut ah) = (w, h);
                        let mut cur: *mut c_void = std::ptr::null_mut();
                        if reader_cur_type(reader, &mut cur) >= 0 && !cur.is_null() {
                            let mut sz = 0u64;
                            if get_u64(cur, &MT_FRAME_SIZE, &mut sz) >= 0 && sz != 0 {
                                aw = (sz >> 32) as u32; ah = (sz & 0xffff_ffff) as u32;
                            }
                            release(cur);
                        }
                        if aw >= 16 && ah >= 16 { chosen = Some((fmt, aw & !1, ah & !1)); break; }
                    }
                }
                if chosen.is_some() { break; }
            }
            let Some((fmt, aw, ah)) = chosen else { release(reader); release(source); self.again = Some(now + Duration::from_secs(5)); return false; };
            self.reader = reader; self.source = source; self.w = aw; self.h = ah; self.fmt = fmt; self.again = None;
            true
        }
    }
    pub fn size(&self) -> (u32, u32) { (self.w, self.h) }
    pub fn read(&mut self, out: &mut [u8]) -> usize {
        if self.reader.is_null() || self.w == 0 || self.h == 0 { return 0; }
        let need = (self.w as usize) * (self.h as usize) * 3 / 2;
        if out.len() < need { return 0; }
        unsafe {
            let mut sample: *mut c_void = std::ptr::null_mut();
            let mut flags = 0u32;
            for _ in 0..4 {
                let hr = reader_read(self.reader, &mut sample, &mut flags);
                if hr < 0 { release(sample); return 0; }
                if !sample.is_null() { break; }
                if flags & 3 != 0 { return 0; }
            }
            if sample.is_null() { return 0; }
            let mut buf: *mut c_void = std::ptr::null_mut();
            let hr = sample_buffer(sample, &mut buf);
            release(sample);
            if hr < 0 || buf.is_null() { release(buf); return 0; }
            let (mut ptr, mut max, mut cur) = (std::ptr::null_mut::<u8>(), 0u32, 0u32);
            let hr = buf_lock(buf, &mut ptr, &mut max, &mut cur);
            let mut ok = false;
            if hr >= 0 && !ptr.is_null() {
                let src = std::slice::from_raw_parts(ptr, cur as usize);
                ok = match self.fmt { 0 => nv21::nv12(src, self.w as usize, self.h as usize, out), 1 => nv21::yuy2(src, self.w as usize, self.h as usize, out), _ => nv21::rgb32(src, self.w as usize, self.h as usize, out) };
                buf_unlock(buf);
            }
            release(buf);
            if ok { need } else { 0 }
        }
    }
    pub fn close(&mut self) {
        if !self.reader.is_null() { unsafe { release(self.reader); } self.reader = std::ptr::null_mut(); }
        if !self.source.is_null() { unsafe { release(self.source); } self.source = std::ptr::null_mut(); }
        self.w = 0; self.h = 0; self.fmt = 0;
    }
}
