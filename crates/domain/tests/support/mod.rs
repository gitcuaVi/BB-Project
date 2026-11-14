//! Hỗ trợ test dùng chung cho nhiều test binary (mỗi binary chỉ dùng một phần).
//! Bộ sinh input có seed cho property test, không cần dependency ngoài: cùng seed luôn sinh
//! cùng chuỗi input, nên một case lỗi tái hiện được bằng seed in ra.
#![allow(dead_code)]

pub mod builders;

/// xorshift64*: đủ tốt cho sinh test case; không dùng cho mục đích bảo mật.
#[derive(Debug, Clone)]
pub struct SeededRng(u64);

impl SeededRng {
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut state = self.0;
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        self.0 = state;
        state.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.next_u64() % u64::try_from(bound.max(1)).unwrap_or(1)).unwrap_or(0)
    }

    pub fn pick<'a>(&mut self, choices: &'a [&'a str]) -> &'a str {
        choices[self.below(choices.len())]
    }

    /// Code point bất kỳ hợp lệ (bỏ qua surrogate), thiên về vùng hay gây lỗi.
    pub fn any_char(&mut self) -> char {
        let upper = match self.below(4) {
            0 => 0x80,
            1 => 0x3000,
            2 => 0x1_0000,
            _ => 0x11_0000,
        };
        let value = u32::try_from(self.next_u64() % upper).unwrap_or(0);
        char::from_u32(value).unwrap_or('\u{FFFD}')
    }
}

const TRICKY_PIECES: &[&str] = &[
    "\u{0323}\u{0302}",
    "👨\u{200D}👩\u{200D}👧\u{200D}👦",
    "🏽",
    "🔥",
    "\u{00A0}",
    "\u{3000}",
    "\u{200B}",
    "\u{FEFF}",
    "ß",
    "ǰ",
    "İ",
    "ı",
    "ﬃ",
    " ",
    "\t",
    "-",
    ".",
    ",",
    "0",
    "8",
    "lighter",
    "BẬT LỬA",
];

/// Chuỗi 0–63 mảnh, trộn code point ngẫu nhiên với các mảnh dễ gây lỗi.
pub fn tricky_text(rng: &mut SeededRng) -> String {
    let pieces = rng.below(64);
    let mut text = String::new();
    for _ in 0..pieces {
        if rng.below(2) == 0 {
            text.push(rng.any_char());
        } else {
            text.push_str(rng.pick(TRICKY_PIECES));
        }
    }
    text
}

/// Chạy `cases` case; mỗi case có seed riêng để in ra khi lỗi.
pub fn for_each_case(cases: u64, mut check: impl FnMut(u64, &mut SeededRng)) {
    for seed in 1..=cases {
        let mut rng = SeededRng::new(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        check(seed, &mut rng);
    }
}
