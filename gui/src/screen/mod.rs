mod board;
mod connect;
mod host;
mod menu;

use std::sync::Arc;

use crate::{
    app::{App, Screen},
    messages::Message,
    network::{self, ConnectedGame, NetworkEvent},
};
use api::Block;
use iced::{Element, Task};
use ker::Stone;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub row: usize,
    pub col: usize,
}

impl App {
    fn clear_game_connection(&mut self) {
        if let Some(shutdown) = self.network_shutdown.take() {
            let _ = shutdown.send(true);
        }
        self.session = None;
        self.hosted_transport = None;
        self.outbound_blocks = None;
    }

    fn start_game(&mut self, game: Arc<ConnectedGame>) -> Task<Message> {
        let Ok(game) = Arc::try_unwrap(game) else {
            self.last_error = Some("Could not transfer multiplayer session to the GUI.".to_owned());
            return Task::none();
        };

        let ConnectedGame {
            session,
            outbound_blocks,
            incoming_events,
            shutdown,
        } = game;
        let player = match session.local_player() {
            Stone::Black => "Black",
            Stone::White => "White",
        };
        let task_id = self.network_task_id;

        self.clear_game_connection();
        self.session = Some(session);
        self.outbound_blocks = Some(outbound_blocks);
        self.network_shutdown = Some(shutdown);
        self.connect_ticket.clear();
        self.network_status = Some(format!("Connected as {player}."));
        self.last_error = None;
        self.screen = Screen::Game;

        Task::run(network::incoming_events(incoming_events), move |event| {
            Message::NetworkEvent { task_id, event }
        })
    }

    fn reset_network_ui(&mut self) {
        self.network_task_id = self.network_task_id.wrapping_add(1);
        self.clear_game_connection();
        self.connect_ticket.clear();
        self.network_status = None;
        self.last_error = None;
    }

    fn send_local_block(&mut self, block: Block) {
        let Some(outbound_blocks) = &self.outbound_blocks else {
            self.last_error = Some("The multiplayer connection is no longer active.".to_owned());
            return;
        };

        if outbound_blocks.send(block).is_err() {
            self.outbound_blocks = None;
            self.last_error = Some("Could not queue move for the network worker.".to_owned());
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Host => {
                self.reset_network_ui();
                self.screen = Screen::Host;
                self.network_status = Some("Binding Iroh endpoint...".to_owned());
                let task_id = self.network_task_id;
                return Task::perform(network::prepare_host(), move |result| {
                    Message::HostPrepared { task_id, result }
                });
            }
            Message::HostPrepared { task_id, result } => {
                if task_id != self.network_task_id {
                    return Task::none();
                }

                match result {
                    Ok(host) => {
                        self.network_status = Some(
                            "Endpoint ready. Share the ticket; waiting for an opponent..."
                                .to_owned(),
                        );
                        self.hosted_transport = Some(host.clone());
                        return Task::perform(network::host_game(host), move |result| {
                            Message::HostGameStarted {
                                task_id,
                                result: result.map(Arc::new),
                            }
                        });
                    }
                    Err(error) => {
                        self.network_status = None;
                        self.last_error = Some(error);
                    }
                }
            }
            Message::HostGameStarted { task_id, result } => {
                if task_id != self.network_task_id {
                    return Task::none();
                }

                match result {
                    Ok(game) => return self.start_game(game),
                    Err(error) => {
                        self.hosted_transport = None;
                        self.network_status = None;
                        self.last_error = Some(error);
                    }
                }
            }
            Message::Connect => {
                self.reset_network_ui();
                self.screen = Screen::Connect;
            }
            Message::ConnectTicketChanged(ticket) => {
                self.network_task_id = self.network_task_id.wrapping_add(1);
                self.connect_ticket = ticket;
                self.network_status = None;
                self.last_error = None;
            }
            Message::ConnectRequested => {
                self.last_error = None;
                self.network_status = Some("Connecting to host...".to_owned());
                self.network_task_id = self.network_task_id.wrapping_add(1);
                let task_id = self.network_task_id;
                return Task::perform(
                    network::join_game(self.connect_ticket.clone()),
                    move |result| Message::JoinGameStarted {
                        task_id,
                        result: result.map(Arc::new),
                    },
                );
            }
            Message::JoinGameStarted { task_id, result } => {
                if task_id != self.network_task_id {
                    return Task::none();
                }

                match result {
                    Ok(game) => return self.start_game(game),
                    Err(error) => {
                        self.network_status = None;
                        self.last_error = Some(error);
                    }
                }
            }
            Message::NetworkEvent { task_id, event } => {
                if task_id != self.network_task_id {
                    return Task::none();
                }

                match event {
                    NetworkEvent::Block(block) => {
                        self.last_error = self
                            .session
                            .as_mut()
                            .and_then(|session| session.apply_remote_move(block).err())
                            .map(|error| format!("Could not apply opponent move: {error}"));
                    }
                    NetworkEvent::Disconnected(error) => {
                        if let Some(shutdown) = self.network_shutdown.take() {
                            let _ = shutdown.send(true);
                        }
                        self.outbound_blocks = None;
                        self.network_status = None;
                        self.last_error = Some(error);
                    }
                }
            }
            Message::BackToMenu => {
                self.reset_network_ui();
                self.screen = Screen::MainMenu;
            }
            Message::CopyHostTicket => {
                let Some(host) = &self.hosted_transport else {
                    return Task::none();
                };

                self.network_status = Some("Endpoint ticket copied to clipboard".to_owned());

                return iced::clipboard::write(host.ticket.clone());
            }
            Message::Quit => return iced::exit(),
            Message::PlaceStone(point) => {
                if self.outbound_blocks.is_none() {
                    self.last_error =
                        Some("The multiplayer connection is no longer active.".to_owned());
                } else if let Some(session) = self.session.as_mut() {
                    match session.play(point.row, point.col) {
                        Ok(block) => self.send_local_block(block),
                        Err(error) => self.last_error = Some(error.to_string()),
                    }
                }
            }
            Message::Pass => {
                if self.outbound_blocks.is_none() {
                    self.last_error =
                        Some("The multiplayer connection is no longer active.".to_owned());
                } else if let Some(session) = self.session.as_mut() {
                    match session.pass() {
                        Ok(block) => self.send_local_block(block),
                        Err(error) => self.last_error = Some(error.to_string()),
                    }
                }
            }
            Message::Resign => {
                if self.outbound_blocks.is_none() {
                    self.last_error =
                        Some("The multiplayer connection is no longer active.".to_owned());
                } else if let Some(session) = self.session.as_mut() {
                    match session.resign() {
                        Ok(block) => self.send_local_block(block),
                        Err(error) => self.last_error = Some(error.to_string()),
                    }
                }
            }
        }

        Task::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        match self.screen {
            Screen::MainMenu => self.main_menu_view(),
            Screen::Host => self.host_view(),
            Screen::Connect => self.connect_view(),
            Screen::Game => self.game_view(),
        }
    }
}
