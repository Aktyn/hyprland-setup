use std::path::PathBuf;

use gpui::{
    App, Context, Entity, ObjectFit, Render, Window, WindowBackgroundAppearance, WindowOptions,
    img, prelude::*, px, rgb,
};

use crate::config::ConfigStore;
use crate::ui::theme::background;

pub(crate) struct ShellWallpaper {
    config: Entity<ConfigStore>,
}

impl ShellWallpaper {
    pub(crate) fn new(config: Entity<ConfigStore>, cx: &mut Context<Self>) -> Self {
        cx.observe(&config, |_, _, cx| cx.notify()).detach();
        Self { config }
    }
}

impl Render for ShellWallpaper {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let path = self.config.read(cx).value.wallpaper.path.clone();
        let mut wallpaper = gpui::div()
            .size_full()
            .flex()
            .items_center()
            .justify_center();
        if !path.is_empty() {
            wallpaper = wallpaper.child(
                img(PathBuf::from(path))
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            );
        } else {
            wallpaper = wallpaper.bg(rgb(background()));
        }
        wallpaper
    }
}

pub(crate) fn wallpaper_window_options(
    app_context: &App,
    display_id: Option<gpui::DisplayId>,
) -> WindowOptions {
    let display = app_context
        .displays()
        .into_iter()
        .find(|display| Some(display.id()) == display_id);
    let size = display
        .map(|d| d.bounds().size)
        .unwrap_or_else(|| gpui::size(px(1920.), px(1080.)));
    WindowOptions {
        display_id,
        titlebar: None,
        window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds {
            origin: gpui::point(px(0.), px(0.)),
            size,
        })),
        app_id: Some("aktyn-shell-wallpaper".into()),
        window_background: WindowBackgroundAppearance::Transparent,
        kind: gpui::WindowKind::LayerShell(gpui::layer_shell::LayerShellOptions {
            namespace: "aktyn-shell-wallpaper".into(),
            layer: gpui::layer_shell::Layer::Background,
            anchor: gpui::layer_shell::Anchor::TOP
                | gpui::layer_shell::Anchor::BOTTOM
                | gpui::layer_shell::Anchor::LEFT
                | gpui::layer_shell::Anchor::RIGHT,
            exclusive_zone: Some(px(-1.)),
            keyboard_interactivity: gpui::layer_shell::KeyboardInteractivity::None,
            margin: Some((px(0.), px(0.), px(0.), px(0.))),
            ..Default::default()
        }),
        ..Default::default()
    }
}
