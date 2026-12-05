use crate::{
    board::BitBoard,
    types::{GamePhase, Move, MoveError, StateHash, Stone},
    zobrist::ZobristHash,
};
use blake3::Hasher;

#[derive(Clone, Copy)]
struct GameState<const N: usize, const WORDS: usize> {
    pub board: BitBoard<N, WORDS>,
    pub captures: [u32; 2],
    pub to_move: Stone,
    pub consecutive_passes: u8,
    pub status: GamePhase,
}

#[derive(Clone)]
pub struct Game<const N: usize, const WORDS: usize> {
    state: GameState<N, WORDS>,
    history: Vec<GameState<N, WORDS>>,
    seen_hash: Vec<ZobristHash>,
    moves: Vec<Move>,
}

impl<const N: usize, const WORDS: usize> Default for Game<N, WORDS> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize, const WORDS: usize> Game<N, WORDS> {
    pub(crate) fn new() -> Self {
        let board = BitBoard::new();
        let initial_hash = board.board_hash();

        Self {
            state: GameState {
                board,
                captures: [0, 0],
                to_move: Stone::Black,
                consecutive_passes: 0,
                status: GamePhase::InProgress,
            },
            history: Vec::with_capacity(300),
            seen_hash: vec![initial_hash],
            moves: Vec::with_capacity(300),
        }
    }

    pub(crate) fn apply_move(&mut self, mv: Move) -> Result<(), MoveError> {
        if self.state.status != GamePhase::InProgress {
            return Err(MoveError::GameAlreadyOver);
        }

        let snapshot = self.state;

        match mv {
            Move::Place(idx) => {
                let (board, captured) = self.state.board.place_stone(idx, self.state.to_move)?;
                let next_hash = board.board_hash();

                if self.seen_hash.contains(&next_hash) {
                    return Err(MoveError::SuperKo);
                }

                self.state.board = board;
                self.state.captures[self.state.to_move as usize] += captured;
                self.state.consecutive_passes = 0;
                self.state.to_move = !self.state.to_move;
                self.seen_hash.push(next_hash);
            }
            Move::Pass => {
                self.state.consecutive_passes += 1;
                self.state.to_move = !self.state.to_move;

                if self.state.consecutive_passes >= 2 {
                    self.state.status = GamePhase::Finished;
                }
            }
            Move::Resign => {
                self.state.status = GamePhase::Resigned {
                    by: self.state.to_move,
                };
            }
        }

        self.history.push(snapshot);
        self.moves.push(mv);
        Ok(())
    }

    pub(crate) fn play(&mut self, row: usize, col: usize) -> Result<(), MoveError> {
        let idx = BitBoard::<N, WORDS>::coords_to_idx(row, col).ok_or(MoveError::OutOfBounds)?;
        self.apply_move(Move::Place(idx))
    }

    pub(crate) fn pass(&mut self) -> Result<(), MoveError> {
        self.apply_move(Move::Pass)
    }

    pub(crate) fn resign(&mut self) -> Result<(), MoveError> {
        self.apply_move(Move::Resign)
    }

    pub(crate) fn state_hash(&self) -> StateHash {
        let mut hasher = Hasher::new();

        hasher.update(&(N as u16).to_be_bytes());
        for row in 0..N {
            for col in 0..N {
                let stone = self.state.board.stone_at_xy(row, col);

                let val = match stone {
                    None => 0u8,
                    Some(Stone::Black) => 1,
                    Some(Stone::White) => 2,
                };
                hasher.update(&[val]);
            }
        }

        hasher.update(&self.state.captures[Stone::Black as usize].to_be_bytes());
        hasher.update(&self.state.captures[Stone::White as usize].to_be_bytes());

        hasher.update(&[self.state.to_move as u8]);
        hasher.update(&[self.state.consecutive_passes]);

        match self.state.status {
            GamePhase::Finished => hasher.update(&[1]),
            GamePhase::InProgress => hasher.update(&[0]),
            GamePhase::Resigned { by } => hasher.update(&[2, by as u8]),
        };

        hasher.update(&(self.seen_hash.len() as u64).to_be_bytes());
        for pos_hash in &self.seen_hash {
            hasher.update(&pos_hash.to_be_bytes());
        }

        *hasher.finalize().as_bytes()
    }

    pub(crate) fn stone_at(&self, row: usize, col: usize) -> Option<Stone> {
        self.state.board.stone_at_xy(row, col)
    }

    pub(crate) const fn to_move(&self) -> Stone {
        self.state.to_move
    }

    pub(crate) const fn phase(&self) -> GamePhase {
        self.state.status
    }
}
