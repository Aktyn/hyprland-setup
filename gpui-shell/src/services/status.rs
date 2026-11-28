use std::{
    collections::{HashMap, VecDeque},
    fs,
    process::Command,
    sync::{Mutex, OnceLock},
    time::Instant,
};

use crate::model::Status;

#[derive(Default)]
struct SampleState {
    cpu: Option<(u64, u64)>,
    network: Option<(Instant, u64, u64)>,
    download_history: VecDeque<u64>,
    upload_history: VecDeque<u64>,
}

static SAMPLE_STATE: OnceLock<Mutex<SampleState>> = OnceLock::new();

pub(crate) fn read_status() -> Status {
    let (active_window_app_id, active_window_title) = read_active_window();
    let night_light_enabled = read_night_light_enabled();
    let workspace = read_active_workspace();
    let active_window =
        active_window_title.unwrap_or_else(|| format!("Workspace {}", workspace.unwrap_or(1)));
    let occupied_workspaces = read_occupied_workspaces();
    let workspace_app_classes = read_workspace_app_classes();
    let (battery, battery_charging) = battery_status();
    let meminfo = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let memory = memory_percent(&meminfo, "MemTotal:", "MemAvailable:");
    let swap = memory_percent(&meminfo, "SwapTotal:", "SwapFree:");
    let (cpu, download_bps, upload_bps) = sample_usage();
    let audio_status = read_audio_status();
    let (volume, muted) = audio_status.unwrap_or((0, false));

    Status {
        active_window_app_id,
        active_window,
        night_light_enabled,
        workspace,
        occupied_workspaces,
        workspace_app_classes,
        battery,
        battery_charging,
        cpu,
        memory,
        swap,
        download_bps,
        upload_bps,
        volume: (audio_status.is_some()).then_some(volume),
        muted,
        media: read_media(),
        bluetooth_enabled: read_bluetooth_enabled(),
        bluetooth_connected: read_bluetooth_connected(),
    }
}

fn hyprctl_json<T: serde::de::DeserializeOwned>(args: &[&str]) -> Option<T> {
    Command::new("hyprctl")
        .args(args)
        .output()
        .ok()
        .and_then(|output| serde_json::from_slice::<T>(&output.stdout).ok())
}

fn read_active_window() -> (String, Option<String>) {
    let info = hyprctl_json::<serde_json::Value>(&["activewindow", "-j"]);
    let app_id = info
        .as_ref()
        .and_then(|value| value["class"].as_str())
        .filter(|value| !value.is_empty())
        .unwrap_or("Desktop")
        .to_owned();
    let title = info
        .as_ref()
        .and_then(|value| value["title"].as_str())
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    (app_id, title)
}

fn read_night_light_enabled() -> bool {
    Command::new("hyprctl")
        .args(["hyprsunset", "temperature"])
        .output()
        .ok()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .is_some_and(|temperature| {
            !temperature.is_empty() && !temperature.starts_with("Couldn't") && temperature != "6500"
        })
}

fn read_active_workspace() -> Option<i32> {
    hyprctl_json::<serde_json::Value>(&["activeworkspace", "-j"])
        .and_then(|value| value["id"].as_i64())
        .and_then(|id| i32::try_from(id).ok())
}

fn read_occupied_workspaces() -> Vec<i32> {
    hyprctl_json::<Vec<serde_json::Value>>(&["workspaces", "-j"]).map_or_default(|workspaces| {
        workspaces
            .iter()
            .filter_map(|workspace| workspace["id"].as_i64())
            .filter_map(|id| i32::try_from(id).ok())
            .collect()
    })
}

fn read_workspace_app_classes() -> HashMap<i32, Vec<String>> {
    hyprctl_json::<Vec<serde_json::Value>>(&["clients", "-j"])
        .map_or_default(|clients| parse_workspace_app_classes(&clients))
}

fn read_audio_status() -> Option<(u8, bool)> {
    Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .output()
        .ok()
        .and_then(|output| {
            let text = String::from_utf8_lossy(&output.stdout);
            let level = text.split_whitespace().nth(1)?.parse::<f32>().ok()?;
            Some((volume_percent(level), text.contains("[MUTED]")))
        })
}

/// Converts a volume level (1.0 == 100%) to a saturating percentage.
fn volume_percent(level: f32) -> u8 {
    let percent = (level * 100.).round().clamp(0., f32::from(u8::MAX));
    format!("{percent}").parse::<u8>().unwrap_or(0)
}

fn read_media() -> Option<String> {
    Command::new("playerctl")
        .args(["metadata", "--format", "{{artist}} — {{title}}"])
        .output()
        .ok()
        .and_then(|output| {
            let title = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            (!title.is_empty()).then_some(title)
        })
}

