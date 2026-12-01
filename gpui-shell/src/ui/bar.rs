use chrono::Local;
use gpui::{
    Context, DisplayId, Entity, MouseButton, Render, RenderImage, Window, WindowHandle, div, img,
    prelude::*, px, rgb, rgba,
};
use image::{Frame, RgbaImage};
use std::{collections::HashMap, sync::Arc};

use crate::{
    config::{ConfigStore, ShellConfig},
    model::{PanelKind, Status},
    services::{
        NotificationService, TrayIcon, TrayItem, TrayService, dispatch, find_app_icon, launch_app,
        read_status, run_detached, toggle_bluetooth, toggle_night_light,
    },
    ui::{ShellPanel, ShellTrayMenu, panel_window_options, tray_menu_window_options},
};

use super::theme::{
    error, foreground, muted, on_primary, outline, primary, surface_high, surface_with_opacity,
};
use super::{app_icon_name, bar_icon_button, material_icon};

struct CachedTrayIcon {
    source: Arc<Vec<u8>>,
    desaturation: f32,
    image: Arc<RenderImage>,
}

pub(crate) struct ShellBar {
    config: Entity<ConfigStore>,
    display_id: Option<DisplayId>,
    tray_service: TrayService,
    notification_service: NotificationService,
    pub(crate) tray_items: Vec<TrayItem>,
    tray_icons: HashMap<String, CachedTrayIcon>,
    tray_menu: Option<(String, WindowHandle<ShellTrayMenu>)>,
    pub(crate) status: Status,
    pub(crate) now: chrono::DateTime<Local>,
    pub(crate) panel: Option<WindowHandle<ShellPanel>>,
    pub(crate) panel_kind: Option<PanelKind>,
}

