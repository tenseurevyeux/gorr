use crate::BOARD_SIZE;
use crate::app::App;
use crate::messages::Message;
use crate::screen::Point;
use iced::widget::{Column, Row, button, container, mouse_area, responsive, stack, text};
use iced::{Border, Color, Element, Length, Size, mouse};
use ker::Stone;

impl App {
    pub(crate) fn game_view(&self) -> Element<'_, Message> {
        let Some(session) = self.session.as_ref() else {
            return container(text("No multiplayer session is active."))
                .center(Length::Fill)
                .into();
        };
        let game = session.game();
        let wood = Color::from_rgb8(220, 179, 92);
        let line = Color::from_rgb8(35, 25, 15);

        let board_view = responsive(move |size: Size| {
            let padding = 12.0_f32;
            let line_w = 2.0_f32;

            let available = (size.width.min(size.height) - padding * 2.0).max(90.0);
            let raw_cell = available / BOARD_SIZE as f32;

            let half = ((raw_cell - line_w) / 2.0).floor().max(4.0);
            let cell_size = half * 2.0 + line_w;
            let stone_size = cell_size * 0.84;

            let mut grid = Column::new();

            for r in 0..BOARD_SIZE {
                let mut rank = Row::new();
                for c in 0..BOARD_SIZE {
                    let pt = Point { row: r, col: c };

                    let spoke = |w: f32, h: f32, visible: bool| {
                        container(text(""))
                            .width(w)
                            .height(h)
                            .style(move |_| container::Style {
                                background: visible.then_some(line.into()),
                                ..Default::default()
                            })
                    };

                    let top_row = Row::new()
                        .push(spoke(half, half, false))
                        .push(spoke(line_w, half, r > 0))
                        .push(spoke(half, half, false));

                    let mid_row = Row::new()
                        .push(spoke(half, line_w, c > 0))
                        .push(spoke(line_w, line_w, true))
                        .push(spoke(half, line_w, c + 1 < BOARD_SIZE));

                    let bot_row = Row::new()
                        .push(spoke(half, half, false))
                        .push(spoke(line_w, half, r + 1 < BOARD_SIZE))
                        .push(spoke(half, half, false));

                    let intersection = Column::new().push(top_row).push(mid_row).push(bot_row);

                    let cell_content: Element<'_, Message> = match game.stone_at(r, c) {
                        Some(stone) => {
                            let (fill, border_color) = match stone {
                                Stone::Black => (Color::from_rgb8(20, 20, 20), Color::BLACK),
                                Stone::White => (
                                    Color::from_rgb8(245, 245, 245),
                                    Color::from_rgb8(80, 80, 80),
                                ),
                            };

                            let piece = container(text(""))
                                .width(stone_size)
                                .height(stone_size)
                                .style(move |_| container::Style {
                                    background: Some(fill.into()),
                                    border: Border {
                                        radius: (stone_size / 2.0).into(),
                                        width: 1.0,
                                        color: border_color,
                                    },
                                    ..Default::default()
                                });

                            stack![intersection, container(piece).center(cell_size)].into()
                        }
                        None => intersection.into(),
                    };

                    let zone = mouse_area(cell_content)
                        .on_press(Message::PlaceStone(pt))
                        .interaction(mouse::Interaction::Pointer);

                    rank = rank.push(zone);
                }
                grid = grid.push(rank);
            }

            let board_box = container(grid)
                .padding(padding)
                .style(move |_| container::Style {
                    background: Some(wood.into()),
                    ..Default::default()
                });

            container(board_box).center(Length::Fill).into()
        });

        let resign_btn = button("Resign").on_press(Message::Resign);
        let pass_btn = button("Pass").on_press(Message::Pass);
        let top_bar = Row::new().push(pass_btn).push(resign_btn);

        let mut content = Column::new().push(top_bar).push(board_view);
        if let Some(status) = &self.network_status {
            content = content.push(text(status));
        }
        if let Some(message) = &self.last_error {
            content = content.push(text(message));
        }

        container(content).center(Length::Fill).into()
    }
}
