// Some texts follow Android (Apache-2.0), see NOTICE
//! Sound. Every AudioTrack keeps its samples here. A clock eats them at the right
//! speed, mixes them, and hands the result to the host if somebody listens; nobody
//! listening makes no difference to the app, which only sees time pass.
use super::os::*;
use crate::heap::*;
use crate::natives::lang::err;
use crate::vm::*;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

pub const RATE: u32 = 48000;
#[derive(PartialEq, Clone, Copy)]
enum St { Stopped, Playing, Paused, Draining }
/// Samples that are all there, one or two for each moment. Several tracks can play them at the same time.
#[derive(Clone, Default)]
pub struct Pcm { pub ch: usize, pub v: Vec<i16> }
impl Pcm {
    fn len(&self) -> usize { self.v.len() / self.ch.max(1) }
    fn get(&self, i: usize) -> Option<[i16; 2]> { if self.ch == 1 { self.v.get(i).map(|v| [*v, *v]) } else { self.v.get(i * 2..i * 2 + 2).map(|v| [v[0], v[1]]) } }
}
pub struct Track {
    rate: u32, own_rate: u32, ch: u32, fmt: u32, cap: usize, st: St,
    q: VecDeque<[i16; 2]>, // stream mode
    fixed: Option<Rc<Pcm>>, // static mode
    at: usize, loops: (usize, usize, i32),
    part: f64, last: [i16; 2], before: [i16; 2], pos: u64, written: u64, vol: [f32; 2], under: u32, dry: bool,
    marker: u32, period: u32, peer: u32, params: u32,
    kind: usize, /* how loud each side was at last: what changes does so within a moment, or it would crack */ loud: Option<[f32; 2]>,
    session: u32, chain: Option<Box<super::effects::Chain>>,
}
#[derive(Default)]
pub struct Audio { pub effects: super::effects::Effects, tracks: Vec<Rc<RefCell<Track>>>, at: u64, session: u32, out: Vec<i16>, /* how loud each kind of sound is: 0 to 1 */ levels: Option<[f32; 12]> }
impl Audio {
    /// The file with the volumes is another one.
    pub fn again(&mut self) { self.levels = None; }
}
/// Steps of each kind, as in java/tinydroid/Loud.java
const MOST: [f32; 12] = [5., 7., 7., 15., 7., 7., 15., 7., 15., 15., 15., 15.];
const MUSIC: usize = 3;
fn levels(vm: &mut Vm) -> [f32; 12] {
    let mut l = [1.; 12];
    if let Some(b) = vm.ext.files.slurp("/data/system/volume") {
        for (i, w) in String::from_utf8_lossy(&b).split_whitespace().take(12).enumerate() { if let Ok(n) = w.parse::<f32>() { let x = (n / MOST[i]).clamp(0., 1.); l[i] = x * x; } }
    }
    l
}
/// Which kind of sound this is for: the numbers of AudioManager.STREAM_*
fn kind(vm: &Vm, attrs: Ref) -> usize {
    if attrs == 0 { return MUSIC; }
    match vm.get_field(attrs, "mUsage") as i32 { 2 => 0, 3 => 8, 4 => 4, 5 | 7..=10 => 5, 6 => 2, 11 => 10, 13 => 1, 16 => 11, _ => MUSIC }
}

