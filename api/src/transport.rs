use anyhow::{Context, Result, bail, ensure};
use iroh::{
    Endpoint, EndpointId, SecretKey,
    endpoint::{Connection, presets},
};
use iroh_tickets::endpoint::EndpointTicket;
use ker::BoardSize;

use crate::{
    protocol::{Block, ChainHash, GO_ALPN, GameConfig, GameId, NetMessage},
    session::NetGameSession,
};

const MAX_MESSAGE_BYTES: usize = 1024 * 1024;

pub struct GameTransport {
    endpoint: Endpoint,
}

impl GameTransport {
    pub async fn bind(local_key: SecretKey) -> Result<Self> {
        let endpoint = Endpoint::builder(presets::N0)
            .secret_key(local_key)
            .alpns(vec![GO_ALPN.to_vec()])
            .bind()
            .await?;

        Ok(Self { endpoint })
    }

    pub fn endpoint_id(&self) -> EndpointId {
        self.endpoint.id()
    }

    pub fn ticket(&self) -> EndpointTicket {
        EndpointTicket::new(self.endpoint.addr())
    }

    pub async fn connect(&self, ticket: EndpointTicket) -> Result<Connection> {
        Ok(self.endpoint.connect(ticket, GO_ALPN).await?)
    }

    pub async fn accept(&self) -> Result<Connection> {
        let incoming = self
            .endpoint
            .accept()
            .await
            .context("Iroh endpoint was closed")?;

        Ok(incoming.await?)
    }

    pub async fn host_game(
        &self,
        local_key: SecretKey,
        board_size: BoardSize,
    ) -> Result<(Connection, NetGameSession)> {
        let connection = self.accept().await?;

        let config = GameConfig {
            game_id: new_game_id(),
            board_size,
            black_player: self.endpoint_id(),
            white_player: connection.remote_id(),
        };

        let mut session = NetGameSession::new(config, local_key)?;
        self.send_hello(&connection, &session).await?;
        self.receive_and_validate_hello(&connection, &mut session)
            .await?;

        Ok((connection, session))
    }

    pub async fn join_game(
        &self,
        local_key: SecretKey,
        ticket: EndpointTicket,
    ) -> Result<(Connection, NetGameSession)> {
        let connection = self.connect(ticket).await?;
        let message = self.receive_message(&connection).await?;

        let NetMessage::Hello {
            config,
            head_seq,
            head_hash,
        } = message
        else {
            bail!("expected Hello from game host");
        };

        ensure!(
            connection.remote_id() == config.black_player,
            "the connected host does not match the Black player in GameConfig"
        );
        ensure!(
            local_key.public() == config.white_player,
            "the local key is not the White player in GameConfig"
        );

        let mut session = NetGameSession::new(config, local_key)?;
        self.send_hello(&connection, &session).await?;
        self.synchronize(&connection, &mut session, head_seq, head_hash)
            .await?;

        Ok((connection, session))
    }

    pub async fn establish(
        &self,
        connection: &Connection,
        session: &mut NetGameSession,
    ) -> Result<()> {
        self.verify_remote_participant(connection, session)?;
        self.send_hello(connection, session).await?;
        self.receive_and_validate_hello(connection, session).await
    }

    pub async fn send_block(&self, connection: &Connection, block: Block) -> Result<()> {
        self.send_message(connection, &NetMessage::Append(block))
            .await
    }

    pub async fn receive_block(&self, connection: &Connection) -> Result<Block> {
        match self.receive_message(connection).await? {
            NetMessage::Append(block) => Ok(block),
            NetMessage::Hello { .. } => bail!("received Hello after the game handshake"),
            NetMessage::SyncRequest { .. } => {
                bail!("received SyncRequest outside reconnection synchronization")
            }
            NetMessage::SyncBatch(_) => bail!("received unexpected SyncBatch"),
        }
    }

    pub async fn receive_and_handle(
        &self,
        connection: &Connection,
        session: &mut NetGameSession,
    ) -> Result<()> {
        let message = self.receive_message(connection).await?;
        self.handle_message(connection, session, message).await
    }

    fn verify_remote_participant(
        &self,
        connection: &Connection,
        session: &NetGameSession,
    ) -> Result<()> {
        let expected_remote = session
            .config()
            .endpoint_for(session.local_player().opposite());

        ensure!(
            connection.remote_id() == expected_remote,
            "Iroh connection is not from the configured opponent"
        );

        Ok(())
    }

