use crate::{
    components::{
        self,
        common::corner::{Corner, CornerSide},
    },
    panels::PanelBase,
    state::{AppState, ConfigStore, Hyprland},
    ui::theme::{background, foreground},
};
use anyhow::{Context as _, Result, bail};
use gpui::{
    AppContext, Bounds, BoxShadow, DisplayId, Entity, IntoElement, ParentElement, Render, Size,
    StyleRefinement, Styled, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle,
    WindowKind, WindowOptions,
    accesskit::Uuid,
    div, hsla,
    layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions},
    px, rgb,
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

    let offset_bottom =
        state.hyprland.read(app_cx).gaps_out[0] - state.hyprland.read(app_cx).gaps_in[0];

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
            keyboard_interactivity: KeyboardInteractivity::None,
            exclusive_zone: Some(height + px(f32::from(offset_bottom))),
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
    clock: Entity<components::Clock>,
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
            clock: cx.new(components::Clock::new),
        }
    }
}

impl Render for BarWindow {
    fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        tracing::info!("BarWindow::render");

        let config = &self.config.read(cx).value;
        let hyprland = &self.hyprland.read(cx);
        let gaps_out_x =
            px(f32::from(hyprland.gaps_out[1]).midpoint(f32::from(hyprland.gaps_out[3]))) + px(8.);

        #[allow(clippy::cast_precision_loss)]
        let height = px(config.bar.height as f32);
        let corner_px = px(f32::from(hyprland.rounding)) * 2;

        let gap_px = px(8.);
        let cluster_width =
            (window.bounds().size.width - components::CLOCK_WIDTH - gap_px * 2) / 2.;

        div().w_full().h_full().flex_col().children([
            // Bar strip
            div()
                .w_full()
                .h(height)
                .rounded_t(corner_px)
                .bg(rgb(background()))
                .opacity(config.general.panels_transparency)
                .shadow(vec![
                    BoxShadow::new(px(0.), px(0.), hsla(0., 0., 0., config.bar.shadow_opacity))
                        .blur_radius(px(8.)),
                ])
                .text_color(rgb(foreground()))
                .flex()
                .justify_between()
                .items_center()
                .gap(gap_px)
                .children([
                    div()
                        .w(cluster_width)
                        .px(gaps_out_x)
                        .flex()
                        .items_center()
                        .justify_between()
                        .children(["1", "2"]),
                    div().h_full().child(
                        self.clock.clone().cached(
                            StyleRefinement::default()
                                .h_full()
                                .w(components::CLOCK_WIDTH),
                        ),
                    ),
                    div()
                        .w(cluster_width)
                        .px(gaps_out_x)
                        .flex()
                        .items_center()
                        .justify_between()
                        .children(["3", "4"]),
                ]),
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
