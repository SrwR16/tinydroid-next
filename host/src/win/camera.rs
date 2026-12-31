//! The camera is not implemented on Windows yet.
#[derive(Default)]
pub struct Cam;
pub fn count() -> usize { 0 }
impl Cam {
    pub fn open(&mut self, _width: u32, _height: u32) -> bool { false }
    pub fn size(&self) -> (u32, u32) { (0, 0) }
    pub fn read(&mut self, _out: &mut [u8]) -> usize { 0 }
    pub fn close(&mut self) {}
}
