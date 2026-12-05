use std::sync::Arc;

use crate::{
    network::{ConnectedGame, HostedTransport, NetworkEvent},
    screen::Point,
};

#[derive(Debug, Clone)]
pub enum Message {
    Host,
    HostPrepared {
        task_id: u64,
        result: Result<HostedTransport, String>,
    },
    HostGameStarted {
        task_id: u64,
        result: Result<Arc<ConnectedGame>, String>,
    },
    Connect,
    ConnectTicketChanged(String),
    ConnectRequested,
    JoinGameStarted {
        task_id: u64,
        result: Result<Arc<ConnectedGame>, String>,
    },
    NetworkEvent {
        task_id: u64,
        event: NetworkEvent,
    },
    BackToMenu,
    CopyHostTicket,
    Quit,
    PlaceStone(Point),
    Pass,
    Resign,
}
