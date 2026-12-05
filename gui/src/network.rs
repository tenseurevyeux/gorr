use api::{Block, GameTransport, NetGameSession};
use iced::{futures::SinkExt, stream};
use iroh::{SecretKey, endpoint::Connection};
use iroh_tickets::endpoint::EndpointTicket;
use ker::BoardSize;
use std::{fmt, str::FromStr, sync::Arc};
use tokio::sync::{Mutex as AsyncMutex, mpsc, watch};

#[derive(Clone)]
pub(crate) struct HostedTransport {
    transport: Arc<GameTransport>,
    local_key: SecretKey,
    pub(crate) ticket: String,
}

impl fmt::Debug for HostedTransport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HostedTransport")
            .field("ticket", &self.ticket)
            .finish_non_exhaustive()
    }
}

pub(crate) type IncomingEvents = Arc<AsyncMutex<mpsc::UnboundedReceiver<NetworkEvent>>>;
pub(crate) type NetworkShutdown = watch::Sender<bool>;

pub(crate) struct ConnectedGame {
    pub(crate) session: NetGameSession,
    pub(crate) outbound_blocks: mpsc::UnboundedSender<Block>,
    pub(crate) incoming_events: IncomingEvents,
    pub(crate) shutdown: NetworkShutdown,
}

impl fmt::Debug for ConnectedGame {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ConnectedGame")
            .finish_non_exhaustive()
    }
}

pub(crate) enum NetworkEvent {
    Block(Block),
    Disconnected(String),
}

impl Clone for NetworkEvent {
    fn clone(&self) -> Self {
        match self {
            Self::Block(block) => Self::Block(*block),
            Self::Disconnected(error) => Self::Disconnected(error.clone()),
        }
    }
}

impl fmt::Debug for NetworkEvent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Block(_) => formatter.write_str("NetworkEvent::Block(..)"),
            Self::Disconnected(error) => formatter
                .debug_tuple("NetworkEvent::Disconnected")
                .field(error)
                .finish(),
        }
    }
}

pub(crate) async fn prepare_host() -> Result<HostedTransport, String> {
    let local_key = SecretKey::generate();
    let transport = Arc::new(
        GameTransport::bind(local_key.clone())
            .await
            .map_err(|error| format!("Could not start Iroh transport: {error}"))?,
    );
    let ticket = transport.ticket().to_string();

    Ok(HostedTransport {
        transport,
        local_key,
        ticket,
    })
}

pub(crate) async fn host_game(host: HostedTransport) -> Result<ConnectedGame, String> {
    let (connection, session) = host
        .transport
        .host_game(host.local_key, BoardSize::Thirteen)
        .await
        .map_err(|error| format!("Could not start hosted game: {error}"))?;

    Ok(start_workers(host.transport, connection, session))
}

pub(crate) async fn join_game(ticket: String) -> Result<ConnectedGame, String> {
    let ticket = EndpointTicket::from_str(ticket.trim())
        .map_err(|error| format!("Invalid endpoint ticket: {error}"))?;
    let local_key = SecretKey::generate();
    let transport = Arc::new(
        GameTransport::bind(local_key.clone())
            .await
            .map_err(|error| format!("Could not start Iroh transport: {error}"))?,
    );
    let (connection, session) = transport
        .join_game(local_key, ticket)
        .await
        .map_err(|error| format!("Could not join game: {error}"))?;

    Ok(start_workers(transport, connection, session))
}

pub(crate) fn incoming_events(
    incoming_events: IncomingEvents,
) -> impl iced::futures::Stream<Item = NetworkEvent> {
    stream::channel(100, async move |mut output| {
        let mut receiver = incoming_events.lock().await;

        while let Some(event) = receiver.recv().await {
            if output.send(event).await.is_err() {
                break;
            }
        }
    })
}

fn start_workers(
    transport: Arc<GameTransport>,
    connection: Connection,
    session: NetGameSession,
) -> ConnectedGame {
    let (outbound_blocks, mut outbound_receiver) = mpsc::unbounded_channel();
    let (incoming_sender, incoming_receiver) = mpsc::unbounded_channel();
    let (shutdown, _) = watch::channel(false);

    let outbound_transport = Arc::clone(&transport);
    let outbound_connection = connection.clone();
    let outbound_events = incoming_sender.clone();
    let mut outbound_shutdown = shutdown.subscribe();
    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = outbound_shutdown.changed() => break,
                Some(block) = outbound_receiver.recv() => {
                    if let Err(error) = outbound_transport.send_block(&outbound_connection, block).await {
                        let _ = outbound_events.send(NetworkEvent::Disconnected(format!(
                            "Could not send move: {error}"
                        )));
                        break;
                    }
                }
                else => break,
            }
        }
    });

    let mut incoming_shutdown = shutdown.subscribe();
    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = incoming_shutdown.changed() => break,
                result = transport.receive_block(&connection) => match result {
                    Ok(block) => {
                        if incoming_sender.send(NetworkEvent::Block(block)).is_err() {
                            break;
                        }
                    }
                    Err(error) => {
                        let _ = incoming_sender.send(NetworkEvent::Disconnected(format!(
                            "Connection closed: {error}"
                        )));
                        break;
                    }
                },
            }
        }
    });

    ConnectedGame {
        session,
        outbound_blocks,
        incoming_events: Arc::new(AsyncMutex::new(incoming_receiver)),
        shutdown,
    }
}
