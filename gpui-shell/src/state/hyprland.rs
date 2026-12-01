mod schemes;

use gpui::Context;
use std::process::Command;

pub(crate) struct Hyprland {
    pub(crate) monitors: Vec<schemes::HyprlandMonitor>,
    /// Top, Right, Bottom, Left
    pub(crate) gaps_in: [u16; 4],
    /// Top, Right, Bottom, Left
    pub(crate) gaps_out: [u16; 4],
    pub(crate) rounding: u16,
}

impl Hyprland {
    pub(super) fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            monitors: read_monitors(),
            gaps_in: css_to_vec4(&get_option("general:gaps_in", ".css")).unwrap_or([0, 0, 0, 0]),
            gaps_out: css_to_vec4(&get_option("general:gaps_out", ".css")).unwrap_or([0, 0, 0, 0]),
            rounding: get_option("decoration:rounding", ".int")
                .parse::<u16>()
                .unwrap_or(0),
        }
    }
}

fn read_monitors() -> Vec<schemes::HyprlandMonitor> {
    let result = Command::new("hyprctl")
        .args(["monitors", "-j"])
        .output()
        .map_err(anyhow::Error::from)
        .and_then(|output| {
            serde_json::from_slice::<Vec<schemes::HyprlandMonitor>>(&output.stdout)
                .map_err(anyhow::Error::from)
        });

    match result {
        Ok(output) => output,
        Err(error) => {
            tracing::error!("Failed to read monitors: {}", error);
            vec![]
        }
    }
}

fn get_option(option_name: &str, property_key: &str) -> String {
    let stdout = Command::new("sh")
        .args([
            "-c",
            &format!("hyprctl getoption {option_name} -j | jq {property_key}"),
        ])
        .output()
        .map_err(anyhow::Error::from)
        .and_then(|output| String::from_utf8(output.stdout).map_err(anyhow::Error::from));

    match stdout {
        Ok(output) => output.trim_ascii().to_string(),
        Err(error) => {
            tracing::error!("Failed to read option {option_name}: {error}");
            String::new()
        }
    }
}

fn css_to_vec4(css: &str) -> Option<[u16; 4]> {
    let vec = css
        .trim_matches('"')
        .split(' ')
        .filter_map(|s| s.parse::<u16>().ok())
        .collect::<Vec<u16>>();

    if vec.len() == 4 {
        Some([vec[0], vec[1], vec[2], vec[3]])
    } else {
        None
    }
}
