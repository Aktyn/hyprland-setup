use crate::{
    panels::PanelBase,
    state::{AppState, ConfigStore},
    ui::theme::background,
};
use anyhow::{Context as _, Result, bail};
use gpui::{
    Animation, AnimationExt, AppContext, Context, DisplayId, ElementId, Entity, EntityId,
    IntoElement, ObjectFit, ParentElement, Render, Size, Styled, StyledImage, Window,
    WindowBackgroundAppearance, WindowHandle, WindowOptions, accesskit::Uuid, ease_in_out, img,
    layer_shell, px, rgb,
};
use std::{ops::Add, path::PathBuf, time::Duration};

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
    entity_id: EntityId,
    config: Entity<ConfigStore>,
}

impl WallpaperWindow {
    fn new(cx: &mut Context<Self>, state: &AppState) -> Self {
        cx.observe(&state.config, |_, _, cx| cx.notify()).detach();
        Self {
            entity_id: cx.entity_id(),
            config: state.config.clone(),
        }
    }
}

impl Render for WallpaperWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let path = self.config.read(cx).value.wallpaper.path.clone();

        let mut wallpaper = gpui::div()
            .size_full()
            .flex()
            .items_center()
            .opacity(0.)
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

        let duration: u32 = 2;
        let delay: u32 = 1;

        wallpaper.with_animation(
            ElementId::View(self.entity_id),
            #[allow(clippy::cast_precision_loss)]
            #[allow(clippy::cast_lossless)]
            Animation::new(Duration::from_secs(duration.add(delay) as u64)).with_easing(move |t| {
                ease_in_out((t + ((t - 1.) * (delay as f32)) / (duration as f32)).clamp(0., 1.))
            }),
            Styled::opacity,
        )
    }
}
