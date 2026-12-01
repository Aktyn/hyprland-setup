use gpui::{DisplayChanges, DisplayEvent, DisplayId, accesskit::Uuid};
use std::collections::HashMap;

use crate::{
    panels::{BarPanel, PanelBase, WallpaperPanel},
    state::AppState,
};

struct DisplayPanels {
    panels: Vec<Box<dyn PanelBase>>,
}

struct DisplaysManager {
    map: HashMap<DisplayId, DisplayPanels>,
    state: AppState,
}

impl DisplaysManager {
    fn new(state: AppState) -> Self {
        Self {
            map: HashMap::new(),
            state,
        }
    }

    fn upsert(&mut self, display_id: DisplayId, uuid: Option<Uuid>, cx: &mut gpui::App) {
        self.remove(display_id, cx);
        let mut display_window = DisplayPanels { panels: Vec::new() };

        tracing::info!("Registering display: {uuid:?}");

        match WallpaperPanel::new(display_id, uuid, cx, &self.state) {
            Ok(wallpaper_panel) => display_window.panels.push(Box::new(wallpaper_panel)),
            Err(error) => tracing::error!(
                "Could not create wallpaper panel on display {display_id:?}: {error}"
            ),
        }

        if let Some(uuid) = uuid
            && BarPanel::match_display(uuid, &self.state, cx)
        {
            match BarPanel::new(display_id, cx, &self.state) {
                Ok(bar_panel) => display_window.panels.push(Box::new(bar_panel)),
                Err(error) => {
                    tracing::error!(
                        "Could not create bar panel on display {display_id:?}: {error}"
                    );
                }
            }
        }

        self.map.insert(display_id, display_window);
    }

    /// Does nothing if the display is not in the list
    fn remove(&mut self, display_id: DisplayId, cx: &mut gpui::App) {
        let display = self.map.remove(&display_id);
        if let Some(display) = display {
            for window in display.panels {
                if let Err(error) = window.destroy(cx) {
                    tracing::error!(
                        "Could not destroy wallpaper panel on display {display_id:?}: {error}"
                    );
                }
            }
        }
    }

    fn changed(
        &mut self,
        id: DisplayId,
        uuid: Option<Uuid>,
        changes: DisplayChanges,
        cx: &mut gpui::App,
    ) {
        if changes.contains(DisplayChanges::BOUNDS) {
            self.upsert(id, uuid, cx);
        }
    }
}

pub(crate) fn init_displays(cx: &mut gpui::App, state: AppState) {
    let mut manager = DisplaysManager::new(state);

    for platform_display in cx.displays() {
        manager.upsert(platform_display.id(), platform_display.uuid().ok(), cx);
    }

    cx.observe_displays(move |event, cx| {
        let get_uuid = |display_id: &DisplayId| -> Option<Uuid> {
            cx.displays()
                .iter()
                .find(|d| d.id() == *display_id)
                .and_then(|d| d.uuid().ok())
        };

        match event {
            DisplayEvent::Added(display_id) => {
                manager.upsert(display_id, get_uuid(&display_id), cx);
            }
            DisplayEvent::Removed(display_id) => {
                manager.remove(display_id, cx);
            }
            DisplayEvent::Changed { id, changes } => {
                manager.changed(id, get_uuid(&id), changes, cx);
            }
            _ => tracing::error!("Unexpected display event"),
        }
    })
    .detach();
}
