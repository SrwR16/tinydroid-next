//! The speaker: eight pieces of 20 ms go round. winmm is loaded with the first sound and does
//! not cost anything before.
use super::api::*;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
const N: usize = 8;
const FRAMES: usize = 960;
#[repr(C)] struct Format { tag: u16, ch: u16, rate: u32, bytes: u32, align: u16, bits: u16, more: u16 }
#[repr(C)] struct Head { data: *mut u8, len: u32, rec: u32, user: usize, flags: u32, loops: u32, next: usize, res: usize }
const HEAD: u32 = std::mem::size_of::<Head>() as u32;
type Open = unsafe extern "system" fn(*mut H, u32, *const Format, usize, usize, u32) -> u32;
type Do = unsafe extern "system" fn(H, *mut Head, u32) -> u32;
type End = unsafe extern "system" fn(H) -> u32;
#[derive(Clone, Copy)]
struct Out { h: H, mem: usize, end: H, open: Open, prepare: Do, write: Do, unprepare: Do, reset: End, close: End, next: usize, quiet: u32 }
/// Nothing in here may lie in the heap: the system plays from it while pages of the heap are locked.
static mut OUT: Option<Out> = None;
/// To open and to close a speaker takes seconds if it is headphones without a wire, so somebody else waits for that (`speaker`), who uses nothing of the heap.
/// 0: nobody, 1: being opened, 2: there, 3: there is none
static STEP: AtomicU32 = AtomicU32::new(0);
/// Where its memory is when it is there
static mut MADE: usize = 0;
static mut LEFT: Vec<i16> = Vec::new();
static mut AGAIN: Option<std::time::Instant> = None;
/// Pieces that were played so far
static mut COUNT: usize = 0;
/// When the speaker took something for the last time
static mut MOVED: Option<std::time::Instant> = None;
/// Begin to open it. False: there is nothing to do it with.
unsafe fn open() -> bool {
    let f = |n: &std::ffi::CStr| far("winmm.dll", n);
    let (o_, p, w, u, r, c) = (f(c"waveOutOpen"), f(c"waveOutPrepareHeader"), f(c"waveOutWrite"), f(c"waveOutUnprepareHeader"), f(c"waveOutReset"), f(c"waveOutClose"));
    if [o_, p, w, u, r, c].contains(&0) { return false; }
    let mem = super::page::grab(65536);
    // the first page has the heads, and behind them what `speaker` needs to know
    let o = (mem + 2048) as *mut Out;
    o.write(Out { h: 0, mem, end: CreateEventW(0, 0, 0, std::ptr::null()), open: std::mem::transmute(o_), prepare: std::mem::transmute(p), write: std::mem::transmute(w), unprepare: std::mem::transmute(u), reset: std::mem::transmute(r), close: std::mem::transmute(c), next: 0, quiet: 0 });
    STEP.store(1, SeqCst);
    let t = CreateThread(0, 256 << 10, speaker, o as *mut _, 0x1_0000, std::ptr::null_mut());
    if t != 0 { CloseHandle(t); }
    t != 0
}
/// Opens it, waits until nobody wants it any more, and closes it
unsafe extern "system" fn speaker(a: *mut std::ffi::c_void) -> u32 {
    let o = &mut *(a as *mut Out);
    let (mem, end) = (o.mem, o.end);
    let ok = (o.open)(&mut o.h, u32::MAX, &Format { tag: 1, ch: 2, rate: 48000, bytes: 192_000, align: 4, bits: 16, more: 0 }, 0, 0, 0) == 0;
    if ok {
        for i in 0..N { let b = head(mem, i); (*b).data = (mem + 4096 + i * FRAMES * 4) as *mut u8; (*b).len = FRAMES as u32 * 4; (o.prepare)(o.h, b, HEAD); (*b).flags |= 1; }
        MADE = mem;
        STEP.store(2, SeqCst);
        WaitForSingleObject(end, u32::MAX);
        (o.reset)(o.h);
        for i in 0..N { (o.unprepare)(o.h, head(mem, i), HEAD); }
    }
    // a device that is gone may not give its pieces back; then their memory stays, too
    if !ok || (o.close)(o.h) == 0 { VirtualFree(mem, 0, 0x8000); }
    CloseHandle(end);
    if !ok { STEP.store(3, SeqCst); }
    0
}
fn head(mem: usize, i: usize) -> *mut Head { (mem + i * HEAD as usize) as *mut Head }
impl Out {
    /// Is piece i played?
    unsafe fn free(&self, i: usize) -> bool { (&raw const (*head(self.mem, i)).flags).read_volatile() & 1 != 0 }
    unsafe fn play(&mut self, d: Option<&[i16]>) -> bool {
        let b = head(self.mem, self.next);
        match d { Some(d) => std::ptr::copy_nonoverlapping(d.as_ptr() as *const u8, (*b).data, FRAMES * 4), None => std::ptr::write_bytes((*b).data, 0, FRAMES * 4) }
        (*b).flags &= !1;
        if (self.write)(self.h, b, HEAD) != 0 { (*b).flags |= 1; return false; }
        self.next = (self.next + 1) % N;
        MOVED = Some(std::time::Instant::now());
        COUNT += 1;
        true
    }
    unsafe fn stop(self) { STEP.store(0, SeqCst); SetEvent(self.end); }
}
/// 48 kHz, left and right in turn
#[allow(static_mut_refs)]
pub fn play(pcm: &[i16]) {
    unsafe {
        let silent = pcm.iter().all(|v| *v == 0);
        if OUT.is_none() {
            // a computer without a speaker is asked again now and then
            let none = match STEP.load(SeqCst) {
                0 => { if silent || AGAIN.map_or(false, |t| t > std::time::Instant::now()) { return; } !open() }
                1 => false,
                2 => { OUT = Some(*((MADE + 2048) as *const Out)); false }
                _ => true,
            };
            if none { STEP.store(0, SeqCst); AGAIN = Some(std::time::Instant::now() + std::time::Duration::from_secs(5)); }
            if OUT.is_none() { return; }
        }
        let o = OUT.as_mut().unwrap();
        o.quiet = if silent { o.quiet + pcm.len() as u32 / 2 } else { 0 };
        if o.quiet > 48000 * 5 { LEFT.clear(); if let Some(o) = OUT.take() { o.stop(); } return; }
        LEFT.extend_from_slice(pcm);
        // it ran dry: a little silence first, so that the next pieces have time to arrive
        let mut ok = true;
        if (0..N).all(|i| o.free(i)) && LEFT.len() >= FRAMES * 2 { ok = o.play(None) && o.play(None); }
        while ok && LEFT.len() >= FRAMES * 2 && o.free(o.next) { ok = o.play(Some(&LEFT[..FRAMES * 2])); LEFT.drain(..FRAMES * 2); }
        // the headphones were pulled out, or the device takes nothing any more: look for another one
        if !ok || LEFT.len() >= FRAMES * 2 && MOVED.map_or(false, |t| t.elapsed().as_millis() > 1000) { if let Some(o) = OUT.take() { o.stop(); } AGAIN = Some(std::time::Instant::now() + std::time::Duration::from_secs(1)); }
        // too far ahead of the speaker
        let much = FRAMES * 2 * 6;
        if LEFT.len() > much { let n = (LEFT.len() - much) & !1; LEFT.drain(..n); }
    }
}
/// Is there a speaker? How many pieces it was given, and how many of them it still has.
#[allow(static_mut_refs)]
pub fn state() -> Option<(usize, usize)> { let st = STEP.load(SeqCst); if st == 0 || st == 3 { return None; } unsafe { if st == 1 || OUT.is_none() { return Some((0, 0)); } OUT.as_ref().map(|o| (COUNT, (0..N).filter(|i| !o.free(*i)).count())) } }
/// This process ends: Windows closes everything, but nothing is to be heard any more.
#[allow(static_mut_refs)]
pub fn stop() { unsafe { if let Some(o) = OUT.take() { o.stop(); } } }

