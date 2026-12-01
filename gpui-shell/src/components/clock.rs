use std::{ops::Add, time::Duration};

use crate::ui::theme::{muted, outline_variant};
use chrono::{DurationRound, TimeDelta};
use gpui::{
    IntoElement, ParentElement, Pixels, Render, SharedString, Styled, Task, Window, div, px, rgb,
};

pub static CLOCK_WIDTH: Pixels = px(192.);

pub struct Clock {
    time: SharedString,
    _tick: Task<()>,
}

impl Clock {
    pub fn new(cx: &mut gpui::Context<Self>) -> Self {
        let tick = cx.spawn(async move |this, cx| {
            loop {
                // Wait for the next minute
                let now = chrono::Local::now();
                if let Ok(next_minute) = now.duration_round_up(TimeDelta::minutes(1)) {
                    let duration = next_minute.signed_duration_since(now);
                    #[allow(clippy::unwrap_used)]
                    cx.background_executor()
                        .timer(Duration::from_secs(
                            duration.num_seconds().add(1).try_into().unwrap(),
                        ))
                        .await;
                } else {
                    cx.background_executor().timer(Duration::from_mins(1)).await;
                }

                if this
                    .update(cx, |this, cx| {
                        this.time = get_current_time();
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        });

        Self {
            time: get_current_time(),
            _tick: tick,
        }
    }
}

impl Render for Clock {
    fn render(&mut self, _window: &mut Window, _cx: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
            .h_full()
            .w(CLOCK_WIDTH)
            .flex()
            .items_center()
            .justify_center()
            .text_xs()
            .text_color(rgb(muted()))
            .child(
                div()
                    .w_full()
                    .text_center()
                    .border_x_1()
                    .border_color(rgb(outline_variant()))
                    .child(self.time.clone()),
            )
    }
}

fn get_current_time() -> SharedString {
    chrono::Local::now()
        .format("%H:%M • %a, %d/%m")
        .to_string()
        .into()
}
