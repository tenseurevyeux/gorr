use crate::{app::App, messages::Message};
use iced::widget::{Column, button, container, text};
use iced::{Alignment, Element, Length};

impl App {
    pub(crate) fn main_menu_view(&self) -> Element<'_, Message> {
        let content = Column::new()
            .spacing(16)
            .align_x(Alignment::Center)
            .push(text("Go").size(42))
            .push(button("Host game").on_press(Message::Host))
            .push(button("Connect to game").on_press(Message::Connect))
            .push(button("Quit").on_press(Message::Quit));

        container(content).center(Length::Fill).into()
    }
}
