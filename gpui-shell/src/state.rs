mod config;
mod hyprland;

pub(crate) use config::ConfigStore;
use gpui::{AppContext, Entity};
pub(crate) use hyprland::Hyprland;

pub(crate) struct AppState {
    pub config: Entity<ConfigStore>,
    pub hyprland: Entity<Hyprland>,
}

impl AppState {
    pub(crate) fn new(app_cx: &mut gpui::App) -> Self {
        Self {
            config: app_cx.new(ConfigStore::new),
            hyprland: app_cx.new(Hyprland::new),
        }
    }
}
