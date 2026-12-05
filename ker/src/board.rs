use crate::types::{MAX_BOARD_SIZE, MoveError, Stone};
use crate::zobrist::{self, ZobristHash};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) struct BitBoard<const N: usize, const WORDS: usize> {
    pub(crate) stones: [[u64; WORDS]; 2],
    pub(crate) hash: ZobristHash,
}

impl<const N: usize, const WORDS: usize> Default for BitBoard<N, WORDS> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize, const WORDS: usize> BitBoard<N, WORDS> {
    pub(crate) const TOTAL_CELLS: usize = N * N;

    const LAST_WORD_MASK: u64 = {
        let rem = Self::TOTAL_CELLS % 64;
        if rem == 0 {
            u64::MAX
        } else {
            (1u64 << rem) - 1
        }
    };

    const NOT_COL_FIRST: [u64; WORDS] = Self::make_not_col_mask(0);
    const NOT_COL_LAST: [u64; WORDS] = Self::make_not_col_mask(N - 1);

    const fn make_not_col_mask(col: usize) -> [u64; WORDS] {
        let mut mask = [u64::MAX; WORDS];
        mask[WORDS - 1] = Self::LAST_WORD_MASK;

        let mut row = 0;
        while row < N {
            let idx = row * N + col;
            mask[idx / 64] &= !(1u64 << (idx % 64));
            row += 1;
        }
        mask
    }

    pub const fn new() -> Self {
        const {
            assert!(N > 0 && N <= MAX_BOARD_SIZE, "Invalid board size");
            assert!(
                MAX_BOARD_SIZE < 64,
                "MAX_BOARD_SIZE must be < 64 for bit shifts"
            );
            assert!(
                WORDS == Self::TOTAL_CELLS.div_ceil(64),
                "Incorrect count of u64 words for N*N"
            );
        }

        Self {
            stones: [[0u64; WORDS]; 2],
            hash: 0,
        }
    }

    #[inline]
    pub(crate) const fn board_hash(&self) -> ZobristHash {
        self.hash
    }

    #[inline]
    pub(crate) const fn coords_to_idx(row: usize, col: usize) -> Option<u16> {
        if row < N && col < N {
            Some((row * N + col) as u16)
        } else {
            None
        }
    }

    #[inline]
    pub(crate) fn stone_at_idx(&self, idx: u16) -> Option<Stone> {
        let idx = idx as usize;
        if idx >= Self::TOTAL_CELLS {
            return None;
        }
        let word = idx / 64;
        let bit = 1u64 << (idx % 64);

        if (self.stones[Stone::Black as usize][word] & bit) != 0 {
            Some(Stone::Black)
        } else if (self.stones[Stone::White as usize][word] & bit) != 0 {
            Some(Stone::White)
        } else {
            None
        }
    }

    #[inline]
    pub(crate) fn stone_at_xy(&self, row: usize, col: usize) -> Option<Stone> {
        Self::coords_to_idx(row, col).and_then(|idx| self.stone_at_idx(idx))
    }

    pub fn place_stone(&self, idx: u16, color: Stone) -> Result<(Self, u32), MoveError> {
        let idx = idx as usize;
        if idx >= Self::TOTAL_CELLS {
            return Err(MoveError::OutOfBounds);
        }

        let word = idx / 64;
        let bit = 1u64 << (idx % 64);
        if (self.stones[0][word] | self.stones[1][word]) & bit != 0 {
            return Err(MoveError::Occupied);
        }

        let own = color as usize;
        let opp_color = !color;
        let opp = opp_color as usize;

        let mut next = *self;
        next.stones[own][word] |= bit;
        next.hash ^= zobrist::stone_hash(color, idx);

        let mut placed = [0u64; WORDS];
        placed[word] = bit;

        let nb = Self::neighbours(placed);
        let mut enemy_seeds = [0u64; WORDS];
        for i in 0..WORDS {
            enemy_seeds[i] = nb[i] & next.stones[opp][i];
        }

        let mut captured = 0u32;

        while let Some(seed) = Self::pop_lsb(&mut enemy_seeds) {
            let enemy_group = Self::cluster(seed, next.stones[opp]);

            for i in 0..WORDS {
                enemy_seeds[i] &= !enemy_group[i];
            }

            if !next.has_liberties(enemy_group) {
                for i in 0..WORDS {
                    let mut rem_bits = enemy_group[i];
                    while rem_bits != 0 {
                        let tz = rem_bits.trailing_zeros() as usize;
                        next.hash ^= zobrist::stone_hash(opp_color, i * 64 + tz);
                        rem_bits &= rem_bits - 1;
                        captured += 1;
                    }
                    next.stones[opp][i] &= !enemy_group[i];
                }
            }
        }

        let my_group = Self::cluster(placed, next.stones[own]);
        if !next.has_liberties(my_group) {
            return Err(MoveError::Suicide);
        }

        Ok((next, captured))
    }

    fn neighbours(x: [u64; WORDS]) -> [u64; WORDS] {
        let mut east = [0u64; WORDS];
        let mut west = [0u64; WORDS];
        let mut south = [0u64; WORDS];
        let mut north = [0u64; WORDS];

        let shift = 64 - N;
        let mut i = 0;
        while i < WORDS {
            let e_masked = x[i] & Self::NOT_COL_LAST[i];
            east[i] = e_masked << 1;
            if i > 0 {
                let prev = x[i - 1] & Self::NOT_COL_LAST[i - 1];
                east[i] |= prev >> 63;
            }

            let w_masked = x[i] & Self::NOT_COL_FIRST[i];
            west[i] = w_masked >> 1;
            if i + 1 < WORDS {
                let next_word = x[i + 1] & Self::NOT_COL_FIRST[i + 1];
                west[i] |= next_word << 63;
            }

            south[i] = x[i] << N;
            if i > 0 {
                south[i] |= x[i - 1] >> shift;
            }

            north[i] = x[i] >> N;
            if i + 1 < WORDS {
                north[i] |= x[i + 1] << shift;
            }

            i += 1;
        }

        south[WORDS - 1] &= Self::LAST_WORD_MASK;

        let mut nb = [0u64; WORDS];
        let mut j = 0;
        while j < WORDS {
            nb[j] = east[j] | west[j] | north[j] | south[j];
            j += 1;
        }
        nb
    }

    fn cluster(seed: [u64; WORDS], stones: [u64; WORDS]) -> [u64; WORDS] {
        let mut group = seed;

        loop {
            let nb = Self::neighbours(group);
            let mut changed = false;
            let mut next = [0u64; WORDS];

            for i in 0..WORDS {
                next[i] = group[i] | (nb[i] & stones[i]);
                if next[i] != group[i] {
                    changed = true;
                }
            }

            if !changed {
                break;
            }
            group = next;
        }
        group
    }

    fn has_liberties(&self, group: [u64; WORDS]) -> bool {
        let nb = Self::neighbours(group);
        for i in 0..WORDS {
            let mut empty = !(self.stones[0][i] | self.stones[1][i]);
            if i == WORDS - 1 {
                empty &= Self::LAST_WORD_MASK;
            }
            if (nb[i] & empty) != 0 {
                return true;
            }
        }
        false
    }

    fn pop_lsb(mask: &mut [u64; WORDS]) -> Option<[u64; WORDS]> {
        for i in 0..WORDS {
            if mask[i] != 0 {
                let lsb = mask[i] & mask[i].wrapping_neg();
                mask[i] ^= lsb;
                let mut single = [0u64; WORDS];
                single[i] = lsb;
                return Some(single);
            }
        }
        None
    }
}