    async fn send_hello(&self, connection: &Connection, session: &NetGameSession) -> Result<()> {
        self.send_message(
            connection,
            &NetMessage::Hello {
                config: *session.config(),
                head_seq: session.head_seq(),
                head_hash: session.head_hash(),
            },
        )
        .await
    }

    async fn receive_and_validate_hello(
        &self,
        connection: &Connection,
        session: &mut NetGameSession,
    ) -> Result<()> {
        let message = self.receive_message(connection).await?;

        let NetMessage::Hello {
            config,
            head_seq,
            head_hash,
        } = message
        else {
            bail!("expected Hello during game handshake");
        };

        ensure!(
            config == *session.config(),
            "remote peer uses a different game configuration"
        );

        self.synchronize(connection, session, head_seq, head_hash)
            .await
    }

    async fn synchronize(
        &self,
        connection: &Connection,
        session: &mut NetGameSession,
        remote_head_seq: u64,
        remote_head_hash: ChainHash,
    ) -> Result<()> {
        let local_head_seq = session.head_seq();
        let local_head_hash = session.head_hash();

        if local_head_seq == remote_head_seq {
            ensure!(
                local_head_hash == remote_head_hash,
                "local and remote chains conflict at sequence {local_head_seq}"
            );
            return Ok(());
        }

        if local_head_seq < remote_head_seq {
            self.send_message(
                connection,
                &NetMessage::SyncRequest {
                    next_seq: local_head_seq,
                    expected_prev_hash: local_head_hash,
                },
            )
            .await?;

            let message = self.receive_message(connection).await?;
            let NetMessage::SyncBatch(blocks) = message else {
                bail!("expected SyncBatch while synchronizing");
            };

            self.apply_sync_batch(session, blocks)?;

            ensure!(
                session.head_seq() == remote_head_seq,
                "sync ended at an unexpected sequence"
            );
            ensure!(
                session.head_hash() == remote_head_hash,
                "sync ended with a chain hash different from the remote head"
            );

            return Ok(());
        }

        let message = self.receive_message(connection).await?;
        let NetMessage::SyncRequest {
            next_seq,
            expected_prev_hash,
        } = message
        else {
            bail!("expected SyncRequest from peer that is behind");
        };

        self.send_sync_batch(connection, session, next_seq, expected_prev_hash)
            .await
    }

    async fn handle_message(
        &self,
        connection: &Connection,
        session: &mut NetGameSession,
        message: NetMessage,
    ) -> Result<()> {
        match message {
            NetMessage::Append(block) => session.apply_remote_move(block)?,
            NetMessage::SyncRequest {
                next_seq,
                expected_prev_hash,
            } => {
                self.send_sync_batch(connection, session, next_seq, expected_prev_hash)
                    .await?;
            }
            NetMessage::Hello { .. } => bail!("received Hello after the game handshake"),
            NetMessage::SyncBatch(_) => bail!("received unexpected SyncBatch"),
        }

        Ok(())
    }

    async fn send_sync_batch(
        &self,
        connection: &Connection,
        session: &NetGameSession,
        next_seq: u64,
        expected_prev_hash: ChainHash,
    ) -> Result<()> {
        let hash_before = session
            .hash_before(next_seq)
            .context("remote requested blocks outside the local chain")?;

        ensure!(
            hash_before == expected_prev_hash,
            "remote SyncRequest does not refer to the local chain"
        );

        let blocks = session
            .blocks_from(next_seq)
            .context("remote requested blocks outside the local chain")?;

        self.send_message(connection, &NetMessage::SyncBatch(blocks.to_vec()))
            .await
    }

    fn apply_sync_batch(&self, session: &mut NetGameSession, blocks: Vec<Block>) -> Result<()> {
        for block in blocks {
            session.apply_remote_move(block)?;
        }
        Ok(())
    }

    async fn send_message(&self, connection: &Connection, message: &NetMessage) -> Result<()> {
        let bytes = postcard::to_stdvec(message)?;
        ensure!(
            bytes.len() <= MAX_MESSAGE_BYTES,
            "encoded protocol message is too large"
        );

        let mut send = connection.open_uni().await?;
        send.write_all(&bytes).await?;
        send.finish()?;
        Ok(())
    }

    async fn receive_message(&self, connection: &Connection) -> Result<NetMessage> {
        let mut recv = connection.accept_uni().await?;
        let bytes = recv.read_to_end(MAX_MESSAGE_BYTES).await?;
        Ok(postcard::from_bytes(&bytes)?)
    }
}

fn new_game_id() -> GameId {
    *blake3::hash(&SecretKey::generate().to_bytes()).as_bytes()
}
