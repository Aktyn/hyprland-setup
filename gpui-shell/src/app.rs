use std::{ops::ControlFlow, time::Duration};

use gpui::{App, DisplayId, Entity, WindowHandle, accesskit::Uuid, prelude::*};
use gpui_platform::application;

use crate::{
    config::ConfigStore,
    ipc::{SocketGuard, acquire_instance},
    model::{PanelKind, Status},
    services::{
        BatteryAction, BatteryMonitor, Notification, NotificationService, TrayService, read_status,
        run_detached, suspend_system,
    },
    ui::{
        ShellDisplayManager, ShellNotificationToast, notification_toast_window_options,
        observe_display_changes,
    },
};

pub(crate) fn run() {
    let request = match parse_args() {
        ControlFlow::Break(()) => return,
        ControlFlow::Continue(request) => request,
    };

    let (receiver, socket_guard) = match acquire_instance(request) {
        Ok(Some(instance)) => instance,
        Ok(None) => return,
        Err(error) => {
            tracing::warn!("Could not start Aktyn shell: {error}");
            std::process::exit(1);
        }
    };
    let (tray_service, notification_service) = start_services();

    let app = application();
    app.run(move |cx| {
        let config = cx.new(|_| ConfigStore::load());
        let display_manager = cx.new(|_| {
            ShellDisplayManager::new(
                config.clone(),
                tray_service.clone(),
                notification_service.clone(),
            )
        });
        open_displays(&display_manager, cx);

        // Note: Global hotkey registration would require additional platform-specific code.
        // Users should configure Super key binding in their Hyprland config (e.g., ~/.config/hypr/bindings.conf):
        // bind = SUPER, space, exec, aktyn-shell --toggle
        // Or use SUPER + RETURN for launcher:
        // bind = SUPER, return, exec, aktyn-shell --launcher
        if let Some(request) = request {
            toggle_first_bar_panel(&display_manager, request, cx);
        }

        spawn_toast_loop(&display_manager, &config, &notification_service, cx);
        spawn_request_loop(receiver, socket_guard, &display_manager, cx);
        spawn_status_loop(&display_manager, &config, &notification_service, cx);
    });
}

/// Parses the command line. `Break` means the process should exit successfully.
fn parse_args() -> ControlFlow<(), Option<PanelKind>> {
    let request = match std::env::args().nth(1).as_deref() {
        None => None,
        Some("--help" | "-h") => {
            tracing::info!(
                "aktyn-shell [--toggle|--launcher|--clipboard|--cheatsheet|--notifications|--notes|--settings|--audio|--session]"
            );
            return ControlFlow::Break(());
        }
        Some("--toggle" | "--launcher") => Some(PanelKind::Overview),
        Some("--clipboard") => Some(PanelKind::Clipboard),
        Some("--cheatsheet") => Some(PanelKind::Cheatsheet),
        Some("--notifications") => Some(PanelKind::Notifications),
        Some("--notes") => Some(PanelKind::Notes),
        Some("--settings") => Some(PanelKind::Settings),
        Some("--audio") => Some(PanelKind::Audio),
        Some("--session") => Some(PanelKind::Session),
        Some(other) => {
            tracing::warn!("Unknown argument: {other}");
            std::process::exit(2);
        }
    };
    ControlFlow::Continue(request)
}

fn start_services() -> (TrayService, NotificationService) {
    let (tray_service, tray_receiver) = TrayService::new();
    let tray_worker = tray_service.clone();
    tokio::spawn(async move {
        tray_worker.run(tray_receiver).await;
    });
    let (notification_service, notification_receiver) = NotificationService::new();
    let notification_worker = notification_service.clone();
    tokio::spawn(async move {
        notification_worker.run(notification_receiver).await;
    });
    (tray_service, notification_service)
}

fn open_displays(display_manager: &Entity<ShellDisplayManager>, cx: &mut App) {
    let displays = cx.displays();
    let display_ids: Vec<_> = if displays.is_empty() {
        vec![None]
    } else {
        displays
            .iter()
            .map(|display| Some(display.id()))
            // .map(|display| (Some(display.id(), display.uuid().ok())))
            .collect()
    };
    for display_id in display_ids.iter().copied() {
        display_manager.update(cx, |manager, cx| manager.open_display(display_id, cx));
    }
    observe_display_changes(display_manager.clone(), cx);
}

fn toggle_first_bar_panel(
    display_manager: &Entity<ShellDisplayManager>,
    request: PanelKind,
    cx: &mut App,
) {
    display_manager.update(cx, |manager, cx| {
        if let Some(bar) = manager.first_bar() {
            bar.update(cx, |bar, cx| bar.toggle_panel(request, cx));
        }
    });
}