impl ShellBar {
    pub(crate) fn new(
        config: Entity<ConfigStore>,
        display_id: Option<DisplayId>,
        tray_service: TrayService,
        notification_service: NotificationService,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&config, |_, _, cx| cx.notify()).detach();
        Self {
            config,
            display_id,
            tray_service,
            notification_service,
            tray_items: Vec::new(),
            tray_icons: HashMap::new(),
            tray_menu: None,
            status: read_status(),
            now: Local::now(),
            panel: None,
            panel_kind: None,
        }
    }

    pub(crate) fn toggle_panel(&mut self, kind: PanelKind, cx: &mut Context<Self>) {
        self.close_tray_menu(cx);
        if self.panel_kind == Some(kind) {
            self.close_panel(cx);
            return;
        }
        self.close_panel(cx);
        let parent = cx.entity();
        let config = self.config.clone();
        let notifications = self.notification_service.clone();
        let options = panel_window_options(cx, &config, self.display_id, kind);
        match cx.open_window(options, move |_, cx| {
            cx.new(|cx| ShellPanel::new(kind, parent, config, notifications, cx))
        }) {
            Ok(panel) => {
                self.panel = Some(panel);
                self.panel_kind = Some(kind);
            }
            Err(error) => tracing::warn!("Could not open {} panel: {error}", kind.title()),
        }
    }

    fn close_panel(&mut self, cx: &mut Context<Self>) {
        self.panel_kind = None;
        if let Some(panel) = self.panel.take()
            && let Err(error) = panel.update(cx, |_, window, _| window.remove_window())
        {
            tracing::warn!("Could not close shell panel: {error}");
        }
    }

    pub(crate) fn close_tray_menu(&mut self, cx: &mut Context<Self>) {
        if let Some((_, menu)) = self.tray_menu.take()
            && let Err(error) = menu.update(cx, |_, window, _| window.remove_window())
        {
            tracing::warn!("Could not close the system tray menu: {error}");
        }
    }

    fn open_tray_menu(&mut self, item: TrayItem, cx: &mut Context<Self>) {
        if self
            .tray_menu
            .as_ref()
            .is_some_and(|(name, _)| name == &item.name)
        {
            self.close_tray_menu(cx);
            return;
        }
        self.close_tray_menu(cx);
        let item_name = item.name.clone();
        let parent = cx.entity();
        let service = self.tray_service.clone();
        let config = self.config.clone();
        let options = tray_menu_window_options(cx, &config, self.display_id);
        match cx.open_window(options, move |_, cx| {
            cx.new(|cx| ShellTrayMenu::new(parent, item, service, cx))
        }) {
            Ok(window) => self.tray_menu = Some((item_name, window)),
            Err(error) => tracing::warn!("Could not open the system tray menu: {error}"),
        }
    }

    fn tray_icon(
        &mut self,
        item: &TrayItem,
        desaturation: f32,
        cx: &mut Context<Self>,
    ) -> Option<Arc<RenderImage>> {
        let Some(TrayIcon::Pixmap {
            width,
            height,
            data,
        }) = &item.icon
        else {
            if let Some(cached) = self.tray_icons.remove(&item.name) {
                cx.drop_image(cached.image, None);
            }
            return None;
        };
        if let Some(cached) = self.tray_icons.get(&item.name)
            && Arc::ptr_eq(&cached.source, data)
            && cached.desaturation.total_cmp(&desaturation).is_eq()
        {
            return Some(cached.image.clone());
        }

        let mut pixels = data.as_ref().clone();
        let amount = desaturation.clamp(0.0, 1.0);
        for pixel in pixels.as_chunks_mut::<4>().0 {
            let gray = float_to_byte(
                f32::from(pixel[0]) * 0.2126
                    + f32::from(pixel[1]) * 0.7152
                    + f32::from(pixel[2]) * 0.0722,
            );
            for channel in &mut pixel[..3] {
                *channel =
                    float_to_byte(f32::from(*channel) * (1.0 - amount) + f32::from(gray) * amount);
            }
            pixel.swap(0, 2);
        }
        let Some(buffer) = RgbaImage::from_raw(*width, *height, pixels) else {
            tracing::warn!("Could not decode tray icon pixmap for {}", item.name);
            return None;
        };
        let image = Arc::new(RenderImage::new(vec![Frame::new(buffer)]));
        if let Some(previous) = self.tray_icons.insert(
            item.name.clone(),
            CachedTrayIcon {
                source: data.clone(),
                desaturation,
                image: image.clone(),
            },
        ) {
            cx.drop_image(previous.image, None);
        }
        Some(image)
    }

    fn discard_stale_tray_icons(&mut self, cx: &mut Context<Self>) {
        let stale = self
            .tray_icons
            .keys()
            .filter(|name| !self.tray_items.iter().any(|item| &item.name == *name))
            .cloned()
            .collect::<Vec<_>>();
        for name in stale {
            if let Some(cached) = self.tray_icons.remove(&name) {
                cx.drop_image(cached.image, None);
            }
        }
    }

    fn render_tray_item(
        &mut self,
        item: &TrayItem,
        desaturation: f32,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let image = self.tray_icon(item, desaturation, cx);
        let name = item.name.clone();
        let activate = cx.listener(move |bar, _, _, cx| {
            bar.activate_tray_item(&name, cx);
        });
        let context_name = item.name.clone();
        let context_menu = cx.listener(move |bar, _, _, cx| {
            bar.open_tray_context_menu(&context_name, cx);
        });
        let icon = image.map_or_else(
            || {
                let label = if item.title.is_empty() {
                    item.name.rsplit('/').next().unwrap_or(&item.name)
                } else {
                    &item.title
                };
                div()
                    .text_size(px(11.))
                    .text_color(rgb(muted()))
                    .child(label.chars().take(8).collect::<String>())
                    .into_any_element()
            },
            |image| {
                div()
                    .size(px(20.))
                    .child(img(image).size(px(20.)))
                    .into_any_element()
            },
        );
        div()
            .w(px(30.))
            .h(px(30.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(15.))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(surface_high())))
            .on_mouse_down(MouseButton::Left, activate)
            .on_mouse_down(MouseButton::Right, context_menu)
            .child(icon)
    }

    fn activate_tray_item(&mut self, name: &str, cx: &mut Context<Self>) {
        self.tray_service.activate(name.to_owned());
        cx.notify();
    }

    fn open_tray_context_menu(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(item) = self
            .tray_items
            .iter()
            .find(|item| item.name == name && !item.menu.is_empty())
            .cloned()
        {
            self.open_tray_menu(item, cx);
        } else {
            self.tray_service.context_menu(name.to_owned());
        }
        cx.notify();
    }
}

