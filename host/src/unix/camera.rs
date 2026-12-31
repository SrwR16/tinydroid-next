//! The webcam of the computer: V4L2 capture on /dev/video0, read without waiting and turned into NV21 for Android's Camera1 API.
use std::time::{Duration, Instant};

const YUYV: u32 = 0x5659_5559; // fourcc('Y', 'U', 'Y', 'V')
const VIDIOC_S_FMT: libc::c_ulong = 0xc0d0_5605; // _IOWR('V', 5, struct v4l2_format)
const VIDIOC_REQBUFS: libc::c_ulong = 0xc014_5608;
const VIDIOC_QBUF: libc::c_ulong = 0xc058_560f;
const VIDIOC_DQBUF: libc::c_ulong = 0xc058_5611;
const VIDIOC_STREAMON: libc::c_ulong = 0x4004_5612;
const VIDIOC_STREAMOFF: libc::c_ulong = 0x4004_5613;

fn r32(b: &[u8], o: usize) -> u32 { u32::from_ne_bytes(b[o..o + 4].try_into().unwrap()) }
fn w32(b: &mut [u8], o: usize, v: u32) { b[o..o + 4].copy_from_slice(&v.to_ne_bytes()); }

#[derive(Default)]
pub struct Cam { fd: i32, w: u32, h: u32, stride: usize, bufs: Vec<(*mut u8, usize)>, raw: Vec<u8>, again: Option<Instant> }

/// Is there a camera? The first video device is the one that apps see.
pub fn count() -> usize { if std::path::Path::new("/dev/video0").exists() { 1 } else { 0 } }

impl Cam {
    pub fn open(&mut self, width: u32, height: u32) -> bool {
        self.close();
        let now = Instant::now();
        if self.again.is_some_and(|a| now < a) { return false; }
        let fd = unsafe { libc::open(c"/dev/video0".as_ptr(), libc::O_RDWR | libc::O_NONBLOCK | libc::O_CLOEXEC) };
        if fd < 0 { self.again = Some(now + Duration::from_secs(5)); return false; }
        for (w, h) in [(width.clamp(16, 4096), height.clamp(16, 4096)), (640, 480)] {
            if let Some((aw, ah, stride, bufs)) = start(fd, w, h) {
                self.fd = fd; self.w = aw; self.h = ah; self.stride = stride; self.bufs = bufs; self.raw.clear(); self.again = None;
                return true;
            }
        }
        unsafe { libc::close(fd); }
        self.again = Some(now + Duration::from_secs(5));
        false
    }
    pub fn size(&self) -> (u32, u32) { (self.w, self.h) }
    /// One frame as NV21: all Y, then V and U for each 2 by 2 block. 0 if there is none yet.
    pub fn read(&mut self, out: &mut [u8]) -> usize {
        if self.fd <= 0 || self.w == 0 || self.h == 0 { return 0; }
        let (w, h, stride) = (self.w as usize, self.h as usize, self.stride);
        let need = w * h * 3 / 2;
        if out.len() < need { return 0; }
        let mut q = [0u8; 88];
        w32(&mut q, 4, 1); // V4L2_BUF_TYPE_VIDEO_CAPTURE
        w32(&mut q, 60, 1); // V4L2_MEMORY_MMAP
        if unsafe { libc::ioctl(self.fd, VIDIOC_DQBUF as _, q.as_mut_ptr()) } < 0 { return 0; }
        let idx = r32(&q, 0) as usize;
        let used = r32(&q, 8) as usize;
        let got = if let Some(&(p, len)) = self.bufs.get(idx) {
            let frame = stride * h;
            let n = used.min(len).min(frame);
            if n == 0 { 0 } else {
                self.raw.resize(frame, 0);
                unsafe { std::ptr::copy_nonoverlapping(p, self.raw.as_mut_ptr(), n); }
                n
            }
        } else { 0 };
        let mut q2 = [0u8; 88];
        w32(&mut q2, 0, idx as u32); w32(&mut q2, 4, 1); w32(&mut q2, 60, 1);
        unsafe { libc::ioctl(self.fd, VIDIOC_QBUF as _, q2.as_mut_ptr()); }
        if got < stride * h { return 0; }
        let ysize = w * h;
        for y in 0..h {
            let (row, dst) = (y * stride, y * w);
            for x in (0..w).step_by(2) {
                let p = row + x * 2;
                let y0 = self.raw[p];
                let u = self.raw[p + 1];
                let y1 = if x + 1 < w { self.raw[p + 2] } else { y0 };
                let v = self.raw[p + 3];
                out[dst + x] = y0;
                if x + 1 < w { out[dst + x + 1] = y1; }
                if y & 1 == 0 && y + 1 < h {
                    let c = ysize + (y / 2) * w + x;
                    if c + 1 < need { out[c] = v; out[c + 1] = u; }
                }
            }
        }
        need
    }
    pub fn close(&mut self) {
        if self.fd > 0 {
            let mut ty = 1u32;
            unsafe { libc::ioctl(self.fd, VIDIOC_STREAMOFF as _, &mut ty); }
            for (p, len) in self.bufs.drain(..) { unsafe { libc::munmap(p as *mut _, len); } }
            let mut req = [0u8; 20];
            w32(&mut req, 4, 1); w32(&mut req, 8, 1);
            unsafe { libc::ioctl(self.fd, VIDIOC_REQBUFS as _, req.as_mut_ptr()); libc::close(self.fd); }
        } else { self.bufs.clear(); }
        self.fd = 0; self.w = 0; self.h = 0; self.stride = 0; self.raw.clear();
    }
}