fn tr(h: u64) -> &'static Rc<RefCell<Track>> { unsafe { &*(h as usize as *const Rc<RefCell<Track>>) } }
fn of(vm: &Vm, a: A) -> Option<Rc<RefCell<Track>>> { let h = vm.get_field(a.r(0), "mNativeTrackInJavaObj"); if h == 0 { None } else { Some(tr(h).clone()) } }
fn size(fmt: u32) -> usize { match fmt { 3 => 1, 4 => 4, _ => 2 } }
impl Track {
    fn frame(&self) -> usize { self.ch as usize * size(self.fmt) }
    /// Turn raw samples into 16-bit stereo.
    fn conv(&self, d: &[u8], out: &mut dyn FnMut([i16; 2])) {
        let (n, s) = (self.ch as usize, size(self.fmt));
        let get = |p: usize| -> i16 { match self.fmt { 3 => (d[p] as i16 - 128) << 8, 4 => (f32::from_le_bytes(d[p..p + 4].try_into().unwrap()).clamp(-1., 1.) * 32767.) as i16, _ => i16::from_le_bytes([d[p], d[p + 1]]) } };
        for f in 0..d.len() / (n * s) { let l = get(f * n * s); out([l, if n > 1 { get(f * n * s + s) } else { l }]); }
    }
    fn next(&mut self) -> Option<[i16; 2]> {
        match &self.fixed {
            None => self.q.pop_front(),
            Some(d) => {
                if self.loops.2 != 0 && self.at >= self.loops.1 && self.loops.1 > self.loops.0 { self.at = self.loops.0; if self.loops.2 > 0 { self.loops.2 -= 1; } }
                let v = d.get(self.at);
                if v.is_some() { self.at += 1; }
                v
            }
        }
    }
}
/// Let time pass: `n` frames of output are due since last time.
fn advance(vm: &mut Vm) {
    let now = vm.host.now();
    if vm.ext.fw.audio.levels.is_none() && !vm.ext.fw.audio.tracks.is_empty() { let l = levels(vm); vm.ext.fw.audio.levels = Some(l); }
    let au = &mut vm.ext.fw.audio;
    if !au.tracks.iter().any(|t| matches!(t.borrow().st, St::Playing | St::Draining)) { au.at = now; return; }
    // after a pause of the whole machine nothing is caught up
    if now - au.at > 1_000_000_000 { au.at = now - 100_000_000; }
    let n = ((now - au.at) as u128 * RATE as u128 / 1_000_000_000) as usize;
    if n == 0 { return; }
    au.at += n as u64 * 1_000_000_000 / RATE as u64;
    let mut mix = vec![0i32; n * 2];
    let mut say: Vec<(u32, i32)> = vec![];
    let levels = au.levels.unwrap_or([1.; 12]);
    let fx = au.effects.any();
    for t in &au.tracks {
        let mut t = t.borrow_mut();
        if !matches!(t.st, St::Playing | St::Draining) { continue; }
        let step = t.rate as f64 / RATE as f64;
        if fx { let s = t.session; au.effects.chain(s, &mut t.chain); } else { t.chain = None; }
        let p0 = t.pos;
        let goal = t.vol.map(|v| v * levels[t.kind]);
        let mut vol = t.loud.replace(goal).unwrap_or(goal);
        let turn = [(goal[0] - vol[0]) / n as f32, (goal[1] - vol[1]) / n as f32];
        for k in 0..n {
            vol[0] += turn[0]; vol[1] += turn[1];
            t.part += step;
            while t.part >= 1. {
                match t.next() {
                    Some(v) => { t.before = t.last; t.last = v; t.pos += 1; t.part -= 1.; t.dry = false; }
                    None => {
                        t.part = 0.; t.last = [0, 0]; t.before = [0, 0];
                        if t.st == St::Draining || t.fixed.is_some() { t.st = St::Stopped; say.push((t.peer, 7)); } else if !t.dry { t.dry = true; t.under += 1; }
                        break;
                    }
                }
            }
            // between two samples lies a straight line; at the rate of the output there is nothing between them
            if t.chain.is_some() {
                let f = if step == 1. { 1. } else { t.part as f32 };
                let (b, l) = (t.before, t.last);
                let v = t.chain.as_mut().unwrap().pass(std::array::from_fn(|c| b[c] as f32 + (l[c] as f32 - b[c] as f32) * f));
                for c in 0..2 { mix[k * 2 + c] += (v[c] * vol[c]) as i32; }
            }
            else if step == 1. { mix[k * 2] += (t.last[0] as f32 * vol[0]) as i32; mix[k * 2 + 1] += (t.last[1] as f32 * vol[1]) as i32; }
            else { let f = t.part as f32; for c in 0..2 { let (a, b) = (t.before[c] as f32, t.last[c] as f32); mix[k * 2 + c] += ((a + (b - a) * f) * vol[c]) as i32; } }
            if t.st == St::Stopped { break; }
        }
        let p1 = t.pos;
        if t.marker != 0 && p0 < t.marker as u64 && p1 >= t.marker as u64 { say.push((t.peer, 3)); }
        if t.period != 0 && p0 / t.period as u64 != p1 / t.period as u64 { say.push((t.peer, 4)); }
    }
    if vm.host.listening() {
        au.out.clear();
        au.out.extend(mix.iter().map(|v| (*v).clamp(-32768, 32767) as i16));
        let o = std::mem::take(&mut au.out);
        vm.host.audio(&o);
        vm.ext.fw.audio.out = o;
    }
    for (p, what) in say {
        // tell the track's own event handler
        let l = vm.ext.fw.main_looper;
        if l == 0 || p == 0 { continue; }
        let g = vm.globals[p as usize];
        let g2 = vm.global(g);
        vm.ext.fw.loopers[l as usize].cbs.push_back(Cb::Call(g2, "Landroid/media/AudioTrack;", "postEventFromNative(Ljava/lang/Object;IIILjava/lang/Object;)V", vec![what as u32, 0, 0, 0]));
        wake_looper(vm, l);
    }
}
/// Called by the machine; returns when it wants to be called again.
pub fn tick(vm: &mut Vm) -> u64 {
    if vm.ext.fw.audio.tracks.is_empty() { return u64::MAX; }
    advance(vm);
    if vm.ext.fw.audio.tracks.iter().any(|t| matches!(t.borrow().st, St::Playing | St::Draining)) { 10_000_000 } else { u64::MAX }
}
/// Copy samples in; `n` bytes at `p`. Returns bytes taken, or waits for room.
fn write(vm: &mut Vm, a: A, bytes: &dyn Fn(&Vm) -> *const u8, n: usize, block: bool) -> Result<usize, Trap> {
    vm.hurry(-16);
    let t = match of(vm, a) { Some(t) => t, None => {
        // released while this one waited for room: then it is just over
        let th = vm.t();
        if th.nstate != 0 { th.wake_at = u64::MAX; return Ok(th.saved as usize); }
        return Err(Trap::New("Ljava/lang/IllegalStateException;", "Unable to retrieve AudioTrack pointer for write()".into()));
    } };
    advance(vm);
    let d = unsafe { std::slice::from_raw_parts(bytes(vm), n) };
    let th = vm.t();
    if th.nstate == 0 { th.nstate = 1; th.saved = 0; }
    let mut x = t.borrow_mut();
    let x = &mut *x;
    let fb = x.frame();
    if x.fixed.is_some() {
        let mut v = Vec::with_capacity(n / fb * 2);
        x.conv(&d[..n / fb * fb], &mut |f| v.extend(f));
        v.truncate(x.cap.saturating_mul(2));
        let f = Rc::make_mut(x.fixed.as_mut().unwrap());
        let k = v.len().min(f.v.len());
        f.v[..k].copy_from_slice(&v[..k]);
        f.v.extend_from_slice(&v[k..]);
        return Ok(n / fb * fb);
    }
    let done = th.saved as usize;
    let k = x.cap.saturating_sub(x.q.len()).min((n - done) / fb);
    let mut v = std::mem::take(&mut x.q);
    x.conv(&d[done..done + k * fb], &mut |f| v.push_back(f));
    x.q = v;
    x.written += k as u64;
    th.saved += (k * fb) as u32;
    let left = (n - done) / fb - k;
    if left == 0 || !block || x.st != St::Playing { th.wake_at = u64::MAX; return Ok(done + k * fb); }
    // sleep until a good part of the rest fits, and look now and then whether the track is still there
    let need = left.min(x.cap / 4).max(1) as u64;
    th.wake_at = vm.host.now() + (need * 1_000_000_000 / x.rate as u64).min(200_000_000);
    Err(Trap::Block(Wait::Sleep))
}
pub fn register(n: &mut Nats) {
    n.class("Landroid/media/AudioSystem;");
    n.n("native_get_FCC_8", |_, _| Ok(8));
    n.n("getPrimaryOutputSamplingRate", |_, _| Ok(RATE as u64));
    n.n("getPrimaryOutputFrameCount", |_, _| Ok(480));
    n.n("getMinSampleRate", |_, _| Ok(4000));
    n.n("getMaxSampleRate", |_, _| Ok(192000));
    n.n("getOutputLatency", |_, _| Ok(20));
    // is something of this kind to be heard?
    n.n("isStreamActive", |vm, a| { let k = a.i(0) as usize; Ok(vm.ext.fw.audio.tracks.iter().any(|t| { let t = t.borrow(); t.kind == k && !t.dry && matches!(t.st, St::Playing | St::Draining) }) as u64) });
    n.n("newAudioSessionId", |vm, _| { vm.ext.fw.audio.session += 8; Ok(vm.ext.fw.audio.session as u64) });

    n.class("Landroid/media/AudioTrack;");
    n.n("native_get_output_sample_rate", |_, _| Ok(RATE as u64));
    n.n("native_get_min_buff_size", |_, a| {
        let (r, c, f) = (a.i(0), a.i(1), a.u(2));
        if !(4000..=192000).contains(&r) || !matches!(f, 2 | 3 | 4) || !(1..=8).contains(&c) { return Ok(-1i64 as u64); }
        Ok((r as usize / 25 * c as usize * size(f)) as u64)
    });
    n.n("native_is_direct_output_supported", |_, _| Ok(0));
    n.n("native_setup", |vm, a| {
        // this, weak this, attributes, int[] rate, channel mask, index mask, format, bytes, mode, int[] session, track J, offload...
        let r = vm.heap.r32(a.r(3), 8);
        let r = if r == 0 { RATE } else { r };
        vm.heap.w32(a.r(3), 8, r);
        let ch = if a.u(5) != 0 { a.u(5).count_ones() } else { a.u(4).count_ones() }.max(1);
        let fmt = match a.u(6) { 0 | 1 => 2, f => f };
        if !matches!(fmt, 2 | 3 | 4) { return Ok(-17i64 as u64); }
        if vm.heap.r32(a.r(9), 8) == 0 { vm.ext.fw.audio.session += 8; let s = vm.ext.fw.audio.session; vm.heap.w32(a.r(9), 8, s); }
        let peer = vm.global(a.r(1));
        let mut t = Track { rate: r, own_rate: r, ch, fmt, cap: 0, st: St::Stopped, q: VecDeque::new(), fixed: if a.i(8) == 0 { Some(Rc::new(Pcm { ch: 2, v: vec![] })) } else { None }, at: 0, loops: (0, 0, 0), part: 0., last: [0; 2], before: [0; 2], pos: 0, written: 0, vol: [1.; 2], under: 0, dry: false, marker: 0, period: 0, peer, params: 0, kind: kind(vm, a.r(2)), loud: None, session: vm.heap.r32(a.r(9), 8), chain: None };
        t.cap = (a.u(7) as usize / t.frame()).max(r as usize / 50);
        let t = Rc::new(RefCell::new(t));
        vm.ext.fw.audio.tracks.push(t.clone());
        vm.set_field(a.r(0), "mNativeTrackInJavaObj", crate::handle(t));
        Ok(0)
    });
    fn free(vm: &mut Vm, a: A) -> NRes {
        let h = vm.get_field(a.r(0), "mNativeTrackInJavaObj");
        if h == 0 { return Ok(0); }
        vm.set_field(a.r(0), "mNativeTrackInJavaObj", 0);
        let t = *unsafe { Box::from_raw(h as usize as *mut Rc<RefCell<Track>>) };
        vm.ext.fw.audio.tracks.retain(|x| !Rc::ptr_eq(x, &t));
        let p = std::mem::take(&mut t.borrow_mut().peer);
        t.borrow_mut().st = St::Stopped;
        if p != 0 { vm.drop_global(p); }
        Ok(0)
    }
    n.n("native_release", free);
    n.n("native_finalize", free);
    fn with(vm: &mut Vm, a: A, f: impl FnOnce(&mut Track) -> i64) -> NRes { advance(vm); Ok(of(vm, a).map_or(-3, |t| f(&mut t.borrow_mut())) as u64) }
    n.n("native_start", |vm, a| with(vm, a, |t| { if t.st != St::Playing { t.loud = None; } if t.st == St::Stopped { t.pos = 0; t.part = 0.; if t.fixed.as_ref().map_or(false, |f| t.at >= f.len()) { t.at = 0; } } t.st = St::Playing; 0 }));
    n.n("native_stop", |vm, a| with(vm, a, |t| { if t.fixed.is_some() { t.st = St::Stopped; t.at = 0; t.pos = 0; } else if t.st == St::Playing && !t.q.is_empty() { t.st = St::Draining; } else { t.st = St::Stopped; } 0 }));
    n.n("native_pause", |vm, a| with(vm, a, |t| { if t.st != St::Stopped { t.st = St::Paused; } 0 }));
    n.n("native_flush", |vm, a| with(vm, a, |t| { if t.st != St::Playing { t.q.clear(); t.pos = 0; t.written = 0; t.part = 0.; } 0 }));
    n.n("native_reload_static", |vm, a| with(vm, a, |t| { t.at = 0; t.pos = 0; 0 }));
    n.n("native_write_byte", |vm, a| { let r = a.r(1); let o = a.u(2) as usize; write(vm, a, &move |vm| unsafe { vm.heap.ptr(r).add(8 + o) }, a.u(3) as usize, a.z(5)).map(|n| n as u64) });
    n.n("native_write_short", |vm, a| { let r = a.r(1); let o = a.u(2) as usize; write(vm, a, &move |vm| unsafe { vm.heap.ptr(r).add(8 + o * 2) }, a.u(3) as usize * 2, a.z(5)).map(|n| n as u64 / 2) });
    n.n("native_write_float", |vm, a| { let r = a.r(1); let o = a.u(2) as usize; write(vm, a, &move |vm| unsafe { vm.heap.ptr(r).add(8 + o * 4) }, a.u(3) as usize * 4, a.z(5)).map(|n| n as u64 / 4) });
    n.n("native_write_native_bytes", |vm, a| { let r = a.r(1); let o = a.u(2) as usize; if vm.get_field(r, "address") == 0 { return err("Ljava/lang/IllegalArgumentException;", "ByteBuffer is not direct"); } write(vm, a, &move |vm| (vm.get_field(r, "address") as usize + o) as *const u8, a.u(3) as usize, a.z(5)).map(|n| n as u64) });
    n.n("native_get_buffer_size_frames", |vm, a| with(vm, a, |t| t.cap as i64));
    n.n("native_get_buffer_capacity_frames", |vm, a| with(vm, a, |t| t.cap as i64));
    n.n("native_set_buffer_size_frames", |vm, a| with(vm, a, |t| { t.cap = (a.i(1).max(1) as usize).clamp(t.own_rate as usize / 100, t.cap.max(t.own_rate as usize / 100)); t.cap as i64 }));
    n.n("native_setVolume", |vm, a| with(vm, a, |t| { t.vol = [a.f(1).clamp(0., 1.), a.f(2).clamp(0., 1.)]; 0 }));
    n.n("native_set_playback_rate", |vm, a| with(vm, a, |t| { if !(4000..=384000).contains(&a.i(1)) { return -2; } t.rate = a.u(1); 0 }));
    n.n("native_get_playback_rate", |vm, a| with(vm, a, |t| t.rate as i64));
    n.n("native_set_playback_params", |vm, a| {
        // speed changes the pitch too: samples just go by quicker
        let s = f32::from_bits(vm.get_field(a.r(1), "mSpeed") as u32);
        let set = vm.get_field(a.r(1), "mSet") as u32;
        let g = vm.global(a.r(1));
        let old = of(vm, a).map_or(0, |t| { let mut t = t.borrow_mut(); if set & 1 != 0 && s > 0. { t.rate = ((t.own_rate as f32 * s) as u32).max(1); } std::mem::replace(&mut t.params, g) });
        if old != 0 { vm.drop_global(old); }
        Ok(0)
    });
    n.n("native_get_playback_params", |vm, a| {
        let g = of(vm, a).map_or(0, |t| t.borrow().params);
        if g != 0 { return Ok(vm.globals[g as usize] as u64); }
        let c = vm.boot("Landroid/media/PlaybackParams;");
        let o = vm.heap.new_obj(c);
        for (k, v) in [("mSet", 7u64), ("mSpeed", 1f32.to_bits() as u64), ("mPitch", 1f32.to_bits() as u64)] { vm.set_field(o, k, v); }
        Ok(o as u64)
    });
    n.n("native_set_marker_pos", |vm, a| with(vm, a, |t| { t.marker = a.u(1); 0 }));
    n.n("native_get_marker_pos", |vm, a| with(vm, a, |t| t.marker as i64));
    n.n("native_set_pos_update_period", |vm, a| with(vm, a, |t| { t.period = a.u(1); 0 }));
    n.n("native_get_pos_update_period", |vm, a| with(vm, a, |t| t.period as i64));
    n.n("native_set_position", |vm, a| with(vm, a, |t| { t.at = a.u(1) as usize; t.pos = a.u(1) as u64; 0 }));
    n.n("native_get_position", |vm, a| with(vm, a, |t| t.pos as u32 as i64));
    n.n("native_set_loop", |vm, a| with(vm, a, |t| { t.loops = (a.u(1) as usize, a.u(2) as usize, a.i(3)); 0 }));
    n.n("native_get_latency", |vm, a| with(vm, a, |t| 20 + (t.cap as i64 * 1000 / t.rate as i64)));
    n.n("native_get_underrun_count", |vm, a| with(vm, a, |t| t.under as i64));
    n.n("native_get_timestamp", |vm, a| {
        advance(vm);
        let t = match of(vm, a) { Some(t) => t, None => return Ok(-3i64 as u64) };
        if t.borrow().pos == 0 || t.borrow().st == St::Stopped { return Ok(-7i64 as u64); }
        let (p, at) = (t.borrow().pos, vm.ext.fw.audio.at);
        for (i, v) in [p, at].into_iter().enumerate() { vm.heap.w32(a.r(1), 8 + i as u32 * 8, v as u32); vm.heap.w32(a.r(1), 12 + i as u32 * 8, (v >> 32) as u32); }
        Ok(0)
    });
    n.n("native_setOutputDevice", |_, _| Ok(1));
    n.n("native_getPortId", |_, _| Ok(1));

    n.class("Landroid/media/AudioRecord;");
    n.n("native_get_min_buff_size", |_, a| {
        let (rate, ch, fmt) = (a.i(0), a.i(1), a.i(2));
        let b = match fmt { 1 | 2 => 2, 3 => 1, 4 => 4, _ => return Ok(0) };
        if !(4_000..=192_000).contains(&rate) || !(1..=8).contains(&ch) { return Ok(0); }
        Ok((min_frames(rate as u32) * ch as usize * b) as u64)
    });
    n.n("native_setup", |vm, a| {
        let (this, weak, rates, sessions) = (a.r(0), a.r(1), a.r(3), a.r(8));
        let st = [this, weak, rates, sessions, a.u(4), a.u(5), a.u(6), a.u(7), a.u(10), a.u(11)];
        let c = vm.boot("Ltinydroid/Sys;");
        let m = vm.method(c, "mayRecord", "()Z");
        Err(Trap::call(m, &[]).then(setup_after, &st, 0b1111))
    });
    fn free_rec(vm: &mut Vm, a: A) -> NRes {
        let h = vm.get_field(a.r(0), "mNativeRecorderInJavaObj");
        if h == 0 { return Ok(0); }
        vm.set_field(a.r(0), "mNativeRecorderInJavaObj", 0);
        vm.set_field(a.r(0), "mNativeCallbackCookie", 0);
        vm.set_field(a.r(0), "mNativeDeviceCallback", 0);
        let rec = *unsafe { Box::from_raw(h as usize as *mut Rc<RefCell<Rec>>) };
        let recording = rec.borrow().st == RecSt::Recording;
        if recording { vm.host.microphone_close(); }
        let mut r = rec.borrow_mut();
        r.st = RecSt::Stopped;
        let peer = std::mem::take(&mut r.peer);
        drop(r);
        if peer != 0 { vm.drop_global(peer); }
        Ok(0)
    }
    n.n("native_release", free_rec);
    n.n("native_finalize", free_rec);
    n.n("native_start", |vm, a| {
        let Some(rec) = rec_of(vm, a) else { return rec_missing("start()").map(|_: ()| 0); };
        let (rate, ch, st) = { let r = rec.borrow(); (r.rate, r.ch, r.st) };
        if st == RecSt::Recording { return Ok(0); }
        if !vm.host.microphone(rate, ch) { return Ok(-3i32 as u32 as u64); }
        let mut r = rec.borrow_mut();
        r.st = RecSt::Recording;
        r.pos = 0;
        Ok(0)
    });
    n.n("native_stop", |vm, a| {
        let Some(rec) = rec_of(vm, a) else { return rec_missing("stop()").map(|_: ()| 0); };
        let recording = { let mut r = rec.borrow_mut(); let was = r.st == RecSt::Recording; r.st = RecSt::Stopped; r.pos = 0; was };
        if recording { vm.host.microphone_close(); }
        Ok(0)
    });
    n.n("native_read_in_byte_array", |vm, a| {
        let (arr, off, n) = (a.r(1), a.u(2) as usize, a.u(3) as usize);
        let total = rec_of(vm, a).map_or(0, |r| { let r = r.borrow(); n / r.frame() });
        read_into(vm, a, Dst::Bytes(arr, off), a.z(4), total)
    });
    n.n("native_read_in_short_array", |vm, a| {
        let (arr, off, n) = (a.r(1), a.u(2) as usize, a.u(3) as usize);
        let total = rec_of(vm, a).map_or(0, |r| { let r = r.borrow(); (n * 2) / r.frame() });
        read_into(vm, a, Dst::Shorts(arr, off), a.z(4), total)
    });
    n.n("native_read_in_float_array", |vm, a| {
        let (arr, off, n) = (a.r(1), a.u(2) as usize, a.u(3) as usize);
        let total = rec_of(vm, a).map_or(0, |r| { let r = r.borrow(); (n * 4) / r.frame() });
        read_into(vm, a, Dst::Floats(arr, off), a.z(4), total)
    });
    n.n("native_read_in_direct_buffer", |vm, a| {
        let (buf, size) = (a.r(1), a.u(2) as usize);
        if buf == 0 || vm.get_field(buf, "address") == 0 { return Ok(-2i32 as u32 as u64); }
        let cap = vm.get_field(buf, "capacity") as usize;
        let pos = vm.get_field(buf, "position") as usize;
        let sh = vm.get_field(buf, "_elementSizeShift") as usize;
        let avail = cap.saturating_sub(pos) << sh;
        let n = size.min(avail);
        let total = rec_of(vm, a).map_or(0, |r| { let r = r.borrow(); n / r.frame() });
        read_into(vm, a, Dst::Direct(buf), a.z(3), total)
    });
    n.n("native_get_buffer_size_in_frames", |vm, a| {
        let Some(rec) = rec_of(vm, a) else { return rec_missing("frameCount()").map(|_: ()| 0); };
        let n = rec.borrow().cap;
        Ok(n as u64)
    });
    n.n("native_set_marker_pos", |vm, a| {
        let Some(rec) = rec_of(vm, a) else { return rec_missing("setMarkerPosition()").map(|_: ()| 0); };
        if a.i(1) < 0 { return Ok(-2i32 as u32 as u64); }
        rec.borrow_mut().marker = a.u(1);
        Ok(0)
    });
    n.n("native_get_marker_pos", |vm, a| {
        let Some(rec) = rec_of(vm, a) else { return rec_missing("getMarkerPosition()").map(|_: ()| 0); };
        let n = rec.borrow().marker;
        Ok(n as u64)
    });
    n.n("native_set_pos_update_period", |vm, a| {
        let Some(rec) = rec_of(vm, a) else { return rec_missing("setPositionUpdatePeriod()").map(|_: ()| 0); };
        if a.i(1) < 0 { return Ok(-2i32 as u32 as u64); }
        rec.borrow_mut().period = a.u(1);
        Ok(0)
    });
    n.n("native_get_pos_update_period", |vm, a| {
        let Some(rec) = rec_of(vm, a) else { return rec_missing("getPositionUpdatePeriod()").map(|_: ()| 0); };
        let n = rec.borrow().period;
        Ok(n as u64)
    });
    n.n("native_get_timestamp", |vm, a| {
        let Some(rec) = rec_of(vm, a) else { return rec_missing("getTimestamp()").map(|_: ()| 0); };
        let (pos, recording) = { let r = rec.borrow(); (r.pos, r.st == RecSt::Recording) };
        if !recording || pos == 0 { return Ok(-3i32 as u32 as u64); }
        let out = a.r(1);
        vm.set_field(out, "framePosition", pos);
        vm.set_field(out, "nanoTime", vm.host.now());
        Ok(0)
    });
    n.n("native_getMetrics", |vm, a| {
        if rec_of(vm, a).is_none() { return rec_missing("getMetrics()").map(|_: ()| 0); }
        let c = vm.boot("Landroid/os/PersistableBundle;");
        let o = vm.heap.new_obj(c);
        let m = vm.method(c, "<init>", "()V");
        Err(Trap::call(m, &[o]).then(|_, st, _| Ok(st[0] as u64), &[o], 1))
    });
    n.n("native_setInputDevice", |vm, a| {
        let ok = rec_of(vm, a).is_some() && matches!(a.i(1), 0 | 2);
        Ok(ok as u64)
    });
    n.n("native_getRoutedDeviceId", |vm, a| {
        let ok = rec_of(vm, a).is_some_and(|r| r.borrow().st == RecSt::Recording);
        Ok(if ok { 2 } else { 0 })
    });
    n.n("native_enableDeviceCallback", |_, _| Ok(0));
    n.n("native_disableDeviceCallback", |_, _| Ok(0));
    n.n("native_get_active_microphones", |vm, a| {
        if rec_of(vm, a).is_none() { return Ok(-3i32 as u32 as u64); }
        if a.r(1) == 0 { return Ok(-2i32 as u32 as u64); }
        Ok(0)
    });
    n.n("native_getPortId", |vm, a| {
        if rec_of(vm, a).is_none() { return rec_missing("getId()").map(|_: ()| 0); }
        Ok(2)
    });
    n.n("native_set_preferred_microphone_direction", |vm, a| {
        if rec_of(vm, a).is_none() { return rec_missing("setPreferredMicrophoneDirection()").map(|_: ()| 0); }
        Ok(0)
    });
    n.n("native_set_preferred_microphone_field_dimension", |vm, a| {
        if rec_of(vm, a).is_none() { return rec_missing("setPreferredMicrophoneFieldDimension()").map(|_: ()| 0); }
        Ok(0)
    });
}

