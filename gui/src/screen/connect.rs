use crate::{app::App, messages::Message};
use iced::widget::{Column, button, container, text, text_input};
use iced::{Alignment, Element, Length};

impl App {
    pub(crate) fn connect_view(&self) -> Element<'_, Message> {
        let connect = if self.connect_ticket.trim().is_empty() {
            button("Connect")
        } else {
            button("Connect").on_press(Message::ConnectRequested)
        };

        let mut content = Column::new()
            .spacing(16)
            .align_x(Alignment::Center)
            .push(text("Connect to game").size(32))
            .push(text("Paste the host's endpoint ticket:"))
            .push(
                text_input("Endpoint ticket", &self.connect_ticket)
                    .on_input(Message::ConnectTicketChanged)
                    .width(420),
            )
            .push(connect);

        if let Some(status) = &self.network_status {
            content = content.push(text(status));
        }
        if let Some(error) = &self.last_error {
            content = content.push(text(error));
        }

        content = content.push(button("Back").on_press(Message::BackToMenu));

        container(content).center(Length::Fill).into()
    }
}