impl Render for ShellBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let config = self.config.read(cx).value.clone();
        let bar_height = px(f32::from(
            u16::try_from(config.bar.height).unwrap_or(u16::MAX),
        ));
        let surface = surface_with_opacity(config.general.panels_transparency);
        let left = self.left_cluster(&config);
        let center = self.center_cluster(cx);
        let right = self.right_cluster(config.bar.desaturate_tray_icons, cx);
        div()
            .w_full()
            .h(bar_height)
            .px(px(4.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .bg(surface)
            .rounded_tl(px(16.))
            .rounded_tr(px(16.))
            .font_family("Rubik")
            .text_color(rgb(foreground()))
            .when(self.panel_kind.is_some(), |bar| {
                bar.child(
                    div()
                        .absolute()
                        .inset(px(0.))
                        .h(bar_height)
                        .rounded_tl(px(16.))
                        .rounded_tr(px(16.))
                        .bg(rgb(primary()))
                        .opacity(0.04),
                )
            })
            .child(
                div()
                    .absolute()
                    .bottom(px(0.))
                    .left(px(0.))
                    .w(px(16.))
                    .h(px(16.))
                    .rounded_bl(px(16.))
                    .bg(surface),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(0.))
                    .right(px(0.))
                    .w(px(16.))
                    .h(px(16.))
                    .rounded_br(px(16.))
                    .bg(surface),
            )
            .child(left)
            .child(center)
            .child(right)
    }
}

impl ShellBar {
    fn left_cluster(&self, config: &ShellConfig) -> gpui::Div {
        let pinned_apps = self.pinned_app_elements(&config.bar.pinned_apps);
        let has_pinned_apps = !pinned_apps.is_empty();
        let workspace_buttons = self.workspace_buttons(config.workspaces.count);
        div()
            .flex_1()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .w(px(260.))
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(10.))
                            .text_color(rgb(outline()))
                            .child(self.status.active_window_app_id.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(rgb(muted()))
                            .child(self.status.active_window.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .children(pinned_apps)
                    .when(has_pinned_apps, |el| {
                        el.child(
                            div()
                                .px(px(2.))
                                .text_size(px(14.))
                                .text_color(rgb(outline()))
                                .child("•"),
                        )
                    })
                    .children(workspace_buttons),
            )
    }

    fn pinned_app_elements(&self, pinned_apps: &[String]) -> Vec<gpui::Stateful<gpui::Div>> {
        let running_classes: Vec<String> = self
            .status
            .workspace_app_classes
            .values()
            .flatten()
            .map(|class| class.to_lowercase())
            .collect();
        pinned_apps
            .iter()
            .map(|app_id| {
                let lowered = app_id.to_lowercase();
                let is_running = running_classes
                    .iter()
                    .any(|class| class == &lowered || lowered.contains(class.as_str()));
                pinned_app_button(&self.config, app_id, is_running)
            })
            .collect()
    }

    fn workspace_buttons(&self, count: u32) -> Vec<gpui::Stateful<gpui::Div>> {
        let count = i32::try_from(count).unwrap_or(i32::MAX);
        (1..=count)
            .map(|workspace| {
                let active = Some(workspace) == self.status.workspace;
                let occupied = self.status.occupied_workspaces.contains(&workspace);
                let app_classes = self
                    .status
                    .workspace_app_classes
                    .get(&workspace)
                    .map_or(&[][..], Vec::as_slice);
                workspace_button(workspace, active, occupied, app_classes)
            })
            .collect()
    }