fn start(fd: i32, w: u32, h: u32) -> Option<(u32, u32, usize, Vec<(*mut u8, usize)>)> {
    // struct v4l2_format is 208 bytes: type, then a union whose first member is v4l2_pix_format
    let mut f = [0u8; 208];
    w32(&mut f, 0, 1); // V4L2_BUF_TYPE_VIDEO_CAPTURE
    w32(&mut f, 8, w); w32(&mut f, 12, h); w32(&mut f, 16, YUYV); w32(&mut f, 20, 0);
    w32(&mut f, 24, w * 2); w32(&mut f, 28, w * h * 2);
    if unsafe { libc::ioctl(fd, VIDIOC_S_FMT as _, f.as_mut_ptr()) } < 0 { return None; }
    let (aw, ah, pf, stride) = (r32(&f, 8), r32(&f, 12), r32(&f, 16), r32(&f, 24) as usize);
    if pf != YUYV || aw == 0 || ah == 0 { return None; }
    let stride = stride.max(aw as usize * 2);
    let mut req = [0u8; 20];
    w32(&mut req, 0, 4); w32(&mut req, 4, 1); w32(&mut req, 8, 1);
    if unsafe { libc::ioctl(fd, VIDIOC_REQBUFS as _, req.as_mut_ptr()) } < 0 { return None; }
    let n = r32(&req, 0).min(8);
    if n == 0 { return None; }
    let mut bufs = Vec::new();
    let mut fail = |fd: i32, bufs: &mut Vec<(*mut u8, usize)>| {
        let mut ty = 1u32;
        unsafe { libc::ioctl(fd, VIDIOC_STREAMOFF as _, &mut ty); }
        for (p, len) in bufs.drain(..) { unsafe { libc::munmap(p as *mut _, len); } }
    };
    for i in 0..n {
        let mut b = [0u8; 88];
        w32(&mut b, 0, i); w32(&mut b, 4, 1); w32(&mut b, 60, 1);
        if unsafe { libc::ioctl(fd, VIDIOC_QBUF as _, b.as_mut_ptr()) } < 0 { fail(fd, &mut bufs); return None; }
        let (off, len) = (r32(&b, 64) as i64, r32(&b, 72) as usize);
        let p = unsafe { libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, off) };
        if p == libc::MAP_FAILED || len == 0 { fail(fd, &mut bufs); return None; }
        bufs.push((p as *mut u8, len));
    }
    let mut ty = 1u32;
    if unsafe { libc::ioctl(fd, VIDIOC_STREAMON as _, &mut ty) } < 0 { fail(fd, &mut bufs); return None; }
    Some((aw, ah, stride, bufs))
}
