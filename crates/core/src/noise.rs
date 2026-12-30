//! The orders in which cells are filled.

pub const SIDE: usize = 64;

/// Blue noise: every cell of a square that can be repeated gets a rank, and those filled first keep the most distance.
/// The result is 0 to 255, each value equally often.
pub fn blue() -> Vec<u8> {
    const N: usize = SIDE * SIDE;
    // How much a filled cell weighs on the ones around it, across the edges too.
    let near: Vec<f32> = (0..N)
        .map(|i| {
            let d = |v: usize| v.min(SIDE - v) as f32;
            let (x, y) = (d(i % SIDE), d(i / SIDE));
            (-(x * x + y * y) / (2.0 * 1.5 * 1.5)).exp()
        })
        .collect();
    // A little unevenness, or the first cells would stand in rows.
    let mut seed = 1u32;
    let mut weight: Vec<f32> = (0..N)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as f32 / 65536.0 * 1e-3
        })
        .collect();
    let mut out = vec![0; N];
    for rank in 0..N {
        let at = (0..N).min_by(|a, b| weight[*a].total_cmp(&weight[*b])).unwrap_or(0);
        out[at] = (rank * 256 / N) as u8;
        let (ax, ay) = (at % SIDE, at / SIDE);
        for y in 0..SIDE {
            let row = (y + SIDE - ay) % SIDE * SIDE;
            for x in 0..SIDE {
                weight[y * SIDE + x] += near[row + (x + SIDE - ax) % SIDE];
            }
        }
        weight[at] = f32::MAX;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn even_and_without_clumps() {
        let b = blue();
        for v in 0..=255u8 {
            assert_eq!(b.iter().filter(|x| **x == v).count(), SIDE * SIDE / 256);
        }
        // Among the first sixth hardly any two cells touch; by chance it would be more than a hundred.
        let on = |x: usize, y: usize| b[y % SIDE * SIDE + x % SIDE] < 40;
        let touching = (0..SIDE * SIDE).filter(|i| on(i % SIDE, i / SIDE) && (on(i % SIDE + 1, i / SIDE) || on(i % SIDE, i / SIDE + 1))).count();
        assert!(touching < 12, "{touching}");
    }
}
