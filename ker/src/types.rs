use std::{fmt::Display, fmt::Formatter, ops::Not};

use serde::{Deserialize, Serialize};

pub type StateHash = [u8; 32];

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[repr(u8)]
pub enum BoardSize {
    Nine = 9,
    Thirteen = 13,
    Nineteen = 19,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidBoardSize(u8);

impl Display for InvalidBoardSize {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "unsupported board size: {}", self.0)
    }
}

impl TryFrom<u8> for BoardSize {
    type Error = InvalidBoardSize;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            9 => Ok(BoardSize::Nine),
            13 => Ok(BoardSize::Thirteen),
            19 => Ok(BoardSize::Nineteen),
            _ => Err(InvalidBoardSize(value)),
        }
    }
}

pub const MAX_BOARD_SIZE: usize = 19;
pub const MAX_CELLS: usize = MAX_BOARD_SIZE * MAX_BOARD_SIZE;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Move {
    Place(u16),
    Pass,
    Resign,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamePhase {
    InProgress,
    Resigned { by: Stone },
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveError {
    Occupied,
    OutOfBounds,
    Suicide,
    SuperKo,
    GameAlreadyOver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Stone {
    Black = 0,
    White = 1,
}

impl Stone {
    #[inline]
    pub const fn from_seq(seq: u32) -> Self {
        if seq & 1 == 0 {
            Stone::Black
        } else {
            Stone::White
        }
    }

    #[inline]
    pub const fn opposite(self) -> Self {
        match self {
            Stone::Black => Stone::White,
            Stone::White => Stone::Black,
        }
    }
}

impl Not for Stone {
    type Output = Self;

    #[inline]
    fn not(self) -> Self::Output {
        self.opposite()
    }
}
