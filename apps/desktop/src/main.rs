#![allow(dead_code)]

mod app;
mod core;
mod theme;

use app::App;

pub fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .theme(App::theme)
        .subscription(App::subscription)
        .run()
}
