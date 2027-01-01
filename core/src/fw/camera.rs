//! The camera of Android 11's Camera1 API on top of the host's webcam. Frames are NV21 from the host; preview is queued into a Surface as RGBA, and a photo becomes JPEG.
use crate::gfx::paint::{Bmp, Fmt};
use crate::heap::*;
use crate::natives::lang::err;
use crate::vm::*;
use std::cell::RefCell;
use std::rc::Rc;

const MSG_SHUTTER: u32 = 0x002;
const MSG_FOCUS: u32 = 0x004;
const MSG_COMPRESSED_IMAGE: u32 = 0x100;

#[derive(Default)]
pub struct Cameras { pub list: Vec<Rc<RefCell<Cam>>> }
pub struct Cam {
    peer: u32, w: u32, h: u32, previewing: bool, preview: Option<super::view::SurfRc>,
    params: String, frame: Vec<u8>, preview_bmp: Option<Rc<Bmp>>, has_cb: bool, manual: bool,
}
fn cam_of(vm: &Vm, a: A) -> Option<Rc<RefCell<Cam>>> {
    let h = vm.get_field(a.r(0), "mNativeContext");
    if h == 0 { None } else { Some(unsafe { &*(h as usize as *const Rc<RefCell<Cam>>) }.clone()) }
}
fn parse_size(params: &str, key: &str) -> Option<(u32, u32)> {
    for p in params.split(';') {
        if let Some(v) = p.trim().strip_prefix(key) {
            let (w, h) = v.split_once('x')?;
            let (w, h) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
            if w >= 16 && h >= 16 && w <= 4096 && h <= 4096 { return Some((w, h)); }
        }
    }
    None
}
fn default_params(w: u32, h: u32) -> String {
    format!("preview-size={w}x{h};preview-size-values={w}x{h},640x480,320x240;preview-format=yuv420sp;preview-format-values=yuv420sp;picture-size={w}x{h};picture-size-values={w}x{h},640x480,320x240;picture-format=jpeg;picture-format-values=jpeg;preview-fps-range=15000,30000;preview-fps-range-values=(15000,30000);focus-mode=auto;focus-mode-values=auto;flash-mode=off;flash-mode-values=off;whitebalance=auto;whitebalance-values=auto;scene-mode=auto;scene-mode-values=auto;antibanding=auto;antibanding-values=auto;effect=none;effect-values=none;jpeg-quality=90;rotation=0;")
}
fn fill_nv21(b: &Bmp, d: &[u8], w: usize, h: usize) {
    let mut px = b.px.borrow_mut();
    let at = |k: usize| d.get(k).copied().unwrap_or(0) as f32;
    for y in 0..h {
        for x in 0..w {
            let l = at(y * w + x);
            let c = w * h + (y / 2) * w + (x / 2) * 2;
            let (u, v) = (at(c + 1) - 128., at(c) - 128.);
            let q = |v: f32| (v + 0.5).clamp(0., 255.) as u32;
            b.set(&mut px, x as i32, y as i32, 0xff00_0000 | q(l + 1.402 * v) | q(l - 0.344136 * u - 0.714136 * v) << 8 | q(l + 1.772 * u) << 16);
        }
    }
}
fn preview_bmp(c: &Rc<RefCell<Cam>>, d: &[u8], w: usize, h: usize) -> Rc<Bmp> {
    let b = { let mut c = c.borrow_mut(); match c.preview_bmp.take() {
        Some(b) if b.w == w as i32 && b.h == h as i32 => b,
        _ => { let b = Bmp::new(w as i32, h as i32, Fmt::Rgba); b.opaque.set(true); Rc::new(b) }
    } };
    fill_nv21(&b, d, w, h);
    b.dirty();
    c.borrow_mut().preview_bmp = Some(b.clone());
    b
}
fn jpeg_from_nv21(d: &[u8], w: usize, h: usize) -> Vec<u8> {
    let at = |k: usize| d.get(k).copied().unwrap_or(0) as f32;
    crate::gfx::jpeg::encode(w, h, 90, &|x, y| {
        let l = at(y * w + x);
        let c = w * h + (y / 2) * w + (x / 2) * 2;
        let (u, v) = (at(c + 1) - 128., at(c) - 128.);
        let q = |v: f32| (v + 0.5).clamp(0., 255.) as u32;
        q(l + 1.402 * v) | q(l - 0.344136 * u - 0.714136 * v) << 8 | q(l + 1.772 * u) << 16 | 0xff00_0000
    })
}
fn post(vm: &mut Vm, weak: Ref, what: u32, arg1: u32, obj: Ref) -> Trap {
    let c = vm.boot("Landroid/hardware/Camera;");
    let m = vm.method(c, "postEventFromNative", "(Ljava/lang/Object;IIILjava/lang/Object;)V");
    Trap::call(m, &[weak, what, arg1, 0, obj])
}
fn post_done(_: &mut Vm, _: &[u32], _: Result<u64, Ref>) -> NRes { Ok(0) }
fn after_shutter(vm: &mut Vm, st: &[u32], r: Result<u64, Ref>) -> NRes {
    if let Err(e) = r { return Err(Trap::Throw(e)); }
    if st[2] & MSG_COMPRESSED_IMAGE != 0 && st[1] != 0 { Err(post(vm, st[0], MSG_COMPRESSED_IMAGE, 0, st[1]).then(post_done, &[], 0)) } else { Ok(0) }
}
fn setup_cam(vm: &mut Vm, st: &[u32], r: Result<u64, Ref>) -> NRes {
    match r {
        Ok(v) if v != 0 => {}
        Ok(_) => return Ok(-13i32 as u32 as u64),
        Err(e) => return Err(Trap::Throw(e)),
    }
    let (this, weak, id) = (st[0], st[1], st[2]);
    if id as usize >= vm.host.camera_count() { return Ok(-19i32 as u32 as u64); }
    let peer = vm.global(weak);
    let cam = Rc::new(RefCell::new(Cam { peer, w: 0, h: 0, previewing: false, preview: None, params: default_params(640, 480), frame: Vec::new(), preview_bmp: None, has_cb: false, manual: false }));
    vm.set_field(this, "mNativeContext", crate::handle(cam.clone()));
    vm.ext.fw.camera.list.push(cam);
    Ok(0)
}
fn free_cam(vm: &mut Vm, a: A) -> NRes {
    let h = vm.get_field(a.r(0), "mNativeContext");
    if h == 0 { return Ok(0); }
    vm.set_field(a.r(0), "mNativeContext", 0);
    let cam = *unsafe { Box::from_raw(h as usize as *mut Rc<RefCell<Cam>>) };
    vm.ext.fw.camera.list.retain(|x| !Rc::ptr_eq(x, &cam));
    let (previewing, peer) = { let mut c = cam.borrow_mut(); let p = c.previewing; c.previewing = false; c.frame.clear(); c.preview_bmp = None; (p, std::mem::take(&mut c.peer)) };
    if previewing { vm.host.camera_close(); }
    if peer != 0 { vm.drop_global(peer); }
    Ok(0)
}
fn set_surface(vm: &mut Vm, a: A, texture: bool) -> NRes {
    let Some(cam) = cam_of(vm, a) else { return err("Ljava/lang/RuntimeException;", "Camera has been released"); };
    let s = if a.r(1) == 0 { None } else if texture { super::view::texture_of(vm, a.r(1)) } else { super::view::surface_of(vm, a.r(1)) };
    cam.borrow_mut().preview = s;
    Ok(0)
}
pub fn tick(vm: &mut Vm) -> u64 {
    let list: Vec<_> = vm.ext.fw.camera.list.clone();
    let mut active = false;
    for c in list {
        let (previewing, w, h, preview) = { let b = c.borrow(); (b.previewing, b.w, b.h, b.preview.clone()) };
        if !previewing || w == 0 || h == 0 { continue; }
        active = true;
        let need = w as usize * h as usize * 3 / 2;
        let mut frame = { let mut b = c.borrow_mut(); if b.frame.len() != need { b.frame.resize(need, 0); } std::mem::take(&mut b.frame) };
        let n = vm.host.camera_read(&mut frame);
        if n >= need {
            if let Some(s) = preview { super::view::queue(vm, &s, preview_bmp(&c, &frame, w as usize, h as usize)); }
        } else {
            frame.clear();
        }
        c.borrow_mut().frame = frame;
    }
    if active { 33_000_000 } else { u64::MAX }
}
pub fn register(n: &mut Nats) {
    n.class("Landroid/hardware/Camera;");
    n.n("getNumberOfCameras", |vm, _| Ok(vm.host.camera_count() as u64));
    n.n("_getCameraInfo", |vm, a| {
        let i = a.r(1);
        if i != 0 {
            vm.set_field(i, "facing", 0);
            vm.set_field(i, "orientation", 0);
            vm.set_field(i, "canDisableShutterSound", 1);
        }
        Ok(0)
    });
    n.n("native_setup", |vm, a| {
        let st = [a.r(0), a.r(1), a.u(2)];
        let c = vm.boot("Ltinydroid/Sys;");
        let m = vm.method(c, "mayCamera", "()Z");
        Err(Trap::call(m, &[]).then(setup_cam, &st, 0b11))
    });
    n.n("native_release", free_cam);
    n.n("setPreviewSurface", |vm, a| set_surface(vm, a, false));
    n.n("setPreviewTexture", |vm, a| set_surface(vm, a, true));
    n.n("setPreviewCallbackSurface", |_, _| Ok(0));
    n.n("startPreview", |vm, a| {
        let Some(cam) = cam_of(vm, a) else { return err("Ljava/lang/RuntimeException;", "startPreview failed"); };
        let (previewing, params) = { let b = cam.borrow(); (b.previewing, b.params.clone()) };
        if previewing { return Ok(0); }
        let (w, h) = parse_size(&params, "preview-size=").unwrap_or((640, 480));
        if !vm.host.camera_open(w, h) { return err("Ljava/lang/RuntimeException;", "startPreview failed"); }
        let (w, h) = vm.host.camera_size();
        let mut b = cam.borrow_mut();
        b.w = w; b.h = h; b.previewing = true; b.frame.clear(); b.preview_bmp = None;
        Ok(0)
    });
    n.n("_stopPreview", |vm, a| {
        if let Some(cam) = cam_of(vm, a) {
            let was = { let mut b = cam.borrow_mut(); let w = b.previewing; b.previewing = false; b.frame.clear(); b.preview_bmp = None; w };
            if was { vm.host.camera_close(); }
        }
        Ok(0)
    });
    n.n("previewEnabled", |vm, a| Ok(cam_of(vm, a).is_some_and(|c| c.borrow().previewing) as u64));
    n.n("setHasPreviewCallback", |vm, a| {
        if let Some(cam) = cam_of(vm, a) { let mut b = cam.borrow_mut(); b.has_cb = a.z(1); b.manual = a.z(2); }
        Ok(0)
    });
    n.n("_addCallbackBuffer", |_, _| Ok(0));
    n.n("native_autoFocus", |vm, a| {
        let Some(cam) = cam_of(vm, a) else { return Ok(0); };
        let peer = cam.borrow().peer;
        let weak = if peer == 0 { 0 } else { vm.globals[peer as usize] };
        if weak == 0 { return Ok(0); }
        Err(post(vm, weak, MSG_FOCUS, 1, 0))
    });
    n.n("native_cancelAutoFocus", |_, _| Ok(0));
    n.n("native_takePicture", |vm, a| {
        let Some(cam) = cam_of(vm, a) else { return err("Ljava/lang/RuntimeException;", "takePicture failed"); };
        let (previewing, w, h, mut frame, peer) = { let mut b = cam.borrow_mut(); (b.previewing, b.w, b.h, std::mem::take(&mut b.frame), b.peer) };
        if !previewing || w == 0 || h == 0 { return err("Ljava/lang/RuntimeException;", "takePicture failed"); }
        let need = w as usize * h as usize * 3 / 2;
        if frame.len() < need {
            frame.resize(need, 0);
            if vm.host.camera_read(&mut frame) < need { return err("Ljava/lang/RuntimeException;", "takePicture failed"); }
        }
        let msg = a.u(1);
        let jpeg = if msg & MSG_COMPRESSED_IMAGE != 0 { Some(jpeg_from_nv21(&frame, w as usize, h as usize)) } else { None };
        { let mut b = cam.borrow_mut(); b.previewing = false; b.frame.clear(); }
        vm.host.camera_close();
        let weak = if peer == 0 { 0 } else { vm.globals[peer as usize] };
        if weak == 0 { return Ok(0); }
        let jr = jpeg.map_or(0, |v| vm.arr_bytes(&v));
        if msg & MSG_SHUTTER != 0 {
            Err(post(vm, weak, MSG_SHUTTER, 0, 0).then(after_shutter, &[weak, jr, msg], 0b11))
        } else if jr != 0 {
            Err(post(vm, weak, MSG_COMPRESSED_IMAGE, 0, jr).then(post_done, &[], 0))
        } else { Ok(0) }
    });
    n.n("native_setParameters", |vm, a| {
        if let Some(cam) = cam_of(vm, a) {
            let s = vm.str_get(a.r(1));
            let mut b = cam.borrow_mut();
            b.params = if s.is_empty() { default_params(640, 480) } else { s };
        }
        Ok(0)
    });
    n.n("native_getParameters", |vm, a| {
        let Some(cam) = cam_of(vm, a) else { return err("Ljava/lang/RuntimeException;", "getParameters failed (empty parameters)"); };
        let s = { let b = cam.borrow(); if b.params.is_empty() { default_params(640, 480) } else { b.params.clone() } };
        Ok(vm.str_new(&s) as u64)
    });
    for s in ["reconnect", "lock", "unlock", "startSmoothZoom", "stopSmoothZoom", "setDisplayOrientation", "_startFaceDetection", "_stopFaceDetection", "enableFocusMoveCallback", "setAudioRestriction"] { n.n(s, |_, _| Ok(0)); }
    n.n("_enableShutterSound", |_, _| Ok(1));
    n.n("getAudioRestriction", |_, _| Ok(0));
}
