use std::process::Command;

use crate::services::run_detached;

#[derive(Clone, Debug)]
pub(crate) struct AudioSink {
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) is_default: bool,
}

pub(crate) fn read_audio_sinks() -> Vec<AudioSink> {
    let output = match Command::new("wpctl").args(["status", "-j"]).output() {
        Ok(output) if output.status.success() => output,
        _ => return Vec::new(),
    };
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&output.stdout) else {
        return Vec::new();
    };
    let mut sinks = Vec::new();
    if let Some(audio) = json.get("audio")
        && let Some(sinks_json) = audio.get("sinks").and_then(|v| v.as_array())
    {
        for sink in sinks_json {
            let name = sink
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let description = sink
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let is_default = sink
                .get("default")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            if !name.is_empty() {
                sinks.push(AudioSink {
                    name,
                    description,
                    is_default,
                });
            }
        }
    }
    sinks.sort_by_key(|s| !s.is_default);
    sinks
}

pub(crate) fn toggle_night_light() {
    match Command::new("hyprctl")
        .args(["hyprsunset", "temperature"])
        .output()
    {
        Ok(output) => {
            let temperature = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            if !temperature.is_empty()
                && !temperature.starts_with("Couldn't")
                && temperature != "6500"
            {
                run_detached("pkill", &["hyprsunset"]);
                return;
            }

            if let Err(error) = Command::new("hyprsunset")
                .args(["--temperature", "4000"])
                .spawn()
            {
                tracing::warn!("Could not enable night light: {error}");
            }
        }
        Err(error) => tracing::warn!("Could not query night-light state: {error}"),
    }
}

pub(crate) fn toggle_bluetooth(enabled: bool) {
    std::thread::spawn(move || {
        let rfkill = Command::new("rfkill")
            .args([if enabled { "unblock" } else { "block" }, "bluetooth"])
            .status();
        match rfkill {
            Ok(status) if status.success() => {}
            Ok(status) => tracing::warn!("Could not update Bluetooth radio state: {status}"),
            Err(error) => tracing::warn!("Could not update Bluetooth radio state: {error}"),
        }
        match Command::new("bluetoothctl")
            .args(["power", if enabled { "on" } else { "off" }])
            .status()
        {
            Ok(status) if status.success() => {}
            Ok(status) => tracing::warn!("Could not update Bluetooth power state: {status}"),
            Err(error) => tracing::warn!("Could not update Bluetooth power state: {error}"),
        }
    });
}

pub(crate) fn suspend_system() {
    std::thread::spawn(|| match Command::new("systemctl").arg("suspend").status() {
        Ok(status) if status.success() => {}
        Ok(_) => run_detached("loginctl", &["suspend"]),
        Err(error) => {
            tracing::warn!("Could not run systemctl suspend: {error}");
            run_detached("loginctl", &["suspend"]);
        }
    });
}
