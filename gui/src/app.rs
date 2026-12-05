use api::{Block, NetGameSession};
use tokio::sync::mpsc;

use crate::network::{HostedTransport, NetworkShutdown};

pub(crate) enum Screen {
    MainMenu,
    Host,
    Connect,
    Game,
}

pub struct App {
    pub(crate) screen: Screen,
    pub(crate) session: Option<NetGameSession>,
    pub(crate) hosted_transport: Option<HostedTransport>,
    pub(crate) outbound_blocks: Option<mpsc::UnboundedSender<Block>>,
    pub(crate) network_shutdown: Option<NetworkShutdown>,
    pub(crate) connect_ticket: String,
    pub(crate) network_status: Option<String>,
    pub(crate) network_task_id: u64,
    pub(crate) last_error: Option<String>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            screen: Screen::MainMenu,
            session: None,
            hosted_transport: None,
            outbound_blocks: None,
            network_shutdown: None,
            connect_ticket: String::new(),
            network_status: None,
            network_task_id: 0,
            last_error: None,
        }
    }
}
