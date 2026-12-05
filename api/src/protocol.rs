use crate::session::SessionError;
use blake3::Hasher;
use iroh::{EndpointId, SecretKey, Signature};
use ker::{BoardSize, Move, StateHash, Stone};
use serde::{Deserialize, Serialize};

pub const GO_ALPN: &[u8] = b"/go-rust-p2p/1";

pub type ChainHash = [u8; 32];
pub type GameId = [u8; 32];

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GameConfig {
    pub game_id: GameId,
    pub board_size: BoardSize,
    pub black_player: EndpointId,
    pub white_player: EndpointId,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Block {
    pub prev_hash: ChainHash,
    pub seq: u64,
    pub mv: Move,
    pub state_hash: StateHash,
    pub sign: Signature,
}

#[derive(Serialize, Deserialize)]
pub(crate) enum NetMessage {
    Hello {
        config: GameConfig,
        head_seq: u64,
        head_hash: ChainHash,
    },
    SyncRequest {
        next_seq: u64,
        expected_prev_hash: ChainHash,
    },
    SyncBatch(Vec<Block>),
    Append(Block),
}

impl GameConfig {
    pub fn player_for(&self, ep: EndpointId) -> Option<Stone> {
        if ep == self.black_player {
            return Some(Stone::Black);
        } else if ep == self.white_player {
            return Some(Stone::White);
        }
        None
    }

    pub fn endpoint_for(&self, player: Stone) -> EndpointId {
        match player {
            Stone::Black => self.black_player,
            Stone::White => self.white_player,
        }
    }
}

impl Block {
    pub(crate) fn signing_bytes_for(
        game_id: GameId,
        prev_hash: ChainHash,
        seq: u64,
        mv: Move,
        state_hash: StateHash,
    ) -> Vec<u8> {
        let mut bytes = Vec::new();

        bytes.extend_from_slice(&game_id);
        bytes.extend_from_slice(&prev_hash);
        bytes.extend_from_slice(&seq.to_be_bytes());

        match mv {
            Move::Place(idx) => {
                bytes.push(0);
                bytes.extend_from_slice(&idx.to_be_bytes());
            }
            Move::Pass => bytes.push(1),
            Move::Resign => bytes.push(2),
        }
        bytes.extend_from_slice(&state_hash);

        bytes
    }

    pub(crate) fn sign(
        game_id: GameId,
        prev_hash: ChainHash,
        seq: u64,
        mv: Move,
        state_hash: StateHash,
        local_key: &SecretKey,
    ) -> Self {
        let signing_bytes = Self::signing_bytes_for(game_id, prev_hash, seq, mv, state_hash);

        let sign = local_key.sign(&signing_bytes);

        Self {
            prev_hash,
            seq,
            mv,
            state_hash,
            sign,
        }
    }

    pub(crate) fn verify(&self, game_id: GameId, signer: EndpointId) -> Result<(), SessionError> {
        let bytes =
            Self::signing_bytes_for(game_id, self.prev_hash, self.seq, self.mv, self.state_hash);

        signer.verify(&bytes, &self.sign)?;

        Ok(())
    }

    pub(crate) fn genesis_hash(config: &GameConfig) -> ChainHash {
        let mut hasher = Hasher::new();

        hasher.update(&config.game_id);
        hasher.update(&[config.board_size as u8]);
        hasher.update(config.black_player.as_bytes());
        hasher.update(config.white_player.as_bytes());

        *hasher.finalize().as_bytes()
    }

    pub(crate) fn chain_hash(&self, game_id: GameId) -> ChainHash {
        let mut hasher = Hasher::new();

        let signing_bytes =
            Self::signing_bytes_for(game_id, self.prev_hash, self.seq, self.mv, self.state_hash);

        hasher.update(&signing_bytes);
        hasher.update(&self.sign.to_bytes());

        *hasher.finalize().as_bytes()
    }
}