fn read_bluetooth_enabled() -> bool {
    Command::new("bluetoothctl")
        .args(["show"])
        .output()
        .is_ok_and(|output| String::from_utf8_lossy(&output.stdout).contains("Powered: yes"))
}

fn read_bluetooth_connected() -> bool {
    Command::new("bluetoothctl")
        .args(["devices", "Connected"])
        .output()
        .ok()
        .and_then(|output| {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .find_map(|line| {
                    let mut fields = line.split_whitespace();
                    (fields.next()? == "Device").then(|| {
                        let _address = fields.next()?;
                        let name = fields.collect::<Vec<_>>().join(" ");
                        (!name.is_empty()).then_some(name)
                    })?
                })
        })
        .is_some()
}

fn parse_workspace_app_classes(clients: &[serde_json::Value]) -> HashMap<i32, Vec<String>> {
    let mut workspaces = HashMap::<i32, Vec<String>>::new();
    for client in clients {
        if client["xwayland"].as_bool() == Some(true) {
            continue;
        }
        let Some(workspace_id) = client["workspace"]["id"]
            .as_i64()
            .and_then(|id| i32::try_from(id).ok())
        else {
            continue;
        };
        let Some(class) = client["class"]
            .as_str()
            .or_else(|| client["initialClass"].as_str())
            .filter(|class| !class.is_empty())
        else {
            continue;
        };
        workspaces
            .entry(workspace_id)
            .or_default()
            .push(class.to_owned());
    }
    workspaces
}

fn battery_status() -> (Option<u8>, bool) {
    let Ok(entries) = fs::read_dir("/sys/class/power_supply") else {
        return (None, false);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = fs::read_to_string(path.join("type")) else {
            continue;
        };
        if kind.trim() != "Battery" {
            continue;
        }
        let capacity = fs::read_to_string(path.join("capacity"))
            .ok()
            .and_then(|value| value.trim().parse::<u8>().ok());
        let charging = fs::read_to_string(path.join("status"))
            .is_ok_and(|value| matches!(value.trim(), "Charging" | "Pending charge"));
        return (capacity, charging);
    }
    (None, false)
}

fn memory_percent(info: &str, total_key: &str, available_key: &str) -> Option<u8> {
    let value = |key: &str| {
        info.lines()
            .find(|line| line.starts_with(key))?
            .split_whitespace()
            .nth(1)?
            .parse::<u64>()
            .ok()
    };
    let total = value(total_key)?;
    let available = value(available_key)?;
    if total == 0 {
        return None;
    }
    u8::try_from(total.saturating_sub(available).saturating_mul(100) / total).ok()
}

