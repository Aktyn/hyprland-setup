use gpui::{Entity, IntoElement, PathBuilder, Render, Styled, Window, canvas, point, rgb};

use crate::{state::ConfigStore, ui::theme::background};

#[derive(Clone)]
pub enum CornerSide {
    Left,
    Right,
}

pub struct Corner {
    pub side: CornerSide,
    pub config: Entity<ConfigStore>,
}

impl Render for Corner {
    fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let side = self.side.clone();

        canvas(
            |_bounds, _window, _cx| {},
            move |bounds, _state, window, _cx| {
                let mut path = PathBuilder::fill();

                match &side {
                    CornerSide::Left => {
                        path.move_to(point(bounds.left(), bounds.bottom()));
                        path.line_to(point(bounds.left(), bounds.top()));
                        path.line_to(point(bounds.right(), bounds.top()));
                        path.curve_to(
                            point(bounds.left(), bounds.bottom()),
                            point(bounds.left(), bounds.top()),
                        );
                    }
                    CornerSide::Right => {
                        path.move_to(point(bounds.left(), bounds.top()));
                        path.line_to(point(bounds.right(), bounds.top()));
                        path.line_to(point(bounds.right(), bounds.bottom()));
                        path.curve_to(
                            point(bounds.left(), bounds.top()),
                            point(bounds.right(), bounds.top()),
                        );
                    }
                }
                path.close();

                if let Ok(p) = path.build() {
                    window.paint_path(p, rgb(background()));
                }
            },
        )
        .opacity(self.config.read(cx).value.general.panels_transparency)
        .size_full()
    }
}