fn spawn_toast_loop(
    display_manager: &Entity<ShellDisplayManager>,
    config: &Entity<ConfigStore>,
    notification_service: &NotificationService,
    cx: &mut App,
) {
    let display_manager = display_manager.clone();
    let config = config.clone();
    let service = notification_service.clone();
    cx.spawn(async move |cx| {
        let mut toast_window: Option<WindowHandle<ShellNotificationToast>> = None;
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(200))
                .await;
            let notifications = service
                .snapshot()
                .into_iter()
                .filter(Notification::toast_visible)
                .take(4)
                .collect::<Vec<_>>();
            cx.update(|cx| {
                sync_toast_window(
                    &mut toast_window,
                    &notifications,
                    &display_manager,
                    &config,
                    &service,
                    cx,
                );
            });
        }
    })
    .detach();
}

fn sync_toast_window(
    toast_window: &mut Option<WindowHandle<ShellNotificationToast>>,
    notifications: &[Notification],
    display_manager: &Entity<ShellDisplayManager>,
    config: &Entity<ConfigStore>,
    service: &NotificationService,
    cx: &mut App,
) {
    if notifications.is_empty() {
        if let Some(window) = toast_window.take()
            && let Err(error) = window.update(cx, |_, window, _| window.remove_window())
        {
            tracing::warn!("Could not close notification toasts: {error}");
        }
        return;
    }

    let update_result = toast_window.as_ref().map(|window| {
        window.update(cx, |toast, _, cx| {
            toast.set_notifications(notifications.to_vec(), cx);
        })
    });
    if let Some(Err(error)) = update_result {
        tracing::warn!("Could not update notification toasts: {error}");
        *toast_window = None;
    }
    if toast_window.is_none() {
        let display_id = display_manager.read(cx).primary_display_id();
        let options = notification_toast_window_options(cx, config, display_id);
        let initial_notifications = notifications.to_vec();
        let service = service.clone();
        match cx.open_window(options, move |_, cx| {
            cx.new(|cx| ShellNotificationToast::new(initial_notifications, service, cx))
        }) {
            Ok(window) => *toast_window = Some(window),
            Err(error) => {
                tracing::warn!("Could not open notification toasts: {error}");
            }
        }
    }
}

fn spawn_request_loop(
    receiver: tokio::sync::mpsc::UnboundedReceiver<PanelKind>,
    socket_guard: SocketGuard,
    display_manager: &Entity<ShellDisplayManager>,
    cx: &mut App,
) {
    let display_manager = display_manager.clone();
    cx.spawn(async move |cx| {
        let _socket_guard = socket_guard;
        let mut receiver = receiver;
        while let Some(request) = receiver.recv().await {
            cx.update(|cx| toggle_first_bar_panel(&display_manager, request, cx));
        }
    })
    .detach();
}

fn spawn_status_loop(
    display_manager: &Entity<ShellDisplayManager>,
    config: &Entity<ConfigStore>,
    notification_service: &NotificationService,
    cx: &mut App,
) {
    let display_manager = display_manager.clone();
    let config = config.clone();
    let notifications = notification_service.clone();
    cx.spawn(async move |cx| {
        let mut battery_monitor = BatteryMonitor::default();
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(500))
                .await;
            let status = match tokio::task::spawn_blocking(read_status).await {
                Ok(status) => status,
                Err(error) => {
                    tracing::warn!("Could not refresh shell status: {error}");
                    continue;
                }
            };
            cx.update(|cx| {
                apply_status(
                    &status,
                    &mut battery_monitor,
                    &display_manager,
                    &config,
                    &notifications,
                    cx,
                );
            });
        }
    })
    .detach();
}

fn apply_status(
    status: &Status,
    battery_monitor: &mut BatteryMonitor,
    display_manager: &Entity<ShellDisplayManager>,
    config: &Entity<ConfigStore>,
    notifications: &NotificationService,
    cx: &mut App,
) {
    let shell_config = config.read(cx).value.clone();
    notifications.set_default_timeout(shell_config.notifications.default_timeout);
    let actions = battery_monitor.update(
        status.battery,
        status.battery_charging,
        &shell_config.battery,
    );
    for action in actions {
        run_battery_action(action);
    }
    display_manager.update(cx, |manager, cx| {
        manager.refresh(status, cx);
    });
}

fn run_battery_action(action: BatteryAction) {
    match action {
        BatteryAction::Low => run_detached(
            "notify-send",
            &[
                "Low battery",
                "Consider plugging in your device",
                "--urgency=critical",
                "--app-name=Shell",
            ],
        ),
        BatteryAction::Critical => run_detached(
            "notify-send",
            &[
                "Critically low battery",
                "Please charge your device now",
                "--urgency=critical",
                "--app-name=Shell",
            ],
        ),
        BatteryAction::Suspend => {
            suspend_system();
        }
    }
}
