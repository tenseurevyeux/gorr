#![windows_subsystem = "windows"]
mod app;
mod messages;
mod network;
mod screen;

use app::App;

const BOARD_SIZE: usize = 13;


fn main() -> iced::Result {
    iced::application(App::default, App::update, App::view)
        .title("Go")
        .run()
}