    fn center_cluster(&self, cx: &mut Context<Self>) -> gpui::Div {
        let overview_open = self.panel_kind == Some(PanelKind::Overview);
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(separator())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .cursor_pointer()
                    .child(material_icon(
                        "menu",
                        18.,
                        if overview_open { primary() } else { muted() },
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(1.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(rgb(if overview_open {
                                        primary()
                                    } else {
                                        foreground()
                                    }))
                                    .child(self.now.format("%H:%M").to_string()),
                            )
                            .child(
                                div()
                                    .text_size(px(9.))
                                    .text_color(rgb(muted()))
                                    .child(self.now.format("%a %d/%m").to_string()),
                            ),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.toggle_panel(PanelKind::Overview, cx);
                        }),
                    ),
            )
            .child(separator())
    }

    fn right_cluster(&mut self, desaturation: f32, cx: &mut Context<Self>) -> gpui::Div {
        let tray_items = self.tray_items.clone();
        self.discard_stale_tray_icons(cx);
        let tray_widgets = tray_items
            .iter()
            .map(|item| self.render_tray_item(item, desaturation, cx))
            .collect::<Vec<_>>();
        let media = self.media_widget(cx);
        let volume = self.volume_widget(cx);
        let battery = self.battery_widget(cx);
        let tools = self.tools_row(cx);
        let notifications = self.notifications_button(cx);
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(10.))
            .child(resources_widget(&self.status))
            .child(separator())
            .child(tools)
            .child(separator())
            .when_some(volume, gpui::ParentElement::child)
            .when_some(media, |bar, widget| bar.child(separator()).child(widget))
            .when_some(upload_widget(&self.status), gpui::ParentElement::child)
            .when_some(download_widget(&self.status), gpui::ParentElement::child)
            .children(tray_widgets)
            .child(separator())
            .when_some(battery, gpui::ParentElement::child)
            .child(
                bar_icon_button("bedtime", self.status.night_light_enabled)
                    .on_mouse_down(MouseButton::Left, |_, _, _| toggle_night_light()),
            )
            .child(bluetooth_button(&self.status))
            .when_some(notifications, gpui::ParentElement::child)
    }

    fn media_widget(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let title = self
            .status
            .media
            .as_deref()
            .map(|title| title.chars().take(22).collect::<String>())?;
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .cursor_pointer()
                .child(material_icon("music_note", 18., primary()))
                .child(
                    div()
                        .max_w(px(160.))
                        .truncate()
                        .text_size(px(11.))
                        .text_color(rgb(muted()))
                        .child(title),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_panel(PanelKind::Audio, cx);
                    }),
                ),
        )
    }

    fn battery_widget(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let level = self.status.battery?;
        let icon_index = ((usize::from(level) * 7) / 100).min(6);
        let icon = if level >= 98 {
            "battery_android_full"
        } else {
            [
                "battery_android_0",
                "battery_android_1",
                "battery_android_2",
                "battery_android_3",
                "battery_android_4",
                "battery_android_5",
                "battery_android_6",
            ][icon_index]
        };
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(3.))
                .cursor_pointer()
                .child(material_icon(
                    icon,
                    19.,
                    if level <= 5 { error() } else { muted() },
                ))
                .when(self.status.battery_charging, |row| {
                    row.child(material_icon("bolt", 14., primary()))
                })
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgb(muted()))
                        .child(format!("{level}%")),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| this.toggle_panel(PanelKind::Settings, cx)),
                ),
        )
    }

    fn volume_widget(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let level = self.status.volume?;
        let shown_level = if self.status.muted { 0 } else { level };
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .cursor_pointer()
                .child(material_icon(
                    if self.status.muted {
                        "volume_off"
                    } else {
                        "volume_up"
                    },
                    18.,
                    muted(),
                ))
                .child(
                    div()
                        .w(px(58.))
                        .h(px(4.))
                        .rounded(px(2.))
                        .bg(rgb(outline()))
                        .child(
                            div()
                                .w(px(58. * f32::from(shown_level) / 100.))
                                .h(px(4.))
                                .rounded(px(2.))
                                .bg(rgb(primary())),
                        ),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| this.toggle_panel(PanelKind::Audio, cx)),
                ),
        )
    }

    fn tools_row(&self, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(bar_icon_button("screenshot_region", false).on_mouse_down(
                MouseButton::Left,
                |_, _, _| {
                    run_detached(
                        "hyprshot",
                        &[
                            "--freeze",
                            "--clipboard-only",
                            "--mode",
                            "region",
                            "--silent",
                        ],
                    );
                },
            ))
            .child(bar_icon_button("colorize", false).on_mouse_down(
                MouseButton::Left,
                |_, _, _| {
                    run_detached("hyprpicker", &["-a"]);
                },
            ))
            .child(
                bar_icon_button("sticky_note_2", self.panel_kind == Some(PanelKind::Notes))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.toggle_panel(PanelKind::Notes, cx)),
                    ),
            )
            .child(
                bar_icon_button(
                    "pending_actions",
                    self.panel_kind == Some(PanelKind::Clipboard),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| this.toggle_panel(PanelKind::Clipboard, cx)),
                ),
            )
    }

    fn notifications_button(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let notifications = self.notification_service.snapshot();
        if notifications.is_empty() {
            return None;
        }
        let unread = notifications
            .iter()
            .filter(|notification| notification.unread)
            .count();
        Some(
            bar_icon_button(
                if unread > 0 {
                    "notifications_active"
                } else {
                    "notifications"
                },
                unread > 0,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.toggle_panel(PanelKind::Notifications, cx);
                }),
            ),
        )
    }
}

