//! Capture devices as the host offers them to the runtime, with deterministic fixtures for tests.
//!
//! `TINYDROID_FAKE_HARDWARE=1` replaces the microphone, the camera and the location with fixed
//! sources; a comma-separated list of `mic`, `camera` and `location` selects only some of them.
//! Unset or `0` leaves the real devices untouched. The fixtures are documented in
//! `docs/testing.md` and exercised by `tests/fake-hardware.sh`.
use crate::os;

pub const ENV: &str = "TINYDROID_FAKE_HARDWARE";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Part { Mic, Camera, Location }

/// Which fixtures a value of `TINYDROID_FAKE_HARDWARE` turns on.
fn parse(s: &str) -> [bool; 3] {
    let s = s.trim();
    if s.is_empty() || s == "0" || s.eq_ignore_ascii_case("off") || s.eq_ignore_ascii_case("none") { return [false; 3]; }
    if s == "1" || s.eq_ignore_ascii_case("all") || s.eq_ignore_ascii_case("on") || s.eq_ignore_ascii_case("yes") { return [true; 3]; }
    let mut on = [false; 3];
    for x in s.split(',') {
        match x.trim().to_ascii_lowercase().as_str() {
            "mic" | "microphone" | "audio" => on[0] = true,
            "camera" | "cam" => on[1] = true,
            "location" | "gps" => on[2] = true,
            _ => {}
        }
    }
    on
}

fn wanted(part: Part) -> bool {
    let Some(v) = std::env::var_os(ENV) else { return false };
    let on = parse(&v.to_string_lossy());
    on[match part { Part::Mic => 0, Part::Camera => 1, Part::Location => 2 }]
}

/// The microphone: ALSA on Linux, winmm on Windows, or the fixture.
pub enum Mic { Real(os::sound::Mic), Fake(FakeMic) }

impl Default for Mic {
    fn default() -> Self {
        if wanted(Part::Mic) { Mic::Fake(FakeMic::default()) } else { Mic::Real(Default::default()) }
    }
}

impl Mic {
    pub fn open(&mut self, rate: u32, channels: u32) -> bool {
        match self { Mic::Real(m) => m.open(rate, channels), Mic::Fake(m) => m.open(rate, channels) }
    }
    pub fn read(&mut self, out: &mut [i16]) -> usize {
        match self { Mic::Real(m) => m.read(out), Mic::Fake(m) => m.read(out) }
    }
    pub fn ready(&self) -> bool { match self { Mic::Real(m) => m.ready(), Mic::Fake(m) => m.ready() } }
    pub fn close(&mut self) { match self { Mic::Real(m) => m.close(), Mic::Fake(m) => m.close() } }
}

/// The webcam: V4L2 on Linux, Media Foundation on Windows, or the fixture.
pub enum Camera { Real(os::camera::Cam), Fake(FakeCamera) }

impl Default for Camera {
    fn default() -> Self {
        if wanted(Part::Camera) { Camera::Fake(FakeCamera::default()) } else { Camera::Real(Default::default()) }
    }
}

impl Camera {
    pub fn count() -> usize {
        if wanted(Part::Camera) { 1 } else { os::camera::count() }
    }
    pub fn open(&mut self, width: u32, height: u32) -> bool {
        match self { Camera::Real(c) => c.open(width, height), Camera::Fake(c) => c.open(width, height) }
    }
    pub fn size(&self) -> (u32, u32) { match self { Camera::Real(c) => c.size(), Camera::Fake(c) => c.size() } }
    pub fn read(&mut self, out: &mut [u8]) -> usize {
        match self { Camera::Real(c) => c.read(out), Camera::Fake(c) => c.read(out) }
    }
    pub fn close(&mut self) { match self { Camera::Real(c) => c.close(), Camera::Fake(c) => c.close() } }
}

pub const FAKE_LATITUDE: f64 = -6.25;
pub const FAKE_LONGITUDE: f64 = 106.75;
pub const FAKE_ACCURACY: f64 = 15.0;

fn location(on: bool) -> Option<(f64, f64, f64)> {
    if on { Some((FAKE_LATITUDE, FAKE_LONGITUDE, FAKE_ACCURACY)) } else { None }
}

/// The fixed fix of the location fixture, when it is on.
pub fn fake_location() -> Option<(f64, f64, f64)> { location(wanted(Part::Location)) }

/// One sample of the microphone fixture: a 256-sample ramp, `(i % 256) * 256 - 32768`, in
/// interleaved order for stereo. `i` counts samples since the recorder started.
pub fn fake_sample(i: u64) -> i16 { (((i % 256) as i32) * 256 - 32768) as i16 }

#[derive(Default)]
pub struct FakeMic { rate: u32, channels: u32, pos: u64, open: bool }

