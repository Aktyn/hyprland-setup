use std::path::PathBuf;

use crate::{
    panels::PanelBase,
    state::{AppState, ConfigStore},
    ui::theme::background,
};
use anyhow::{Context as _, Result, bail};
use gpui::{
    AppContext, Context, DisplayId, Entity, IntoElement, ObjectFit, ParentElement, Render, Size,
    Styled, StyledImage, Window, WindowBackgroundAppearance, WindowHandle, WindowOptions,
    accesskit::Uuid, img, layer_shell, px, rgb,
};

pub(crate) struct WallpaperPanel {
    handle: WindowHandle<WallpaperWindow>,
}

impl WallpaperPanel {
    pub(crate) fn new(
        display_id: DisplayId,
        _display_uuid: Option<Uuid>,
        cx: &mut gpui::App,
        state: &AppState,
    ) -> Result<Self> {
        //TODO: use display_uuid to set wallpaper source per display

        let options = get_window_options(cx, display_id, state)?;
        let handle = match cx.open_window(options, move |_, cx| {
            cx.new(|cx| WallpaperWindow::new(cx, state))
        }) {
            Ok(window) => window,
            Err(error) => {
                bail!("Could not open wallpaper on display {display_id:?}: {error}");
            }
        };

        Ok(Self { handle })
    }
}

impl PanelBase for WallpaperPanel {
    fn destroy(&self, cx: &mut gpui::App) -> Result<()> {
        self.handle
            .update(cx, |_, w, _| w.remove_window())
            .map_err(|error| anyhow::anyhow!("{error}"))?;
        Ok(())
    }
}

fn get_window_options(
    app_cx: &gpui::App,
    display_id: DisplayId,
    state: &AppState,
) -> Result<WindowOptions> {
    let display = app_cx
        .displays()
        .into_iter()
        .find(|display| display.id() == display_id)
        .with_context(|| format!("No display found for id {display_id:?}"))?;
    let bounds = display.bounds();

    #[allow(clippy::cast_possible_truncation)]
    let matched_monitor = state.hyprland.read(app_cx).monitors.iter().find(|monitor| {
        (monitor).x == bounds.origin.x.as_f32() as i16
            && (monitor).y == bounds.origin.y.as_f32() as i16
    });

    // Flip the bounds if monitor is also flipped
    let size = if let Some(monitor) = matched_monitor
        && [1, 3, 5, 7].contains(&monitor.transform)
    {
        Size {
            width: bounds.size.height,
            height: bounds.size.width,
        }
    } else {
        bounds.size
    };

    Ok(WindowOptions {
        display_id: Some(display_id),
        titlebar: None,
        window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds {
            size,
            ..Default::default()
        })),
        app_id: Some("aktyn-shell-wallpaper".into()),
        window_background: WindowBackgroundAppearance::Transparent,
        // window_decorations: Some(WindowDecorations::Client),
        window_decorations: None,
        kind: gpui::WindowKind::LayerShell(layer_shell::LayerShellOptions {
            namespace: "aktyn-shell-wallpaper".into(),
            layer: layer_shell::Layer::Background,
            anchor: layer_shell::Anchor::TOP
                | layer_shell::Anchor::BOTTOM
                | layer_shell::Anchor::LEFT
                | layer_shell::Anchor::RIGHT,
            exclusive_zone: Some(px(-1.)),
            keyboard_interactivity: layer_shell::KeyboardInteractivity::None,
            // margin: Some((px(0.), px(0.), px(0.), px(0.))),
            ..Default::default()
        }),
        ..Default::default()
    })
}

struct WallpaperWindow {
    config: Entity<ConfigStore>,
}

impl WallpaperWindow {
    fn new(cx: &mut Context<Self>, state: &AppState) -> Self {
        cx.observe(&state.config, |_, _, cx| cx.notify()).detach();
        Self {
            config: state.config.clone(),
        }
    }
}

impl Render for WallpaperWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // tracing::info!("WallpaperWindow::render");
        let path = self.config.read(cx).value.wallpaper.path.clone();

        let mut wallpaper = gpui::div()
            .size_full()
            .flex()
            .items_center()
            .justify_center();
        if path.is_empty() {
            wallpaper = wallpaper.bg(rgb(background()));
        } else {
            wallpaper = wallpaper.child(
                img(PathBuf::from(path))
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            );
        }
        wallpaper
    }
}