fn pinned_app_icon(app_id: &str) -> gpui::AnyElement {
    if let Some(path) = find_app_icon(app_id) {
        div()
            .size(px(20.))
            .overflow_hidden()
            .rounded(px(4.))
            .child(
                img(path)
                    .size(px(20.))
                    .object_fit(gpui::ObjectFit::ScaleDown),
            )
            .into_any_element()
    } else {
        div()
            .size(px(20.))
            .flex()
            .items_center()
            .justify_center()
            .child(material_icon(app_icon_name(app_id), 18., muted()))
            .into_any_element()
    }
}

fn pinned_app_button(
    config: &Entity<ConfigStore>,
    app_id: &str,
    is_running: bool,
) -> gpui::Stateful<gpui::Div> {
    let launch_id = app_id.to_owned();
    let unpin_id = app_id.to_owned();
    let config_store = config.clone();
    div()
        .id(format!("pinned-app-{app_id}"))
        .w(px(28.))
        .h(px(28.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(2.))
        .rounded(px(6.))
        .cursor_pointer()
        .hover(|style| style.bg(rgba((primary() << 8) | 0x33)))
        .child(pinned_app_icon(app_id))
        .when(is_running, |el| {
            el.child(
                div()
                    .w(px(16.))
                    .h(px(2.))
                    .rounded(px(1.))
                    .bg(rgba((primary() << 8) | 0xaa)),
            )
        })
        .on_mouse_down(MouseButton::Left, move |_, _, _| {
            launch_app(&launch_id);
        })
        .on_mouse_down(MouseButton::Right, move |_, _, cx| {
            let unpin = unpin_id.clone();
            config_store.update(cx, |store, cx| {
                store.value.bar.pinned_apps.retain(|id| id != &unpin);
                store.save();
                cx.notify();
            });
        })
}

fn workspace_button(
    workspace: i32,
    active: bool,
    occupied: bool,
    app_classes: &[String],
) -> gpui::Stateful<gpui::Div> {
    let contents = if app_classes.is_empty() {
        vec![
            div()
                .text_size(px(13.))
                .child(workspace.to_string())
                .into_any_element(),
        ]
    } else {
        app_classes
            .iter()
            .take(8)
            .map(|class| {
                material_icon(
                    app_icon_name(class),
                    17.,
                    if active { on_primary() } else { foreground() },
                )
                .into_any_element()
            })
            .collect::<Vec<_>>()
    };
    let width = if app_classes.is_empty() {
        40.
    } else {
        let shown = u8::try_from(app_classes.len().min(8)).unwrap_or(8);
        ((f32::from(shown) * 21.) + 8.).clamp(40., 176.)
    };
    div()
        .id(format!("workspace-{workspace}"))
        .w(px(width))
        .h(if active { px(28.) } else { px(20.) })
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .border_1()
        .border_color(rgb(if active { primary() } else { outline() }))
        .bg(rgb(if active {
            primary()
        } else {
            (surface_high() << 8) | 0x40
        }))
        .text_color(rgb(if active {
            on_primary()
        } else if occupied {
            foreground()
        } else {
            muted()
        }))
        .opacity(if active || occupied { 1. } else { 0.5 })
        .gap(px(2.))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(if active { primary() } else { surface_high() })))
        .children(contents)
        .on_mouse_down(MouseButton::Left, move |_, _, _| {
            dispatch(&["dispatch", "workspaceid", &workspace.to_string()]);
        })
}

