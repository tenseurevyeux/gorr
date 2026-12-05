use crate::types::{MAX_CELLS, Stone};

pub type ZobristHash = u128;

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    const fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    const fn next_u128(&mut self) -> u128 {
        let hi = self.next_u64() as u128;
        let lo = self.next_u64() as u128;
        (hi << 64) | lo
    }
}

struct ZobristTable {
    stones: [[ZobristHash; MAX_CELLS]; 2],
}

const fn generate_table() -> ZobristTable {
    let mut rng = SplitMix64::new(0x1234_5678_9ABC_DEF0);
    let mut stones = [[0u128; MAX_CELLS]; 2];

    let mut color = 0;
    while color < 2 {
        let mut idx = 0;
        while idx < MAX_CELLS {
            stones[color][idx] = rng.next_u128();
            idx += 1;
        }
        color += 1;
    }

    let _side_to_move = rng.next_u128();
    ZobristTable { stones }
}

static TABLE: ZobristTable = generate_table();

#[inline]
pub(crate) fn stone_hash(color: Stone, idx: usize) -> ZobristHash {
    // Out of bounds condition should be checked
    TABLE.stones[color as usize][idx]
}
