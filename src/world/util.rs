//! What Ice and Fire's world generation code shares: its rolls, made the same in every chunk,
//! and its shapes.

pub fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The roll at `p` for `salt`, the same in every chunk.
pub fn hash(seed: u64, p: [i32; 3], salt: u64) -> u64 {
    let mut h = mix(seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    h = mix(h ^ (p[0] as i64 as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93));
    h = mix(h ^ (p[1] as i64 as u64).wrapping_mul(0xA076_1D64_78BD_642F));
    mix(h ^ (p[2] as i64 as u64).wrapping_mul(0xE703_7ED1_A0B4_28DB))
}

pub fn unit(h: u64) -> f64 {
    (h >> 11) as f64 / (1u64 << 53) as f64
}


/// A feature's own random, for its shape (the boulder's lumps, the spire's bumps).
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix(self.0)
    }
    pub fn int(&mut self, bound: i32) -> i32 {
        if bound <= 0 { 0 } else { (self.next() % bound as u64) as i32 }
    }
    pub fn boolean(&mut self) -> bool {
        self.next() & 1 == 1
    }
    pub fn float(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// `getCircularArea(radius, height)`: Ice and Fire's squared radius for a spheroid of `radius`.
pub fn area(radius: i32, height: i32) -> i64 {
    let a = ((radius + height + radius) as f32 * 0.333_f32 + 0.5_f32) as f64;
    (a * a).floor() as i64
}

pub fn d2(a: [i32; 3], b: [i32; 3]) -> i64 {
    (0..3).map(|i| (a[i] - b[i]) as i64 * (a[i] - b[i]) as i64).sum()
}

/// North, east, south, west, as Ice and Fire's `HORIZONTALS`.
pub const HORIZONTALS: [[i32; 3]; 4] = [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]];

pub fn add(a: [i32; 3], d: [i32; 3], n: i32) -> [i32; 3] {
    [a[0] + d[0] * n, a[1] + d[1] * n, a[2] + d[2] * n]
}

