use crate::{app::App, messages::Message};
use iced::widget::{Column, Row, button, container, text};
use iced::{Alignment, Element, Length};

impl App {
    pub(crate) fn host_view(&self) -> Element<'_, Message> {
        let mut content = Column::new()
            .spacing(16)
            .align_x(Alignment::Center)
            .push(text("Hosting game").size(32));

        if let Some(host) = &self.hosted_transport {
            let row = Row::new()
                .spacing(6)
                .push(text(&host.ticket))
                .push(button("Copy").on_press(Message::CopyHostTicket));
            content = content
                .push(text("Share this endpoint ticket with your opponent:"))
                .push(row);
        } else {
            content = content.push(text("Starting Iroh transport..."));
        }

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
