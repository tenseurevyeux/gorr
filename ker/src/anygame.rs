use crate::{BoardSize, GamePhase, Move, MoveError, StateHash, Stone, board::BitBoard, game::Game};

#[derive(Clone)]
pub enum AnyGame {
    Board9(Game<9, 2>),
    Board13(Game<13, 3>),
    Board19(Game<19, 6>),
}

impl AnyGame {
    pub fn new(board_size: BoardSize) -> Self {
        match board_size {
            BoardSize::Nine => AnyGame::Board9(Game::new()),
            BoardSize::Thirteen => AnyGame::Board13(Game::new()),
            BoardSize::Nineteen => AnyGame::Board19(Game::new()),
        }
    }

    pub fn stone_at(&self, row: usize, col: usize) -> Option<Stone> {
        match self {
            Self::Board9(game) => game.stone_at(row, col),
            Self::Board13(game) => game.stone_at(row, col),
            Self::Board19(game) => game.stone_at(row, col),
        }
    }

    pub fn play(&mut self, row: usize, col: usize) -> Result<(), MoveError> {
        match self {
            Self::Board9(game) => game.play(row, col),
            Self::Board13(game) => game.play(row, col),
            Self::Board19(game) => game.play(row, col),
        }
    }

    pub fn apply_move(&mut self, mv: Move) -> Result<(), MoveError> {
        match self {
            Self::Board9(game) => game.apply_move(mv),
            Self::Board13(game) => game.apply_move(mv),
            Self::Board19(game) => game.apply_move(mv),
        }
    }

    pub fn pass(&mut self) -> Result<(), MoveError> {
        match self {
            Self::Board9(game) => game.pass(),
            Self::Board13(game) => game.pass(),
            Self::Board19(game) => game.pass(),
        }
    }

    pub fn resign(&mut self) -> Result<(), MoveError> {
        match self {
            Self::Board9(game) => game.resign(),
            Self::Board13(game) => game.resign(),
            Self::Board19(game) => game.resign(),
        }
    }

    pub fn to_move(&self) -> Stone {
        match self {
            Self::Board9(game) => game.to_move(),
            Self::Board13(game) => game.to_move(),
            Self::Board19(game) => game.to_move(),
        }
    }

    pub fn phase(&self) -> GamePhase {
        match self {
            Self::Board9(game) => game.phase(),
            Self::Board13(game) => game.phase(),
            Self::Board19(game) => game.phase(),
        }
    }

    pub fn state_hash(&self) -> StateHash {
        match self {
            Self::Board9(game) => game.state_hash(),
            Self::Board13(game) => game.state_hash(),
            Self::Board19(game) => game.state_hash(),
        }
    }

    pub fn coord_to_idx(&self, row: usize, col: usize) -> Result<u16, MoveError> {
        let idx = match self {
            Self::Board9(_) => BitBoard::<9, 2>::coords_to_idx(row, col),
            Self::Board13(_) => BitBoard::<13, 3>::coords_to_idx(row, col),
            Self::Board19(_) => BitBoard::<19, 6>::coords_to_idx(row, col),
        };

        idx.ok_or(MoveError::OutOfBounds)
    }
}