fn resources_widget(status: &Status) -> gpui::Div {
    let cpu = status.cpu.map(|value| resource_indicator("speed", value));
    let memory = status
        .memory
        .map(|value| resource_indicator("memory", value));
    let swap = status
        .swap
        .filter(|value| *value > 0)
        .map(|value| resource_indicator("swap_horiz", value));
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .children(cpu)
        .children(memory)
        .children(swap)
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, |_, _, _| {
            dispatch(&["dispatch", "exec", "[float] gnome-system-monitor"]);
        })
}

fn download_widget(status: &Status) -> Option<gpui::Div> {
    status
        .download_bps
        .filter(|rate| *rate > 500 * 1024)
        .map(|rate| network_indicator("south", rate))
}

fn upload_widget(status: &Status) -> Option<gpui::Div> {
    status
        .upload_bps
        .filter(|rate| *rate > 50 * 1024)
        .map(|rate| network_indicator("north", rate))
}

fn bluetooth_button(status: &Status) -> impl IntoElement + use<> {
    let bluetooth_enabled = status.bluetooth_enabled;
    bar_icon_button(
        if status.bluetooth_connected {
            "bluetooth_connected"
        } else if bluetooth_enabled {
            "bluetooth"
        } else {
            "bluetooth_disabled"
        },
        bluetooth_enabled,
    )
    .on_mouse_down(MouseButton::Left, move |_, _, _| {
        toggle_bluetooth(!bluetooth_enabled);
    })
    .on_mouse_down(MouseButton::Right, |_, _, _| {
        run_detached("blueman-manager", &[]);
    })
}

fn separator() -> gpui::Div {
    div().w(px(1.)).h(px(16.)).bg(rgb(outline())).opacity(0.6)
}

fn resource_indicator(icon: &str, percentage: u8) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(3.))
        .child(material_icon(icon, 17., muted()))
        .child(
            div()
                .text_size(px(11.))
                .text_color(rgb(muted()))
                .child(format!("{percentage}%")),
        )
}

fn network_indicator(icon: &str, rate: u64) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(3.))
        .child(material_icon(icon, 16., muted()))
        .child(
            div()
                .text_size(px(10.))
                .text_color(rgb(muted()))
                .child(format_rate(rate)),
        )
}