/// A recording from the microphone: the native side of AudioRecord. The host captures interleaved 16-bit samples at the
/// rate and channel count that the app asked for; this side turns them into 8-bit, 16-bit or float and fills the app's buffer.
#[derive(PartialEq, Clone, Copy)]
enum RecSt { Stopped, Recording }
struct Rec {
    rate: u32, ch: u32, fmt: u32, cap: usize, st: RecSt,
    peer: u32, pos: u64, marker: u32, period: u32,
}
fn rec_size(fmt: u32) -> usize { match fmt { 3 => 1, 4 => 4, _ => 2 } }
fn min_frames(rate: u32) -> usize { (rate as usize / 25).max(256) }
impl Rec {
    fn frame(&self) -> usize { self.ch as usize * rec_size(self.fmt) }
}
fn rec_of(vm: &Vm, a: A) -> Option<Rc<RefCell<Rec>>> {
    let h = vm.get_field(a.r(0), "mNativeRecorderInJavaObj");
    if h == 0 { None } else { Some(unsafe { &*(h as usize as *const Rc<RefCell<Rec>>) }.clone()) }
}
fn rec_missing<T>(what: &str) -> Result<T, Trap> { err("Ljava/lang/IllegalStateException;", format!("Unable to retrieve AudioRecord pointer for {what}")) }
fn post_rec_event(vm: &mut Vm, peer: u32, what: u32) {
    if peer == 0 { return; }
    let l = vm.ext.fw.main_looper;
    if l == 0 { return; }
    let o = vm.globals[peer as usize];
    if o == 0 { return; }
    let g = vm.global(o);
    vm.ext.fw.loopers[l as usize].cbs.push_back(Cb::Call(g, "Landroid/media/AudioRecord;", "postEventFromNative(Ljava/lang/Object;IIILjava/lang/Object;)V", vec![what, 0, 0, 0]));
    wake_looper(vm, l);
}
fn put_sample(p: *mut u8, fmt: u32, v: i16) {
    unsafe {
        match fmt {
            3 => *p = ((v >> 8) + 128) as u8,
            4 => (p as *mut f32).write_unaligned(v as f32 / 32768.),
            _ => (p as *mut i16).write_unaligned(v),
        }
    }
}
enum Dst { Bytes(Ref, usize), Shorts(Ref, usize), Floats(Ref, usize), Direct(Ref) }
/// Turn interleaved 16-bit samples into the format and array that the app asked for.
fn write_frames(vm: &Vm, dst: &Dst, ch: usize, fmt: u32, from: usize, frames: usize, samples: &[i16]) {
    let n = frames * ch;
    match dst {
        Dst::Bytes(arr, off) => {
            let base = unsafe { vm.heap.ptr(*arr).add(8 + *off) };
            let s = rec_size(fmt);
            for i in 0..n { put_sample(unsafe { base.add((from * ch + i) * s) }, fmt, samples[i]); }
        }
        Dst::Direct(arr) => {
            let base = super::buf_at(vm, *arr);
            let s = rec_size(fmt);
            for i in 0..n { put_sample(unsafe { base.add((from * ch + i) * s) }, fmt, samples[i]); }
        }
        Dst::Shorts(arr, off) => {
            let base = unsafe { vm.heap.ptr(*arr).add(8 + *off * 2) as *mut i16 };
            for i in 0..n {
                let v = match fmt { 3 => samples[i] & !0xff, 4 => (samples[i] as f32 / 32768. * 32767.) as i16, _ => samples[i] };
                unsafe { base.add(from * ch + i).write_unaligned(v); }
            }
        }
        Dst::Floats(arr, off) => {
            let base = unsafe { vm.heap.ptr(*arr).add(8 + *off * 4) as *mut f32 };
            for i in 0..n { unsafe { base.add(from * ch + i).write_unaligned(samples[i] as f32 / 32768.); } }
        }
    }
}
/// Fill the app's destination, waiting for the host when it is blocking. `total_frames` is the number of frames that fit.
fn read_into(vm: &mut Vm, a: A, dst: Dst, block: bool, total_frames: usize) -> NRes {
    let th = vm.t();
    let waiting = block && th.nstate != 0;
    let done0 = if block { th.saved as usize } else { 0 };
    let Some(rec) = rec_of(vm, a) else {
        if waiting {
            let out = (th.saved as u64) * th.wseq;
            th.nstate = 0; th.saved = 0; th.wseq = 0; th.wake_at = u64::MAX;
            return Ok(out);
        }
        return Ok(-3i32 as u32 as u64);
    };
    let (ch, fmt, recording, ret_per_frame) = {
        let r = rec.borrow();
        let ret = match dst { Dst::Bytes(..) | Dst::Direct(..) => r.frame(), _ => r.ch as usize };
        (r.ch as usize, r.fmt, r.st == RecSt::Recording, ret)
    };
    if block && !waiting { th.nstate = 1; th.saved = 0; th.wseq = ret_per_frame as u64; }
    let mut done = done0.min(total_frames);
    if !recording {
        let out = (done * ret_per_frame) as u64;
        if block { th.nstate = 0; th.saved = 0; th.wseq = 0; th.wake_at = u64::MAX; }
        return Ok(out);
    }
    let mut turn = 0usize;
    loop {
        let remaining = total_frames - done;
        if remaining == 0 { break; }
        if !vm.host.microphone_ready() {
            let out = if done > 0 { (done * ret_per_frame) as u64 } else { -6i32 as u32 as u64 };
            if block { th.nstate = 0; th.saved = 0; th.wseq = 0; th.wake_at = u64::MAX; }
            return Ok(out);
        }
        let chunk = remaining.min(4096);
        let mut tmp = vec![0i16; chunk * ch];
        let got = vm.host.microphone_read(&mut tmp);
        let frames = (got / ch).min(chunk);
        if frames > 0 {
            write_frames(vm, &dst, ch, fmt, done, frames, &tmp[..frames * ch]);
            done += frames;
            turn += frames;
            if block { th.saved = done as u32; }
            // Let the UI and other app threads run between large blocking-read chunks.
            if block && turn >= 4096 && done < total_frames {
                th.wake_at = vm.host.now();
                return Err(Trap::Block(Wait::Sleep));
            }
            let (peer, ev, n) = {
                let mut r = rec.borrow_mut();
                let p0 = r.pos;
                r.pos += frames as u64;
                let p1 = r.pos;
                let mut ev = [0u32; 2];
                let mut n = 0;
                if r.marker != 0 && p0 < r.marker as u64 && p1 >= r.marker as u64 { ev[n] = 2; n += 1; }
                if r.period != 0 && p0 / r.period as u64 != p1 / r.period as u64 { ev[n] = 3; n += 1; }
                (r.peer, ev, n)
            };
            for &what in &ev[..n] { post_rec_event(vm, peer, what); }
            if done == total_frames { break; }
            continue;
        }
        if !block { return Ok((done * ret_per_frame) as u64); }
        th.wake_at = vm.host.now() + 5_000_000;
        return Err(Trap::Block(Wait::Sleep));
    }
    if block { th.nstate = 0; th.saved = 0; th.wseq = 0; th.wake_at = u64::MAX; }
    Ok((done * ret_per_frame) as u64)
}
fn setup_after(vm: &mut Vm, st: &[u32], r: Result<u64, Ref>) -> NRes {
    match r {
        Ok(v) if v != 0 => {}
        Ok(_) => return Ok(-20i32 as u32 as u64),
        Err(e) => return Err(Trap::Throw(e)),
    }
    if st[8] | st[9] != 0 { return Ok(-20i32 as u32 as u64); }
    let (this, weak, rates, sessions) = (st[0], st[1], st[2], st[3]);
    if rates == 0 || sessions == 0 { return Ok(-20i32 as u32 as u64); }
    let mut rate = vm.heap.r32(rates, 8);
    if rate == 0 { rate = RATE; }
    if !(4_000..=192_000).contains(&rate) { return Ok(-20i32 as u32 as u64); }
    let mask = st[4];
    let imask = st[5];
    let ch = if imask != 0 { imask.count_ones() } else { mask.count_ones() };
    if ch == 0 || ch > 8 { return Ok(-17i32 as u32 as u64); }
    let fmt = match st[6] { 1 | 2 => 2, 3 => 3, 4 => 4, _ => return Ok(-18i32 as u32 as u64) };
    let bytes = st[7] as usize;
    if bytes == 0 { return Ok(-16i32 as u32 as u64); }
    let frame = ch as usize * rec_size(fmt);
    if bytes % frame != 0 { return Ok(-16i32 as u32 as u64); }
    let frames = bytes / frame;
    if frames < min_frames(rate) { return Ok(-20i32 as u32 as u64); }
    let mut session = vm.heap.r32(sessions, 8);
    if session == 0 { vm.ext.fw.audio.session += 8; session = vm.ext.fw.audio.session; }
    let peer = vm.global(weak);
    let rec = Rc::new(RefCell::new(Rec { rate, ch, fmt, cap: frames, st: RecSt::Stopped, peer, pos: 0, marker: 0, period: 0 }));
    vm.set_field(this, "mNativeRecorderInJavaObj", crate::handle(rec));
    vm.set_field(this, "mNativeCallbackCookie", 0);
    vm.set_field(this, "mNativeDeviceCallback", 0);
    vm.heap.w32(rates, 8, rate);
    vm.heap.w32(sessions, 8, session);
    Ok(0)
}
/// A track without Java, for OpenSL ES and AAudio (a64/sound.rs)
pub struct Voice(Rc<RefCell<Track>>);
impl Voice {
    /// `fmt` as in AudioFormat: 2 for 16 bits, 3 for 8 bits, 4 for floats
    pub fn new(vm: &mut Vm, rate: u32, ch: u32, fmt: u32) -> Voice {
        advance(vm);
        let t = Rc::new(RefCell::new(Track { rate, own_rate: rate, ch: ch.max(1), fmt, cap: usize::MAX, st: St::Stopped, q: VecDeque::new(), fixed: None, at: 0, loops: (0, 0, 0), part: 0., last: [0; 2], before: [0; 2], pos: 0, written: 0, vol: [1.; 2], under: 0, dry: false, marker: 0, period: 0, peer: 0, params: 0, kind: MUSIC, loud: None, session: 0, chain: None }));
        vm.ext.fw.audio.tracks.push(t.clone());
        Voice(t)
    }
    /// Something short that is all there. `loops`: how often more, -1 for ever
    pub fn of(vm: &mut Vm, p: Rc<Pcm>, rate: u32, loops: i32) -> Voice {
        let v = Voice::new(vm, rate, p.ch as u32, 2);
        { let mut t = v.0.borrow_mut(); t.loops = (0, p.len(), loops); t.fixed = Some(p); }
        v
    }
    pub fn over(&self) -> bool { self.0.borrow().st == St::Stopped }
    pub fn loops(&self, n: i32) { self.0.borrow_mut().loops.2 = n; }
    pub fn feed(&self, vm: &mut Vm, d: &[u8]) {
        advance(vm);
        let mut t = self.0.borrow_mut();
        let (n, mut q) = (t.frame(), std::mem::take(&mut t.q));
        t.conv(&d[..d.len() / n * n], &mut |f| q.push_back(f));
        t.q = q;
        t.written += (d.len() / n) as u64;
    }
    pub fn run(&self, vm: &mut Vm, on: bool) { advance(vm); self.0.borrow_mut().st = if on { St::Playing } else { St::Paused }; }
    pub fn clear(&self, vm: &mut Vm) { advance(vm); let mut t = self.0.borrow_mut(); t.q.clear(); t.written = t.pos; }
    /// Frames that have been heard, that were given, and how often there was nothing to play
    pub fn count(&self, vm: &mut Vm) -> (u64, u64, u32) { advance(vm); let t = self.0.borrow(); (t.pos, t.written, t.under) }
    pub fn volume(&self, l: f32, r: f32) { self.0.borrow_mut().vol = [l, r]; }
    pub fn rate(&self, vm: &mut Vm, r: u32) { advance(vm); self.0.borrow_mut().rate = r; }
    pub fn close(self, vm: &mut Vm) { vm.ext.fw.audio.tracks.retain(|x| !Rc::ptr_eq(x, &self.0)); }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn record_samples_in_each_format() {
        let mut b = [0u8; 8];
        for (i, v) in [0i16, 32767, -32768, 16384].iter().enumerate() { put_sample(unsafe { b.as_mut_ptr().add(i * 2) }, 2, *v); }
        assert_eq!(i16::from_le_bytes([b[0], b[1]]), 0);
        assert_eq!(i16::from_le_bytes([b[2], b[3]]), 32767);
        assert_eq!(i16::from_le_bytes([b[4], b[5]]), -32768);
        assert_eq!(i16::from_le_bytes([b[6], b[7]]), 16384);
        let mut one = [0u8; 1];
        for (v, want) in [(0i16, 128u8), (32767, 255), (-32768, 0)] { put_sample(one.as_mut_ptr(), 3, v); assert_eq!(one[0], want); }
        let mut f = [0u8; 4];
        put_sample(f.as_mut_ptr(), 4, -16384);
        assert_eq!(f32::from_le_bytes(f), -0.5);
        assert_eq!(min_frames(48_000), 1920);
        assert_eq!(min_frames(8_000), 320);
    }
}