fn cpu_counters(stat: &str) -> Option<(u64, u64)> {
    let cpu = stat.lines().find(|line| line.starts_with("cpu "))?;
    let values = cpu
        .split_whitespace()
        .skip(1)
        .map(str::parse::<u64>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    if values.len() < 5 {
        return None;
    }
    let total = values.iter().sum();
    let idle = values[3].saturating_add(values.get(4).copied().unwrap_or_default());
    Some((total, idle))
}

fn default_network_counters(route: &str, devices: &str) -> Option<(u64, u64)> {
    let interface = route
        .lines()
        .skip(1)
        .filter_map(|line| {
            let fields = line.split_whitespace().collect::<Vec<_>>();
            if fields.len() <= 6 || fields[1] != "00000000" {
                return None;
            }
            Some((fields[0], fields[6].parse::<u64>().ok()?))
        })
        .min_by_key(|(_, metric)| *metric)
        .map(|(interface, _)| interface)?;
    devices.lines().find_map(|line| {
        let (name, counters) = line.split_once(':')?;
        if name.trim() != interface {
            return None;
        }
        let fields = counters
            .split_whitespace()
            .map(str::parse::<u64>)
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        (fields.len() >= 9).then_some((fields[0], fields[8]))
    })
}

/// Converts a `u64` to `f64` with round-to-nearest, exactly like an `as` cast.
///
/// The high half is exactly representable, so only the final addition rounds.
fn u64_to_f64(value: u64) -> f64 {
    let high = u32::try_from(value >> 32).unwrap_or(u32::MAX);
    let low = u32::try_from(value & u64::from(u32::MAX)).unwrap_or(u32::MAX);
    f64::from(high) * 4_294_967_296. + f64::from(low)
}

/// Truncates a `f64` toward zero into a `u64`, saturating like an `as` cast
/// (negative values and NaN become 0, too-large values become `u64::MAX`).
fn f64_to_u64_saturating(value: f64) -> u64 {
    if value.is_nan() {
        return 0;
    }
    format!("{}", value.trunc())
        .parse::<u64>()
        .unwrap_or(if value > 0. { u64::MAX } else { 0 })
}

fn bytes_per_second(bytes: u64, elapsed_secs: f64) -> u64 {
    f64_to_u64_saturating(u64_to_f64(bytes) / elapsed_secs)
}

fn weighted_average(samples: &VecDeque<u64>) -> Option<u64> {
    if samples.is_empty() {
        return None;
    }
    let (total, total_weight) =
        samples
            .iter()
            .zip(1u128..)
            .fold((0u128, 0u128), |(sum, total_weight), (value, weight)| {
                (sum + u128::from(*value) * weight, total_weight + weight)
            });
    Some(u64::try_from(total / total_weight.max(1)).unwrap_or(u64::MAX))
}

fn sample_usage() -> (Option<u8>, Option<u64>, Option<u64>) {
    let cpu_now = fs::read_to_string("/proc/stat")
        .ok()
        .and_then(|stat| cpu_counters(&stat));
    let network_now = fs::read_to_string("/proc/net/route")
        .ok()
        .zip(fs::read_to_string("/proc/net/dev").ok())
        .and_then(|(route, devices)| default_network_counters(&route, &devices));
    let state = SAMPLE_STATE.get_or_init(|| Mutex::new(SampleState::default()));
    let Ok(mut state) = state.lock() else {
        tracing::warn!("System usage sampler lock is poisoned");
        return (None, None, None);
    };
    let cpu = cpu_now.and_then(|(total, idle)| {
        let previous = state.cpu.replace((total, idle))?;
        let total_delta = total.saturating_sub(previous.0);
        let idle_delta = idle.saturating_sub(previous.1);
        if total_delta == 0 {
            return None;
        }
        u8::try_from(total_delta.saturating_sub(idle_delta) * 100 / total_delta).ok()
    });
    let now = Instant::now();
    let rates = network_now.and_then(|(received, sent)| {
        let (previous_time, previous_received, previous_sent) =
            state.network.replace((now, received, sent))?;
        let elapsed = now.duration_since(previous_time).as_secs_f64();
        (elapsed > 0.).then(|| {
            (
                bytes_per_second(received.saturating_sub(previous_received), elapsed),
                bytes_per_second(sent.saturating_sub(previous_sent), elapsed),
            )
        })
    });
    if let Some((download, upload)) = rates {
        push_sample(&mut state.download_history, download);
        push_sample(&mut state.upload_history, upload);
    }
    (
        cpu,
        weighted_average(&state.download_history),
        weighted_average(&state.upload_history),
    )
}

fn push_sample(history: &mut VecDeque<u64>, sample: u64) {
    history.push_back(sample);
    if history.len() > 10 {
        history.pop_front();
    }
}

#[cfg(test)]
mod tests {
    use super::{
        cpu_counters, default_network_counters, memory_percent, parse_workspace_app_classes,
    };

    #[test]
    fn computes_memory_and_cpu_usage_from_proc_files() {
        assert_eq!(
            memory_percent(
                "MemTotal: 100 kB\nMemAvailable: 25 kB",
                "MemTotal:",
                "MemAvailable:"
            ),
            Some(75)
        );
        assert_eq!(
            cpu_counters("cpu  10 2 3 80 5 0 0 0\ncpu0 1 1 1 1 0 0 0 0"),
            Some((100, 85))
        );
    }

    #[test]
    fn selects_default_interface_counters() {
        let routes = "Iface Destination Gateway Flags RefCnt Use Metric Mask\neth0 00000000 0 0003 0 0 10 0\n";
        let devices = "Inter-| Receive | Transmit\n face |bytes packets errs drop fifo frame compressed multicast|bytes packets errs drop fifo colls carrier compressed\n  eth0: 100 1 0 0 0 0 0 0 200 1 0 0 0 0 0 0\n";
        assert_eq!(default_network_counters(routes, devices), Some((100, 200)));
    }

    #[test]
    fn groups_wayland_clients_by_workspace() {
        let clients = [
            serde_json::json!({
                "workspace": {"id": 2},
                "class": "Firefox",
                "xwayland": false
            }),
            serde_json::json!({
                "workspace": {"id": 2},
                "initialClass": "Code",
                "xwayland": false
            }),
            serde_json::json!({
                "workspace": {"id": 3},
                "class": "LegacyApp",
                "xwayland": true
            }),
        ];
        let workspaces = parse_workspace_app_classes(&clients);
        assert_eq!(
            workspaces.get(&2),
            Some(&vec!["Firefox".to_owned(), "Code".to_owned()])
        );
        assert!(!workspaces.contains_key(&3));
    }
}