/// Converts a non-negative float to a byte, truncating and saturating like an `as` cast would.
fn float_to_byte(value: f32) -> u8 {
    let (mut low, mut high) = (0_u8, u8::MAX);
    while low < high {
        let mid = low + (high - low).div_ceil(2);
        if f32::from(mid) <= value {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    low
}

/// Converts a `u64` to the nearest `f64`, splitting it into two exactly representable halves.
fn u64_to_f64(value: u64) -> f64 {
    let high = u32::try_from(value >> 32).unwrap_or(u32::MAX);
    let low = u32::try_from(value & u64::from(u32::MAX)).unwrap_or(u32::MAX);
    f64::from(high) * 4_294_967_296. + f64::from(low)
}

fn format_rate(bytes_per_second: u64) -> String {
    let mut value = u64_to_f64(bytes_per_second);
    let units = ["B/s", "KB/s", "MB/s", "GB/s"];
    let mut unit = 0;
    while value >= 1024. && unit < units.len() - 1 {
        value /= 1024.;
        unit += 1;
    }
    format!("{value:.0} {}", units[unit])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ShellConfig;
    use crate::model::PanelKind;
    use crate::ui::ShellPanel;

    #[test]
    fn capture_shell_components_offscreen_when_requested() {
        let bar_path = std::env::var_os("AKTYN_CAPTURE_BAR");
        let panel_path = std::env::var_os("AKTYN_CAPTURE_PANEL");
        if bar_path.is_none() && panel_path.is_none() {
            return;
        }
        let platform = gpui_platform::current_platform(true);
        let mut app = gpui::HeadlessAppContext::with_platform(
            platform.text_system(),
            Arc::new(()),
            gpui_platform::current_headless_renderer,
        );
        let _status = Status {
            active_window_app_id: "firefox".into(),
            active_window: "A carefully staged GPUI visual preview".into(),
            night_light_enabled: true,
            workspace: Some(2),
            occupied_workspaces: vec![1, 2, 4],
            workspace_app_classes: std::collections::HashMap::from([
                (1, vec!["kitty".into()]),
                (2, vec!["firefox".into(), "code".into()]),
                (4, vec!["spotify".into()]),
            ]),
            battery: Some(76),
            battery_charging: true,
            cpu: Some(18),
            memory: Some(54),
            swap: Some(8),
            download_bps: Some(2 * 1024 * 1024),
            upload_bps: Some(128 * 1024),
            volume: Some(42),
            muted: false,
            media: Some("Artist — Track title".into()),
            bluetooth_enabled: true,
            bluetooth_connected: true,
        };
        let _now = Local::now();
        let (bar, config, notification_service) = app.update(|cx| {
            let mut shell_config = ShellConfig::default();
            shell_config.bar.pinned_apps = vec!["kitty".into(), "firefox".into(), "steam".into()];
            let wallpaper_candidate = "/home/aktyn/Pictures/Wallpapers/b-347.jpg";
            if std::path::Path::new(wallpaper_candidate).exists() {
                shell_config.wallpaper.path = wallpaper_candidate.into();
                crate::ui::theme::sync_theme_with_wallpaper(Some(wallpaper_candidate));
            }
            let config = cx.new(|_| ConfigStore {
                value: shell_config,
            });
            let (tray_service, _) = TrayService::new();
            let (notification_service, _) = NotificationService::new();
            let bar = cx.new(|cx| {
                ShellBar::new(
                    config.clone(),
                    None,
                    tray_service,
                    notification_service.clone(),
                    cx,
                )
            });
            (bar, config, notification_service)
        });

        if let Some(path) = bar_path {
            let bar_entity = bar.clone();
            let window = app
                .open_window(gpui::size(px(1920.), px(40.)), move |_, _| bar_entity)
                .expect("open headless bar window");
            let image = app
                .capture_screenshot(window.into())
                .expect("render bar to an offscreen image");
            assert!(image.width() >= 1920);
            assert!(image.height() >= 40);
            let out = std::path::PathBuf::from(path);
            save_preview(image, out);
        }
        if let Some(path) = panel_path {
            let panel_config = config.clone();
            let panel_parent = bar.clone();
            let panel_notifications = notification_service.clone();
            let window = app
                .open_window(gpui::size(px(820.), px(850.)), move |_, cx| {
                    cx.new(|cx| {
                        ShellPanel::new(
                            PanelKind::Overview,
                            panel_parent,
                            panel_config,
                            panel_notifications,
                            cx,
                        )
                    })
                })
                .expect("open headless overview panel");
            app.advance_clock(std::time::Duration::from_secs(1));
            let image = app
                .capture_screenshot(window.into())
                .expect("render overview panel to an offscreen image");
            assert!(image.width() >= 500);
            assert!(image.height() >= 720);
            let out = std::path::PathBuf::from(path);
            save_preview(image, out);
        }
    }

    #[test]
    fn capture_all_panel_kinds() {
        // Run with AKTYN_CAP_DIR set to output directory
        let cap_dir = match std::env::var("AKTYN_CAP_DIR") {
            Ok(d) => d,
            Err(_) => return,
        };
        let platform = gpui_platform::current_platform(true);
        let mut app = gpui::HeadlessAppContext::with_platform(
            platform.text_system(),
            Arc::new(()),
            gpui_platform::current_headless_renderer,
        );
        let _status = Status {
            active_window_app_id: "firefox".into(),
            active_window: "About - Mozilla Firefox".into(),
            night_light_enabled: false,
            workspace: Some(2),
            occupied_workspaces: vec![1, 2, 4],
            workspace_app_classes: HashMap::from([
                (1, vec!["kitty".into()]),
                (2, vec!["firefox".into(), "code".into()]),
                (4, vec!["spotify".into()]),
            ]),
            battery: Some(76),
            battery_charging: true,
            cpu: Some(18),
            memory: Some(54),
            swap: Some(8),
            download_bps: Some(2 * 1024 * 1024),
            upload_bps: Some(128 * 1024),
            volume: Some(42),
            muted: false,
            media: Some("Artist — Track title".into()),
            bluetooth_enabled: true,
            bluetooth_connected: true,
        };
        let _now = Local::now();
        let (bar, config, notification_service) = app.update(|cx| {
            let mut shell_config = ShellConfig::default();
            shell_config.bar.pinned_apps = vec!["kitty".into(), "firefox".into(), "steam".into()];
            let wallpaper_candidate = "/home/aktyn/Pictures/Wallpapers/b-347.jpg";
            if std::path::Path::new(wallpaper_candidate).exists() {
                shell_config.wallpaper.path = wallpaper_candidate.into();
                crate::ui::theme::sync_theme_with_wallpaper(Some(wallpaper_candidate));
            }
            let config = cx.new(|_| ConfigStore {
                value: shell_config,
            });
            let (tray_service, _) = TrayService::new();
            let (notification_service, _) = NotificationService::new();
            let bar = cx.new(|cx| {
                ShellBar::new(
                    config.clone(),
                    None,
                    tray_service,
                    notification_service.clone(),
                    cx,
                )
            });
            (bar, config, notification_service)
        });

        let sizes: &[(PanelKind, f32, f32)] = &[
            (PanelKind::Overview, 820., 850.),
            (PanelKind::Clipboard, 500., 720.),
            (PanelKind::Cheatsheet, 500., 720.),
            (PanelKind::Notifications, 500., 720.),
            (PanelKind::Notes, 500., 720.),
            (PanelKind::Settings, 500., 720.),
            (PanelKind::Audio, 500., 720.),
            (PanelKind::Session, 500., 720.),
        ];

        for &(kind, w, h) in sizes {
            let path = format!("{}/panel-{}.png", cap_dir, kind.key());
            let parent = bar.clone();
            let notif = notification_service.clone();
            let cfg = config.clone();
            if let Ok(win) = app.open_window(gpui::size(px(w), px(h)), move |_, cx| {
                cx.new(|cx| ShellPanel::new(kind, parent, cfg, notif.clone(), cx))
            }) {
                app.advance_clock(std::time::Duration::from_millis(200));
                if let Ok(img) = app.capture_screenshot(win.into()) {
                    save_preview_multi(img, &path);
                }
            }
        }
    }

    fn save_preview_multi(image: RgbaImage, path: &str) {
        let path = std::path::PathBuf::from(path);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = image.save(&path);
        tracing::warn!(
            "Captured {}x{} -> {}",
            image.width(),
            image.height(),
            path.display()
        );
    }

    fn save_preview(image: RgbaImage, path: std::path::PathBuf) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create preview directory");
        }
        image.save(&path).expect("save offscreen shell preview");
        tracing::info!(
            "Saved {}x{} offscreen shell preview to {}",
            image.width(),
            image.height(),
            path.display()
        );
    }
}