// ---- microphone: winmm waveIn ----
// Four small buffers are always queued. The waveIn callback copies finished samples into a
// fixed ring and queues the buffer again, so recording continues even when the app reads slowly.
use std::sync::atomic::{AtomicBool, AtomicUsize};
const MIC_N: usize = 4;
const WIM_DATA: u32 = 0x3be;
const CALLBACK_FUNCTION: u32 = 0x0003_0000;
type InOpen = unsafe extern "system" fn(*mut H, u32, *const Format, usize, usize, u32) -> u32;
type InDo = unsafe extern "system" fn(H, *mut Head, u32) -> u32;
type InEnd = unsafe extern "system" fn(H) -> u32;
static MIC_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
static MIC_CALLBACKS: AtomicUsize = AtomicUsize::new(0);
fn mic_guard() -> std::sync::MutexGuard<'static, ()> { MIC_LOCK.lock().unwrap_or_else(|e| e.into_inner()) }
struct MicDev {
    h: H,
    mem: usize,
    ring: *mut i16,
    cap: usize,
    head: usize,
    len: usize,
    live: bool,
    add: InDo,
    unprepare: InDo,
    stop: InEnd,
    reset: InEnd,
    close: InEnd,
}
unsafe extern "system" fn mic_proc(_h: H, msg: u32, inst: usize, p1: usize, _p2: usize) {
    if msg != WIM_DATA || inst == 0 || p1 == 0 { return; }
    MIC_CALLBACKS.fetch_add(1, SeqCst);
    let d = &mut *(inst as *mut MicDev);
    let (h, add, live);
    {
        let _g = mic_guard();
        live = d.live;
        if live {
            let hdr = &mut *(p1 as *mut Head);
            let n = hdr.rec as usize;
            if n >= 2 && !hdr.data.is_null() {
                let src = std::slice::from_raw_parts(hdr.data as *const i16, n / 2);
                for &s in src {
                    if d.len < d.cap {
                        let tail = (d.head + d.len) % d.cap;
                        *d.ring.add(tail) = s;
                        d.len += 1;
                    } else {
                        *d.ring.add(d.head) = s;
                        d.head = (d.head + 1) % d.cap;
                    }
                }
            }
            hdr.rec = 0;
            hdr.flags &= !1;
        }
        h = d.h;
        add = d.add;
    }
    if live { let _ = (add)(h, p1 as *mut Head, HEAD); }
    MIC_CALLBACKS.fetch_sub(1, SeqCst);
}
pub struct Mic {
    dev: *mut MicDev,
    rate: u32,
    ch: u32,
    again: Option<std::time::Instant>,
}
impl Default for Mic {
    fn default() -> Self { Mic { dev: std::ptr::null_mut(), rate: 0, ch: 0, again: None } }
}
impl Mic {
    pub fn open(&mut self, rate: u32, channels: u32) -> bool {
        let (rate, channels) = (rate.clamp(4_000, 192_000), channels.clamp(1, 8));
        if !self.dev.is_null() {
            if self.rate == rate && self.ch == channels { return true; }
            self.close();
        }
        let now = std::time::Instant::now();
        if self.again.is_some_and(|a| now < a) { return false; }
        let f = |n: &std::ffi::CStr| far("winmm.dll", n);
        let (o_, p_, a_, u_, st_, sp_, r_, c_) = (f(c"waveInOpen"), f(c"waveInPrepareHeader"), f(c"waveInAddBuffer"), f(c"waveInUnprepareHeader"), f(c"waveInStart"), f(c"waveInStop"), f(c"waveInReset"), f(c"waveInClose"));
        if [o_, p_, a_, u_, st_, sp_, r_, c_].contains(&0) { self.again = Some(now + std::time::Duration::from_secs(5)); return false; }
        let ch = channels as usize;
        let frames = (rate as usize / 50).clamp(256, 4096);
        let buf_bytes = (frames * ch * 2 + 63) & !63;
        let hdr_area = 2048usize;
        let data_off = hdr_area;
        let ring_off = data_off + MIC_N * buf_bytes;
        let cap = ((rate as usize * ch / 4).clamp(4096, 262_144) + 1) & !1;
        let total = ring_off + cap * 2;
        unsafe {
            let mem = super::page::grab(total);
            if mem == 0 { self.again = Some(now + std::time::Duration::from_secs(5)); return false; }
            let ring = (mem + ring_off) as *mut i16;
            let dev = Box::into_raw(Box::new(MicDev {
                h: 0, mem, ring, cap, head: 0, len: 0, live: false,
                add: std::mem::transmute(a_), unprepare: std::mem::transmute(u_),
                stop: std::mem::transmute(sp_), reset: std::mem::transmute(r_), close: std::mem::transmute(c_),
            }));
            let open: InOpen = std::mem::transmute(o_);
            let prepare: InDo = std::mem::transmute(p_);
            let start: InEnd = std::mem::transmute(st_);
            let format = Format { tag: 1, ch: channels as u16, rate, bytes: rate * channels * 2, align: channels as u16 * 2, bits: 16, more: 0 };
            let mut h: H = 0;
            let rc = open(&mut h, u32::MAX, &format, mic_proc as *const () as usize, dev as usize, CALLBACK_FUNCTION);
            if rc != 0 {
                VirtualFree(mem, 0, 0x8000);
                drop(Box::from_raw(dev));
                self.again = Some(now + std::time::Duration::from_secs(5));
                return false;
            }
            let d = &mut *dev;
            d.h = h;
            d.live = true;
            let mut prepared = 0usize;
            let mut ok = true;
            for i in 0..MIC_N {
                let hd = (mem + i * HEAD as usize) as *mut Head;
                let data = (mem + data_off + i * buf_bytes) as *mut u8;
                *hd = Head { data, len: buf_bytes as u32, rec: 0, user: 0, flags: 0, loops: 0, next: 0, res: 0 };
                if prepare(h, hd, HEAD) != 0 { ok = false; break; }
                prepared += 1;
                if (d.add)(h, hd, HEAD) != 0 { ok = false; break; }
            }
            if !ok || start(h) != 0 {
                { let _g = mic_guard(); d.live = false; }
                let _ = (d.stop)(h);
                let _ = (d.reset)(h);
                for i in 0..prepared { (d.unprepare)(h, (mem + i * HEAD as usize) as *mut Head, HEAD); }
                (d.close)(h);
                VirtualFree(mem, 0, 0x8000);
                drop(Box::from_raw(dev));
                self.again = Some(now + std::time::Duration::from_secs(5));
                return false;
            }
            self.dev = dev;
            self.rate = rate;
            self.ch = channels;
            self.again = None;
            true
        }
    }
    /// Interleaved 16-bit samples that are there now; 0 if there are none yet.
    pub fn read(&mut self, out: &mut [i16]) -> usize {
        if self.dev.is_null() { return 0; }
        unsafe {
            let d = &mut *self.dev;
            let _g = mic_guard();
            let n = out.len().min(d.len);
            for (i, x) in out.iter_mut().take(n).enumerate() { *x = *d.ring.add((d.head + i) % d.cap); }
            if n > 0 { d.head = (d.head + n) % d.cap; d.len -= n; }
            n
        }
    }
    pub fn ready(&self) -> bool { !self.dev.is_null() }
    pub fn close(&mut self) {
        if self.dev.is_null() { return; }
        let dev = self.dev;
        self.dev = std::ptr::null_mut();
        unsafe {
            let d = &mut *dev;
            { let _g = mic_guard(); d.live = false; }
            let h = d.h;
            let _ = (d.stop)(h);
            let _ = (d.reset)(h);
            for i in 0..MIC_N { (d.unprepare)(h, (d.mem + i * HEAD as usize) as *mut Head, HEAD); }
            (d.close)(h);
            while MIC_CALLBACKS.load(SeqCst) != 0 { std::thread::yield_now(); }
            VirtualFree(d.mem, 0, 0x8000);
            drop(Box::from_raw(dev));
        }
        self.rate = 0;
        self.ch = 0;
    }
}
