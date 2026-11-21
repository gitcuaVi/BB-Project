//! SplitMix64: PRNG nhỏ, tự chứa, cho kết quả ổn định giữa version/nền tảng.
//! Không dùng cho bảo mật; chỉ để cùng seed sinh cùng kịch bản.

#[derive(Debug, Clone)]
pub struct SeededRng {
    state: u64,
}
impl SeededRng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Số trong `0..bound` (bound = 0 → 0). Sai lệch modulo không đáng kể với bound nhỏ.
    pub fn below(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            0
        } else {
            self.next_u64() % bound
        }
    }

    /// true với xác suất `permille`/1000.
    pub fn chance(&mut self, permille: u16) -> bool {
        self.below(1000) < u64::from(permille)
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        let index = usize::try_from(self.below(items.len() as u64)).ok()?;
        items.get(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence_and_known_first_value() {
        let mut a = SeededRng::new(42);
        let mut b = SeededRng::new(42);
        let first: Vec<u64> = (0..5).map(|_| a.next_u64()).collect();
        let second: Vec<u64> = (0..5).map(|_| b.next_u64()).collect();
        assert_eq!(first, second);
        // Giá trị tham chiếu của SplitMix64(seed=0): khóa thuật toán, tránh đổi âm thầm.
        assert_eq!(SeededRng::new(0).next_u64(), 0xE220_A839_7B1D_CDAF);
        assert_ne!(SeededRng::new(43).next_u64(), first[0]);
    }

    #[test]
    fn bounded_helpers_stay_in_range() {
        let mut rng = SeededRng::new(7);
        assert!((0..1000).all(|_| rng.below(10) < 10));
        assert_eq!(rng.below(0), 0);
        assert!((0..100).all(|_| !rng.chance(0)));
        assert!((0..100).all(|_| rng.chance(1000)));
        assert_eq!(rng.pick::<u8>(&[]), None);
    }
}
