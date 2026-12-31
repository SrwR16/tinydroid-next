//! Ed25519 signature verification for the update manifest. Verification only:
//! no secret key ever lives in the program, and no new crate is needed.
//! Field arithmetic is modulo 2^255 - 19; points use extended Edwards coordinates.

const P: [u64; 4] = [0xffff_ffff_ffff_ffed, 0xffff_ffff_ffff_ffff, 0xffff_ffff_ffff_ffff, 0x7fff_ffff_ffff_ffff];
const L: [u64; 4] = [0x5812_631a_5cf5_d3ed, 0x14de_f9de_a2f7_9cd6, 0, 0x1000_0000_0000_0000];
// (p + 3) / 8 = 2^252 - 2
const SQRT_EXP: [u64; 4] = [0xffff_ffff_ffff_fffe, 0xffff_ffff_ffff_ffff, 0xffff_ffff_ffff_ffff, 0x0fff_ffff_ffff_ffff];
// -121665 / 121666 mod p
const D: Fe = Fe([0x75eb_4dca_1359_78a3, 0x0070_0a4d_4141_d8ab, 0x8cc7_4079_7779_e898, 0x5203_6cee_2b6f_fe73]);
const D2: Fe = Fe([0xebd6_9b94_26b2_f159, 0x00e0_149a_8283_b156, 0x198e_80f2_eef3_d130, 0x2406_d9dc_56df_fce7]);
const SQRT_M1: Fe = Fe([0xc4ee_1b27_4a0e_a0b0, 0x2f43_1806_ad2f_e478, 0x2b4d_0099_3dfb_d7a7, 0x2b83_2480_4fc1_df0b]);
const BX: Fe = Fe([0xc956_2d60_8f25_d51a, 0x692c_c760_9525_a7b2, 0xc0a4_e231_fdd6_dc5c, 0x2169_36d3_cd6e_53fe]);
const BY: Fe = Fe([0x6666_6666_6666_6658, 0x6666_6666_6666_6666, 0x6666_6666_6666_6666, 0x6666_6666_6666_6666]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Fe([u64; 4]);
#[derive(Clone, Copy, Debug)]
struct Pt { x: Fe, y: Fe, z: Fe, t: Fe }

fn ge(a: &[u64; 4], b: &[u64; 4]) -> bool {
    for i in (0..4).rev() {
        if a[i] != b[i] { return a[i] > b[i]; }
    }
    true
}
fn sub_p(a: &mut [u64; 4]) {
    let mut borrow = 0u128;
    for i in 0..4 {
        let sub = P[i] as u128 + borrow;
        let x = a[i] as u128;
        if x >= sub { a[i] = (x - sub) as u64; borrow = 0; } else { a[i] = ((1u128 << 64) + x - sub) as u64; borrow = 1; }
    }
}
impl Fe {
    const ZERO: Fe = Fe([0; 4]);
    const ONE: Fe = Fe([1, 0, 0, 0]);
    fn from_le(b: [u8; 32]) -> Fe {
        let mut l = [0u64; 4];
        for i in 0..4 { l[i] = u64::from_le_bytes(b[i * 8..i * 8 + 8].try_into().unwrap()); }
        Fe(l)
    }
    fn is_zero(&self) -> bool { self.0 == [0; 4] }
    fn canonical(&self) -> bool { !ge(&self.0, &P) }
    fn add(self, b: Fe) -> Fe {
        let mut r = [0u64; 4];
        let mut carry = 0u128;
        for i in 0..4 { let v = self.0[i] as u128 + b.0[i] as u128 + carry; r[i] = v as u64; carry = v >> 64; }
        while carry != 0 || ge(&r, &P) { if ge(&r, &P) { sub_p(&mut r); } else { break; } }
        Fe(r)
    }
    fn sub(self, b: Fe) -> Fe {
        let mut r = [0u64; 4];
        let mut borrow = 0u128;
        for i in 0..4 {
            let sub = b.0[i] as u128 + borrow;
            let x = self.0[i] as u128;
            if x >= sub { r[i] = (x - sub) as u64; borrow = 0; } else { r[i] = ((1u128 << 64) + x - sub) as u64; borrow = 1; }
        }
        if borrow != 0 {
            let mut carry = 0u128;
            for i in 0..4 { let v = r[i] as u128 + P[i] as u128 + carry; r[i] = v as u64; carry = v >> 64; }
        }
        Fe(r)
    }
    fn neg(self) -> Fe { Fe::ZERO.sub(self) }
    fn mul(self, b: Fe) -> Fe {
        let mut t = [0u64; 8];
        for i in 0..4 {
            let mut carry = 0u128;
            for j in 0..4 {
                let v = self.0[i] as u128 * b.0[j] as u128 + t[i + j] as u128 + carry;
                t[i + j] = v as u64;
                carry = v >> 64;
            }
            t[i + 4] = carry as u64;
        }
        // 2^256 = 38 mod (2^255 - 19)
        let mut r = [0u64; 4];
        let mut carry = 0u128;
        for i in 0..4 {
            let v = t[i] as u128 + 38 * t[i + 4] as u128 + carry;
            r[i] = v as u64;
            carry = v >> 64;
        }
        let mut c = carry * 38;
        while c != 0 {
            let mut next = 0u128;
            for i in 0..4 { let v = r[i] as u128 + c; r[i] = v as u64; c = v >> 64; }
            c *= 38;
            let _ = next;
        }
        while ge(&r, &P) { sub_p(&mut r); }
        Fe(r)
    }
    fn square(self) -> Fe { self.mul(self) }
    fn pow(self, e: &[u64; 4]) -> Fe {
        let mut r = Fe::ONE;
        let mut b = self;
        for i in 0..4 {
            let mut bit = 0;
            while bit < 64 {
                if (e[i] >> bit) & 1 != 0 { r = r.mul(b); }
                b = b.square();
                bit += 1;
            }
        }
        r
    }
    fn invert(self) -> Option<Fe> {
        if self.is_zero() { return None; }
        let mut e = P;
        e[0] = e[0].wrapping_sub(2);
        Some(self.pow(&e))
    }
    fn sqrt(self) -> Option<Fe> {
        let mut x = self.pow(&SQRT_EXP);
        if x.square() == self { return Some(x); }
        x = x.mul(SQRT_M1);
        if x.square() == self { Some(x) } else { None }
    }
    fn is_odd(&self) -> bool { self.0[0] & 1 == 1 }
}
impl Pt {
    fn identity() -> Pt { Pt { x: Fe::ZERO, y: Fe::ONE, z: Fe::ONE, t: Fe::ZERO } }
    fn base() -> Pt { Pt { x: BX, y: BY, z: Fe::ONE, t: BX.mul(BY) } }
    fn add(&self, o: &Pt) -> Pt {
        let a = self.y.sub(self.x).mul(o.y.sub(o.x));
        let b = self.y.add(self.x).mul(o.y.add(o.x));
        let c = self.t.mul(D2).mul(o.t);
        let d = self.z.mul(o.z).mul(Fe([2, 0, 0, 0]));
        let e = b.sub(a);
        let f = d.sub(c);
        let g = d.add(c);
        let h = b.add(a);
        Pt { x: e.mul(f), y: g.mul(h), z: f.mul(g), t: e.mul(h) }
    }
    fn double(&self) -> Pt { self.add(self) }
    fn mul(&self, s: &[u64; 4]) -> Pt {
        let mut r = Pt::identity();
        for i in (0..4).rev() {
            for bit in (0..64).rev() {
                r = r.double();
                if (s[i] >> bit) & 1 != 0 { r = r.add(self); }
            }
        }
        r
    }
    fn decompress(b: &[u8; 32]) -> Option<Pt> {
        let sign = b[31] >> 7;
        let mut yb = *b;
        yb[31] &= 0x7f;
        let y = Fe::from_le(yb);
        if !y.canonical() { return None; }
        let y2 = y.square();
        let u = y2.sub(Fe::ONE);
        let v = y2.mul(D).add(Fe::ONE);
        let vinv = v.invert()?;
        let mut x = u.mul(vinv).sqrt()?;
        if x.is_odd() != (sign == 1) { x = x.neg(); }
        if x.is_zero() && sign == 1 { return None; }
        Some(Pt { x, y, z: Fe::ONE, t: x.mul(y) })
    }
    fn same(&self, o: &Pt) -> bool {
        self.x.mul(o.z) == o.x.mul(self.z) && self.y.mul(o.z) == o.y.mul(self.z)
    }
}

fn scalar_from_le(b: &[u8; 64]) -> [u64; 4] {
    let mut r = [0u64; 4];
    for i in (0..512).rev() {
        let bit = ((b[i / 8] >> (i % 8)) & 1) as u128;
        let mut carry = bit;
        for j in 0..4 {
            let v = ((r[j] as u128) << 1) + carry;
            r[j] = v as u64;
            carry = v >> 64;
        }
        if ge(&r, &L) {
            let mut borrow = 0u128;
            for j in 0..4 {
                let sub = L[j] as u128 + borrow;
                let x = r[j] as u128;
                if x >= sub { r[j] = (x - sub) as u64; borrow = 0; } else { r[j] = ((1u128 << 64) + x - sub) as u64; borrow = 1; }
            }
        }
    }
    r
}

pub fn verify(public_key: &[u8; 32], msg: &[u8], signature: &[u8; 64]) -> bool {
    let mut s_bytes = [0u8; 32];
    s_bytes.copy_from_slice(&signature[32..]);
    let s = Fe::from_le(s_bytes);
    if !s.canonical() { return false; }
    // S must be less than the group order L; S is little-endian.
    let sl = s.0;
    let mut less = false;
    for i in (0..4).rev() {
        if sl[i] < L[i] { less = true; break; }
        if sl[i] > L[i] { less = false; break; }
    }
    if !less { return false; }
    let Some(a) = Pt::decompress(public_key) else { return false };
    let mut r_bytes = [0u8; 32];
    r_bytes.copy_from_slice(&signature[..32]);
    let Some(r) = Pt::decompress(&r_bytes) else { return false };
    let mut h = tinydroid_core::crypto::Hash::new(tinydroid_core::crypto::SHA512);
    h.update(&signature[..32]);
    h.update(public_key);
    h.update(msg);
    let hb: [u8; 64] = h.finish().try_into().unwrap();
    let k = scalar_from_le(&hb);
    let lhs = Pt::base().mul(&sl);
    let rhs = r.add(&a.mul(&k));
    lhs.same(&rhs)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn unhex(s: &str) -> Vec<u8> { (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect() }
    fn arr<const N: usize>(s: &str) -> [u8; N] { unhex(s).try_into().unwrap() }
    #[test]
    fn rfc8032_vectors() {
        let pk: [u8; 32] = arr("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
        let sig: [u8; 64] = arr("e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b");
        assert!(verify(&pk, b"", &sig));
        assert!(!verify(&pk, b"x", &sig));
        let mut bad = sig; bad[0] ^= 1;
        assert!(!verify(&pk, b"", &bad));
        let pk2: [u8; 32] = arr("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c");
        let sig2: [u8; 64] = arr("92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00");
        assert!(verify(&pk2, &[0x72], &sig2));
        assert!(!verify(&pk2, b"", &sig2));
    }
}
