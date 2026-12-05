use iroh::{SecretKey, SignatureError};
use ker::{AnyGame, GamePhase, Move, MoveError, Stone};
use thiserror::Error;

use crate::protocol::{Block, ChainHash, GameConfig};

#[derive(Debug, Error)]
pub enum SessionError {
    #[error("it is not the local player's turn")]
    NotYourTurn,

    #[error("invalid block sequence: expected {expected}, got {got}")]
    BadSequence { expected: u64, got: u64 },

    #[error("block does not link to the chain head")]
    BrokenChainLink,

    #[error("block signature is invalid")]
    InvalidSignature(#[from] SignatureError),

    #[error("illegal move: {0:?}")]
    IllegalMove(MoveError),

    #[error("block state hash does not match the local game state")]
    StateHashMismatch,

    #[error("local endpoint is not participant in this game")]
    NotParticipant,

    #[error("game is already over")]
    GameAlreadyOver,
}

impl From<MoveError> for SessionError {
    fn from(error: MoveError) -> Self {
        Self::IllegalMove(error)
    }
}

pub struct NetGameSession {
    config: GameConfig,
    local_sk: SecretKey,
    local_player: Stone,
    game: AnyGame,
    chain: Vec<Block>,
}

impl NetGameSession {
    pub fn new(config: GameConfig, local_sk: SecretKey) -> Result<Self, SessionError> {
        let local_ep = local_sk.public();
        let local_player = config
            .player_for(local_ep)
            .ok_or(SessionError::NotParticipant)?;

        Ok(Self {
            game: AnyGame::new(config.board_size),
            config,
            local_sk,
            local_player,
            chain: Vec::new(),
        })
    }

    pub fn config(&self) -> &GameConfig {
        &self.config
    }

    pub fn local_player(&self) -> Stone {
        self.local_player
    }

    pub fn head_seq(&self) -> u64 {
        self.chain.len() as u64
    }

    pub fn head_hash(&self) -> ChainHash {
        match self.chain.last() {
            Some(block) => block.chain_hash(self.config.game_id),
            None => Block::genesis_hash(&self.config),
        }
    }

    pub fn is_local_turn(&self) -> bool {
        self.game.to_move() == self.local_player
    }

    fn apply_local_move(&mut self, mv: Move) -> Result<Block, SessionError> {
        if self.game.phase() != GamePhase::InProgress {
            return Err(SessionError::GameAlreadyOver);
        }

        if !self.is_local_turn() {
            return Err(SessionError::NotYourTurn);
        }

        let prev_hash = self.head_hash();
        let seq = self.head_seq();

        self.game.apply_move(mv)?;

        let block = Block::sign(
            self.config.game_id,
            prev_hash,
            seq,
            mv,
            self.game.state_hash(),
            &self.local_sk,
        );

        self.chain.push(block.clone());

        Ok(block)
    }

    pub fn play(&mut self, row: usize, col: usize) -> Result<Block, SessionError> {
        let idx = self.game.coord_to_idx(row, col)?;
        self.apply_local_move(Move::Place(idx))
    }

    pub fn pass(&mut self) -> Result<Block, SessionError> {
        self.apply_local_move(Move::Pass)
    }

    pub fn resign(&mut self) -> Result<Block, SessionError> {
        self.apply_local_move(Move::Resign)
    }

    pub fn apply_remote_move(&mut self, block: Block) -> Result<(), SessionError> {
        if self.game.phase() != GamePhase::InProgress {
            return Err(SessionError::GameAlreadyOver);
        }

        let expected_seq = self.head_seq();

        if block.seq != expected_seq {
            return Err(SessionError::BadSequence {
                expected: expected_seq,
                got: block.seq,
            });
        }

        if block.prev_hash != self.head_hash() {
            return Err(SessionError::BrokenChainLink);
        }

        let expected_player = Stone::from_seq((block.seq & 1) as u32);

        if expected_player == self.local_player {
            return Err(SessionError::NotYourTurn);
        }

        if self.game.to_move() != expected_player {
            return Err(SessionError::NotYourTurn);
        }

        let expected_signer = self.config().endpoint_for(expected_player);
        block.verify(self.config.game_id, expected_signer)?;

        let mut game_snapshot = self.game.clone();
        game_snapshot.apply_move(block.mv)?;

        if game_snapshot.state_hash() != block.state_hash {
            return Err(SessionError::StateHashMismatch);
        }

        self.game = game_snapshot;
        self.chain.push(block);
        Ok(())
    }

    pub fn game(&self) -> &AnyGame {
        &self.game
    }

    pub(crate) fn blocks_from(&self, next_seq: u64) -> Option<&[Block]> {
        let start = usize::try_from(next_seq).ok()?;
        self.chain.get(start..)
    }

    pub(crate) fn hash_before(&self, next_seq: u64) -> Option<ChainHash> {
        let next_seq = usize::try_from(next_seq).ok()?;

        if next_seq == 0 {
            return Some(Block::genesis_hash(&self.config));
        }

        self.chain
            .get(next_seq - 1)
            .map(|block| block.chain_hash(self.config.game_id))
    }
}