impl FakeMic {
    pub fn open(&mut self, rate: u32, channels: u32) -> bool {
        let (rate, channels) = (rate.clamp(4_000, 192_000), channels.clamp(1, 8));
        if self.open && self.rate == rate && self.channels == channels { return true; }
        *self = FakeMic { rate, channels, pos: 0, open: true };
        true
    }
    pub fn read(&mut self, out: &mut [i16]) -> usize {
        if !self.open { return 0; }
        let ch = self.channels.max(1) as usize;
        let n = out.len() / ch * ch;
        for (k, v) in out[..n].iter_mut().enumerate() { *v = fake_sample(self.pos + k as u64); }
        self.pos += n as u64;
        n
    }
    pub fn ready(&self) -> bool { self.open }
    pub fn close(&mut self) { *self = FakeMic::default(); }
}

/// A frame of the camera fixture as NV21: brightness ramps from 16 at the left edge to 235 at
/// the right edge in every row, and U and V are neutral (128).
#[derive(Default)]
pub struct FakeCamera { w: u32, h: u32, open: bool }

impl FakeCamera {
    pub fn open(&mut self, width: u32, height: u32) -> bool {
        self.w = (width.clamp(16, 4096)) & !1;
        self.h = (height.clamp(16, 4096)) & !1;
        self.open = self.w >= 16 && self.h >= 16;
        self.open
    }
    pub fn size(&self) -> (u32, u32) { (self.w, self.h) }
    pub fn read(&mut self, out: &mut [u8]) -> usize {
        if !self.open || self.w == 0 || self.h == 0 { return 0; }
        let (w, h) = (self.w as usize, self.h as usize);
        let need = w * h * 3 / 2;
        if out.len() < need { return 0; }
        for y in 0..h {
            for x in 0..w {
                let l = if w > 1 { 16 + (x * 219 / (w - 1)) as u8 } else { 128 };
                out[y * w + x] = l;
            }
        }
        out[w * h..need].fill(128);
        need
    }
    pub fn close(&mut self) { *self = FakeCamera::default(); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_fixtures() {
        for (v, want) in [
            ("", [false, false, false]), ("0", [false, false, false]), ("off", [false, false, false]),
            ("1", [true, true, true]), ("all", [true, true, true]), ("on", [true, true, true]),
            ("mic", [true, false, false]), (" camera , location ", [false, true, true]),
            ("camera,mic", [true, true, false]), ("nonsense", [false, false, false]),
        ] { assert_eq!(parse(v), want, "{v:?}"); }
    }

    #[test]
    fn microphone_ramp_and_formats() {
        let mut m = FakeMic::default();
        assert_eq!(m.read(&mut [0i16; 4]), 0);
        assert!(m.open(48_000, 1));
        assert!(m.ready());
        let mut mono = [0i16; 258];
        assert_eq!(m.read(&mut mono), 258);
        assert_eq!(mono[0], -32768);
        assert_eq!(mono[1], -32512);
        assert_eq!(mono[128], 0);
        assert_eq!(mono[255], 32512);
        assert_eq!(mono[256], -32768);
        assert_eq!(mono[257], -32512);
        // 8-bit takes phase, float divides by 32768
        assert_eq!((mono[0] >> 8) + 128, 0);
        assert_eq!((mono[128] >> 8) + 128, 128);
        assert_eq!(mono[128] as f32 / 32768., 0.0);
        assert_eq!(mono[1] as f32 / 32768., -32512. / 32768.);
        // stereo counts samples across both channels, and continues where it stopped
        assert!(m.open(44_100, 2));
        let mut stereo = [0i16; 4];
        assert_eq!(m.read(&mut stereo), 4);
        assert_eq!(stereo, [-32768, -32512, -32256, -32000]);
        assert_eq!(m.read(&mut stereo), 4);
        assert_eq!(stereo, [-31744, -31488, -31232, -30976]);
        m.close();
        assert!(!m.ready());
        assert_eq!(m.read(&mut mono), 0);
    }

    #[test]
    fn camera_ramp() {
        let mut c = FakeCamera::default();
        assert_eq!(c.open(64, 48), true);
        assert_eq!(c.size(), (64, 48));
        let mut frame = vec![0u8; 64 * 48 * 3 / 2];
        assert_eq!(c.read(&mut frame), frame.len());
        assert_eq!(frame[0], 16);
        assert_eq!(frame[63], 235);
        assert_eq!(frame[64 * 24 + 1] > 16, true);
        assert_eq!(frame[64 * 24], 16);
        assert_eq!(frame[64 * 48..].iter().all(|&x| x == 128), true);
        assert_eq!(c.read(&mut frame[..10]), 0);
        // odd sizes are made even, tiny ones stay at least 16
        assert_eq!(c.open(15, 17), true);
        assert_eq!(c.size(), (16, 16));
        assert_eq!(c.open(65, 49), true);
        assert_eq!(c.size(), (64, 48));
        c.close();
        assert_eq!(c.size(), (0, 0));
        assert_eq!(c.read(&mut frame), 0);
    }

    #[test]
    fn fixed_location() {
        assert_eq!(location(true), Some((-6.25, 106.75, 15.0)));
        assert_eq!(location(false), None);
    }
}
