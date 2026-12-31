//! NV12, YUY2 and RGB32 frame conversion to Android Camera1 NV21.

fn clamp(v: i32) -> u8 { v.clamp(0, 255) as u8 }
pub fn nv12(src: &[u8], w: usize, h: usize, out: &mut [u8]) -> bool {
    let y = w * h;
    let need = y * 3 / 2;
    if src.len() < need || out.len() < need { return false; }
    out[..y].copy_from_slice(&src[..y]);
    for i in 0..y / 4 { let c = y + i * 2; out[c] = src[c + 1]; out[c + 1] = src[c]; }
    true
}
pub fn yuy2(src: &[u8], w: usize, h: usize, out: &mut [u8]) -> bool {
    let y = w * h;
    let need = y * 3 / 2;
    if src.len() < y * 2 || out.len() < need { return false; }
    for row in 0..h {
        for x in (0..w).step_by(2) {
            let p = (row * w + x) * 2;
            let y0 = src[p]; let u = src[p + 1]; let y1 = src[p + 2]; let v = src[p + 3];
            out[row * w + x] = y0;
            if x + 1 < w { out[row * w + x + 1] = y1; }
            if row & 1 == 0 && row + 1 < h {
                let c = y + (row / 2) * w + x;
                if c + 1 < need { out[c] = v; out[c + 1] = u; }
            }
        }
    }
    true
}
pub fn rgb32(src: &[u8], w: usize, h: usize, out: &mut [u8]) -> bool {
    let y = w * h;
    let need = y * 3 / 2;
    if src.len() < y * 4 || out.len() < need { return false; }
    for row in 0..h {
        for x in 0..w {
            let p = (row * w + x) * 4;
            let (b, g, r) = (src[p] as i32, src[p + 1] as i32, src[p + 2] as i32);
            out[row * w + x] = clamp((77 * r + 150 * g + 29 * b) >> 8);
            if row & 1 == 0 && x & 1 == 0 && row + 1 < h && x + 1 < w {
                let c = y + (row / 2) * w + x;
                if c + 1 < need {
                    out[c] = clamp(((128 * r - 107 * g - 21 * b) >> 8) + 128);
                    out[c + 1] = clamp(((-43 * r - 85 * g + 128 * b) >> 8) + 128);
                }
            }
        }
    }
    true
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn converts_to_nv21() {
        let mut out = [0u8; 6];
        // 2x2 NV12: Y=16, U=100, V=200
        assert!(nv12(&[16, 16, 16, 16, 100, 200], 2, 2, &mut out));
        assert_eq!(&out[..4], &[16, 16, 16, 16]);
        assert_eq!(&out[4..], &[200, 100]);
        let mut out = [0u8; 6];
        // 2x2 YUY2: two rows of Y0=16, U=100, Y1=32, V=200
        assert!(yuy2(&[16, 100, 32, 200, 16, 100, 32, 200], 2, 2, &mut out));
        assert_eq!(&out[..4], &[16, 32, 16, 32]);
        assert_eq!(&out[4..], &[200, 100]);
        let mut out = [0u8; 6];
        // 2x2 RGB32 gray 128, little-endian B,G,R,X
        let px = [128u8, 128, 128, 0];
        assert!(rgb32(&[px, px, px, px].concat(), 2, 2, &mut out));
        assert_eq!(&out[..4], &[128, 128, 128, 128]);
        assert_eq!(&out[4..], &[128, 128]);
        let mut small = [0u8; 4];
        assert!(!nv12(&[0; 6], 2, 2, &mut small));
    }
}
