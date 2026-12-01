use crate::{
    panels::PanelBase,
    state::{AppState, ConfigStore, Hyprland},
    ui::theme::background,
};
use anyhow::{Context as _, Result, bail};
use gpui::{
    AppContext, Bounds, DisplayId, Entity, IntoElement, ParentElement, PathBuilder, Render, Size,
    StyleRefinement, Styled, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle,
    WindowKind, WindowOptions,
    accesskit::Uuid,
    canvas, div,
    layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions},
    point, px, rgb,
};

pub(crate) struct BarPanel {
    handle: WindowHandle<BarWindow>,
}

impl BarPanel {
    pub(crate) fn new(display_id: DisplayId, cx: &mut gpui::App, state: &AppState) -> Result<Self> {
        let options = get_window_options(cx, display_id, state)?;
        let handle =
            match cx.open_window(options, move |_, cx| cx.new(|cx| BarWindow::new(cx, state))) {
                Ok(window) => window,
                Err(error) => {
                    bail!("Could not open bar on display {display_id:?}: {error}");
                }
            };

        Ok(Self { handle })
    }

    pub(crate) fn match_display(uuid: Uuid, state: &AppState, cx: &mut gpui::App) -> bool {
        state
            .config
            .read(cx)
            .value
            .bar
            .display_list
            .contains(&uuid.to_string())
    }
}

impl PanelBase for BarPanel {
    fn destroy(&self, cx: &mut gpui::App) -> Result<()> {
        self.handle
            .update(cx, |_, w, _| w.remove_window())
            .map_err(|error| anyhow::anyhow!("{error}"))?;
        Ok(())
    }
}

pub(crate) fn get_window_options(
    app_cx: &gpui::App,
    display_id: DisplayId,
    state: &AppState,
    // panel_kind: PanelKind,
) -> Result<WindowOptions> {
    let display = app_cx
        .displays()
        .into_iter()
        .find(|display| display.id() == display_id)
        .with_context(|| format!("No display found for id {display_id:?}"))?;
    let width = display.bounds().size.width;
    #[allow(clippy::cast_precision_loss)]
    let height = px(state.config.read(app_cx).value.bar.height as f32);
    let corner_size = px(f32::from(state.hyprland.read(app_cx).rounding)) * 2;

    let offset_bottom = state.hyprland.read(app_cx).gaps_out[0] - state.hyprland.read(app_cx).gaps_in[0];

    Ok(WindowOptions {
        display_id: Some(display_id),
        titlebar: None,
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            size: Size::new(width, height + corner_size),
            ..Default::default()
        })),
        app_id: Some("aktyn-shell-panel".into()),
        window_background: WindowBackgroundAppearance::Transparent,
        window_decorations: None,
        kind: WindowKind::LayerShell(LayerShellOptions {
            namespace: "aktyn-shell-panel".into(),
            layer: Layer::Bottom,
            // anchor: if overview {
            //     Anchor::TOP | Anchor::LEFT | Anchor::RIGHT
            // } else {
            //     Anchor::TOP | Anchor::RIGHT
            // },
            anchor: Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
            // margin: Some((px(0.), px(5.), px(0.), px(5.))),
            keyboard_interactivity: KeyboardInteractivity::OnDemand,
            exclusive_zone: Some(
                height + px(f32::from(offset_bottom)),
            ),
            ..Default::default()
        }),
        ..Default::default()
    })
}

struct BarWindow {
    config: Entity<ConfigStore>,
    hyprland: Entity<Hyprland>,
    left_corner: Entity<Corner>,
    right_corner: Entity<Corner>,
}

impl BarWindow {
    fn new(cx: &mut gpui::Context<Self>, state: &AppState) -> Self {
        Self {
            config: state.config.clone(),
            hyprland: state.hyprland.clone(),
            left_corner: cx.new(|_| Corner {
                side: CornerSide::Left,
                config: state.config.clone(),
            }),
            right_corner: cx.new(|_| Corner {
                side: CornerSide::Right,
                config: state.config.clone(),
            }),
        }
    }
}

impl Render for BarWindow {
    fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        tracing::info!("BarWindow::render");

        #[allow(clippy::cast_precision_loss)]
        let height = px(self.config.read(cx).value.bar.height as f32);
        let corner_px = px(f32::from(self.hyprland.read(cx).rounding)) * 2;

        div().w_full().h_full().flex_col().children([
            div()
                .w_full()
                .h(height)
                .rounded_t(corner_px)
                .bg(rgb(background()))
                .opacity(self.config.read(cx).value.general.panels_transparency)
                .px(px(4.)),
            // Convex corners
            div()
                .w_full()
                .h(corner_px)
                .flex()
                .justify_between()
                .children([
                    self.left_corner
                        .clone()
                        .cached(StyleRefinement::default().size(corner_px)),
                    self.right_corner
                        .clone()
                        .cached(StyleRefinement::default().size(corner_px)),
                ]),
        ])
    }
}

#[derive(Clone)]
enum CornerSide {
    Left,
    Right,
}

struct Corner {
    side: CornerSide,
    config: Entity<ConfigStore>,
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
