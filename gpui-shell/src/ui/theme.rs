#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::unreadable_literal,
    clippy::float_cmp
)]

use gpui::rgba;
use image::GenericImageView;
use material_colors::{
    color::Rgb,
    dynamic_color::Variant,
    quantize::{Quantizer, QuantizerCelebi},
    scheme::Scheme,
    score::Score,
    theme::ThemeBuilder,
};
use serde::Deserialize;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::RwLock,
};
use tracing::error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Theme {
    pub(crate) background: u32,
    pub(crate) surface: u32,
    pub(crate) surface_dim: u32,
    pub(crate) surface_bright: u32,
    pub(crate) surface_high: u32,
    pub(crate) surface_highest: u32,
    pub(crate) surface_variant: u32,
    pub(crate) outline: u32,
    pub(crate) outline_variant: u32,
    pub(crate) foreground: u32,
    pub(crate) muted: u32,
    pub(crate) primary: u32,
    pub(crate) on_primary: u32,
    pub(crate) primary_container: u32,
    pub(crate) on_primary_container: u32,
    pub(crate) inverse_primary: u32,
    pub(crate) secondary: u32,
    pub(crate) on_secondary: u32,
    pub(crate) secondary_container: u32,
    pub(crate) on_secondary_container: u32,
    pub(crate) tertiary: u32,
    pub(crate) error: u32,
    pub(crate) error_container: u32,
}

pub(crate) const DEFAULT_THEME: Theme = Theme {
    background: 0x131318,
    surface: 0x1f1f25, // surfaceContainer in QML
    surface_dim: 0x131318,
    surface_bright: 0x39383f,
    surface_high: 0x2a292f,      // surfaceContainerHigh in QML
    surface_highest: 0x35343a,   // surfaceContainerHighest in QML
    surface_variant: 0x46464f,   // surfaceVariant in QML
    outline: 0x918f9a,           // outline in QML
    outline_variant: 0x46464f,   // outlineVariant in QML
    foreground: 0xe4e1e9,        // colorOnSurface in QML
    muted: 0xc7c5d0,             // colorOnSurfaceVariant in QML
    primary: 0xbfc2ff,           // primary in QML
    on_primary: 0x272b60,        // colorOnPrimary in QML
    primary_container: 0x3e4278, // primaryContainer in QML
    on_primary_container: 0xe0e0ff,
    inverse_primary: 0x565992,
    secondary: 0xc5c4dd,
    on_secondary: 0x2e2f42,
    secondary_container: 0x444559,
    on_secondary_container: 0xe1e0f9,
    tertiary: 0xe8b9d4,
    error: 0xffb4ab,
    error_container: 0x93000a,
};

#[allow(dead_code)]
pub(crate) const BACKGROUND: u32 = DEFAULT_THEME.background;
#[allow(dead_code)]
pub(crate) const SURFACE: u32 = DEFAULT_THEME.surface;
#[allow(dead_code)]
pub(crate) const SURFACE_HIGH: u32 = DEFAULT_THEME.surface_high;
#[allow(dead_code)]
pub(crate) const OUTLINE: u32 = DEFAULT_THEME.outline;
#[allow(dead_code)]
pub(crate) const FOREGROUND: u32 = DEFAULT_THEME.foreground;
#[allow(dead_code)]
pub(crate) const MUTED: u32 = DEFAULT_THEME.muted;
#[allow(dead_code)]
pub(crate) const PRIMARY: u32 = DEFAULT_THEME.primary;
#[allow(dead_code)]
pub(crate) const ON_PRIMARY: u32 = DEFAULT_THEME.on_primary;

static CURRENT_THEME: RwLock<Theme> = RwLock::new(DEFAULT_THEME);

pub(crate) fn theme() -> Theme {
    *CURRENT_THEME
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(crate) fn set_theme(theme: Theme) {
    if let Ok(mut current) = CURRENT_THEME.write() {
        *current = theme;
    }
}

#[allow(dead_code)]
pub(crate) fn background() -> u32 {
    theme().background
}

pub(crate) fn surface() -> u32 {
    theme().surface
}

pub(crate) fn surface_high() -> u32 {
    theme().surface_high
}

#[allow(dead_code)]
pub(crate) fn surface_highest() -> u32 {
    theme().surface_highest
}

#[allow(dead_code)]
pub(crate) fn surface_variant() -> u32 {
    theme().surface_variant
}

pub(crate) fn outline() -> u32 {
    theme().outline
}

#[allow(dead_code)]
pub(crate) fn outline_variant() -> u32 {
    theme().outline_variant
}

pub(crate) fn foreground() -> u32 {
    theme().foreground
}

pub(crate) fn muted() -> u32 {
    theme().muted
}

pub(crate) fn primary() -> u32 {
    theme().primary
}

pub(crate) fn on_primary() -> u32 {
    theme().on_primary
}

#[allow(dead_code)]
pub(crate) fn primary_container() -> u32 {
    theme().primary_container
}

#[allow(dead_code)]
pub(crate) fn on_primary_container() -> u32 {
    theme().on_primary_container
}

#[allow(dead_code)]
pub(crate) fn inverse_primary() -> u32 {
    theme().inverse_primary
}

#[allow(dead_code)]
pub(crate) fn secondary() -> u32 {
    theme().secondary
}

#[allow(dead_code)]
pub(crate) fn on_secondary() -> u32 {
    theme().on_secondary
}

#[allow(dead_code)]
pub(crate) fn secondary_container() -> u32 {
    theme().secondary_container
}

#[allow(dead_code)]
pub(crate) fn on_secondary_container() -> u32 {
    theme().on_secondary_container
}

#[allow(dead_code)]
pub(crate) fn tertiary() -> u32 {
    theme().tertiary
}

pub(crate) fn error() -> u32 {
    theme().error
}

#[allow(dead_code)]
pub(crate) fn error_container() -> u32 {
    theme().error_container
}

pub(crate) fn surface_with_opacity(opacity: f32) -> gpui::Rgba {
    let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u32;
    rgba((surface() << 8) | alpha)
}

pub(crate) fn parse_hex(hex: &str) -> Option<u32> {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() >= 6 {
        u32::from_str_radix(&clean[..6], 16).ok()
    } else {
        None
    }
}

#[derive(Debug, Deserialize)]
struct ColorsJson {
    #[serde(default)]
    wallpaper: Option<String>,
    #[serde(default)]
    colors: HashMap<String, String>,
}

pub(crate) fn parse_colors_json(json_str: &str) -> Option<Theme> {
    let parsed: ColorsJson = serde_json::from_str(json_str).ok()?;
    let colors = parsed.colors;

    let get = |key: &str| -> Option<u32> { colors.get(key).and_then(|val| parse_hex(val)) };

    let background = get("background")
        .or_else(|| get("surface"))
        .unwrap_or(DEFAULT_THEME.background);
    let surface = get("surfaceContainer")
        .or_else(|| get("surface"))
        .unwrap_or(DEFAULT_THEME.surface);
    let surface_dim = get("surfaceDim").unwrap_or(DEFAULT_THEME.surface_dim);
    let surface_bright = get("surfaceBright").unwrap_or(DEFAULT_THEME.surface_bright);
    let surface_high = get("surfaceContainerHigh")
        .or_else(|| get("surfaceVariant"))
        .unwrap_or(DEFAULT_THEME.surface_high);
    let surface_highest = get("surfaceContainerHighest").unwrap_or(DEFAULT_THEME.surface_highest);
    let surface_variant = get("surfaceVariant").unwrap_or(DEFAULT_THEME.surface_variant);
    let outline = get("outline").unwrap_or(DEFAULT_THEME.outline);
    let outline_variant = get("outlineVariant").unwrap_or(DEFAULT_THEME.outline_variant);
    let foreground = get("colorOnSurface").unwrap_or(DEFAULT_THEME.foreground);
    let muted = get("colorOnSurfaceVariant").unwrap_or(DEFAULT_THEME.muted);
    let primary = get("primary").unwrap_or(DEFAULT_THEME.primary);
    let on_primary = get("colorOnPrimary").unwrap_or(DEFAULT_THEME.on_primary);
    let primary_container = get("primaryContainer").unwrap_or(DEFAULT_THEME.primary_container);
    let on_primary_container =
        get("colorOnPrimaryContainer").unwrap_or(DEFAULT_THEME.on_primary_container);
    let inverse_primary = get("inversePrimary").unwrap_or(DEFAULT_THEME.inverse_primary);
    let secondary = get("secondary").unwrap_or(DEFAULT_THEME.secondary);
    let on_secondary = get("colorOnSecondary").unwrap_or(DEFAULT_THEME.on_secondary);
    let secondary_container =
        get("secondaryContainer").unwrap_or(DEFAULT_THEME.secondary_container);
    let on_secondary_container =
        get("colorOnSecondaryContainer").unwrap_or(DEFAULT_THEME.on_secondary_container);
    let tertiary = get("tertiary").unwrap_or(DEFAULT_THEME.tertiary);
    let error = get("error").unwrap_or(DEFAULT_THEME.error);
    let error_container = get("errorContainer").unwrap_or(DEFAULT_THEME.error_container);

    Some(Theme {
        background,
        surface,
        surface_dim,
        surface_bright,
        surface_high,
        surface_highest,
        surface_variant,
        outline,
        outline_variant,
        foreground,
        muted,
        primary,
        on_primary,
        primary_container,
        on_primary_container,
        inverse_primary,
        secondary,
        on_secondary,
        secondary_container,
        on_secondary_container,
        tertiary,
        error,
        error_container,
    })
}

pub(crate) fn cache_colors_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(cache_home) = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from) {
        paths.push(cache_home.join("aktyn-quickshell").join("colors.json"));
        paths.push(cache_home.join("aktyn-shell").join("colors.json"));
    }
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        paths.push(
            home.join(".cache")
                .join("aktyn-quickshell")
                .join("colors.json"),
        );
        paths.push(home.join(".cache").join("aktyn-shell").join("colors.json"));
    }
    paths
}

pub(crate) fn load_cached_theme() -> Option<(Theme, Option<String>)> {
    for path in cache_colors_paths() {
        if let Ok(content) = fs::read_to_string(&path)
            && let Some(theme) = parse_colors_json(&content)
        {
            let wallpaper = serde_json::from_str::<ColorsJson>(&content)
                .ok()
                .and_then(|c| c.wallpaper);
            return Some((theme, wallpaper));
        }
    }
    None
}

fn source_color_from_image(image_path: &str) -> Result<Rgb, String> {
    let img = image::open(image_path).map_err(|e| format!("Failed to open image: {e}"))?;
    let rgb = img.to_rgb8();
    let (width, height) = rgb.dimensions();
    // Matches the original script: every 4th pixel in x and y over the full-resolution image.
    let mut pixels: Vec<Rgb> = Vec::new();
    for y in (0..height).step_by(4) {
        for x in (0..width).step_by(4) {
            let p = rgb.get_pixel(x, y);
            pixels.push(Rgb::new(p[0], p[1], p[2]));
        }
    }
    if pixels.is_empty() {
        return Err("Image has no pixels".to_string());
    }
    let result = QuantizerCelebi::quantize(&pixels, 1024);
    let ranked = Score::score(&result.color_to_count, None, None, None);
    ranked
        .first()
        .copied()
        .ok_or_else(|| "Failed to score image colors".to_string())
}

fn scheme_color_entries(scheme: &Scheme) -> Vec<(&'static str, Rgb)> {
    vec![
        ("background", scheme.background),
        ("surface", scheme.surface),
        ("surfaceDim", scheme.surface_dim),
        ("surfaceBright", scheme.surface_bright),
        ("surfaceContainerLowest", scheme.surface_container_lowest),
        ("surfaceContainerLow", scheme.surface_container_low),
        ("surfaceContainer", scheme.surface_container),
        ("surfaceContainerHigh", scheme.surface_container_high),
        ("surfaceContainerHighest", scheme.surface_container_highest),
        ("surfaceVariant", scheme.surface_variant),
        ("outline", scheme.outline),
        ("outlineVariant", scheme.outline_variant),
        ("colorOnSurface", scheme.on_surface),
        ("colorOnSurfaceVariant", scheme.on_surface_variant),
        ("primary", scheme.primary),
        ("colorOnPrimary", scheme.on_primary),
        ("primaryContainer", scheme.primary_container),
        ("colorOnPrimaryContainer", scheme.on_primary_container),
        ("inversePrimary", scheme.inverse_primary),
        ("secondary", scheme.secondary),
        ("colorOnSecondary", scheme.on_secondary),
        ("secondaryContainer", scheme.secondary_container),
        ("colorOnSecondaryContainer", scheme.on_secondary_container),
        ("tertiary", scheme.tertiary),
        ("error", scheme.error),
        ("errorContainer", scheme.error_container),
    ]
}

pub(crate) fn material_colors_json(source: Rgb, wallpaper_path: &str) -> String {
    let scheme = ThemeBuilder::with_source(source)
        .variant(Variant::TonalSpot)
        .build()
        .schemes
        .dark;
    let colors: serde_json::Map<String, serde_json::Value> = scheme_color_entries(&scheme)
        .into_iter()
        .map(|(key, c)| {
            (
                key.to_string(),
                serde_json::Value::String(format!("#{:02x}{:02x}{:02x}", c.red, c.green, c.blue)),
            )
        })
        .collect();
    serde_json::json!({
        "wallpaper": wallpaper_path,
        "colors": colors,
    })
    .to_string()
}

pub(crate) fn generate_and_load_theme(wallpaper_path: &str) -> Result<Theme, String> {
    let source = source_color_from_image(wallpaper_path)?;
    let json = material_colors_json(source, wallpaper_path);
    let theme = parse_colors_json(&json)
        .ok_or_else(|| "Failed to parse generated colors JSON".to_string())?;

    if let Some(cache_path) = cache_colors_paths().into_iter().next() {
        if let Some(parent) = cache_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Err(e) = fs::write(&cache_path, &json) {
            error!(
                "Warning: Could not write colors cache {}: {e}",
                cache_path.display()
            );
        }
    }

    Ok(theme)
}

fn extract_dominant_color(image_path: &str) -> Option<(u8, u8, u8)> {
    let img = image::open(image_path).ok()?;
    let (width, height) = img.dimensions();
    let mut r_sum = 0u64;
    let mut g_sum = 0u64;
    let mut b_sum = 0u64;
    let mut count = 0u64;
    let step = (width.max(height) / 50).max(1);
    for y in (0..height).step_by(step as usize) {
        for x in (0..width).step_by(step as usize) {
            let pixel = img.get_pixel(x, y);
            r_sum += u64::from(pixel[0]);
            g_sum += u64::from(pixel[1]);
            b_sum += u64::from(pixel[2]);
            count += 1;
        }
    }
    if count.checked_div(1).is_some() {
        Some((
            u8::try_from(r_sum / count).unwrap_or(0),
            u8::try_from(g_sum / count).unwrap_or(0),
            u8::try_from(b_sum / count).unwrap_or(0),
        ))
    } else {
        None
    }
}

fn generate_fallback_theme(r: u8, g: u8, b: u8) -> Theme {
    let hsl = rgb_to_hsl(r, g, b);
    let primary_hue = hsl.0;
    let primary = hsl_to_rgb(primary_hue, 0.6, 0.5);
    let on_primary = if f32::from(primary.0) * 0.299
        + f32::from(primary.1) * 0.587
        + f32::from(primary.2) * 0.114
        > 128.0
    {
        0x1a1a2e
    } else {
        0xe4e1e9
    };
    let surface = 0x1f1f25;
    let background = 0x131318;
    Theme {
        background,
        surface,
        surface_dim: background,
        surface_bright: 0x39383f,
        surface_high: 0x2a292f,
        surface_highest: 0x35343a,
        surface_variant: 0x46464f,
        outline: 0x918f9a,
        outline_variant: 0x46464f,
        foreground: 0xe4e1e9,
        muted: 0xc7c5d0,
        primary: rgb_to_u32(primary),
        on_primary,
        primary_container: rgb_to_u32(hsl_to_rgb(primary_hue, 0.4, 0.3)),
        on_primary_container: 0xe0e0ff,
        inverse_primary: rgb_to_u32(hsl_to_rgb(primary_hue, 0.3, 0.4)),
        secondary: rgb_to_u32(hsl_to_rgb((primary_hue + 30.0) % 360.0, 0.3, 0.5)),
        on_secondary: 0x2e2f42,
        secondary_container: rgb_to_u32(hsl_to_rgb((primary_hue + 30.0) % 360.0, 0.2, 0.3)),
        on_secondary_container: 0xe1e0f9,
        tertiary: rgb_to_u32(hsl_to_rgb((primary_hue + 60.0) % 360.0, 0.5, 0.6)),
        error: 0xffb4ab,
        error_container: 0x93000a,
    }
}

#[allow(clippy::many_single_char_names)]
fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let r = f32::from(r) / 255.0;
    let g = f32::from(g) / 255.0;
    let b = f32::from(b) / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let mut h = 0.0;
    if delta != 0.0 {
        if (max - r).abs() < f32::EPSILON {
            h = 60.0 * (((g - b) / delta) % 6.0);
        } else if (max - g).abs() < f32::EPSILON {
            h = 60.0 * (((b - r) / delta) + 2.0);
        } else {
            h = 60.0 * (((r - g) / delta) + 4.0);
        }
    }
    if h < 0.0 {
        h += 360.0;
    }
    let l = f32::midpoint(max, min);
    let s = if delta == 0.0 {
        0.0
    } else {
        delta / (1.0 - (2.0 * l - 1.0).abs())
    };
    (h, s, l)
}

#[allow(clippy::many_single_char_names)]
fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    (
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    )
}

fn rgb_to_u32((r, g, b): (u8, u8, u8)) -> u32 {
    (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)
}

pub(crate) fn sync_theme_with_wallpaper(wallpaper_path: Option<&str>) {
    let wallpaper = wallpaper_path.map(str::trim).filter(|w| !w.is_empty());

    if let Some((cached_theme, cached_wallpaper)) = load_cached_theme() {
        if let Some(req_wp) = wallpaper {
            if cached_wallpaper.as_deref() == Some(req_wp) {
                set_theme(cached_theme);
                return;
            }
        } else {
            set_theme(cached_theme);
            return;
        }
    }

    if let Some(wp) = wallpaper
        && Path::new(wp).exists()
    {
        match generate_and_load_theme(wp) {
            Ok(generated) => {
                set_theme(generated);
                return;
            }
            Err(err) => {
                error!(
                    "Warning: Could not generate Material You colors for {wp}: {err}, using fallback"
                );
                if let Some((r, g, b)) = extract_dominant_color(wp) {
                    let fallback = generate_fallback_theme(r, g, b);
                    set_theme(fallback);
                    return;
                }
            }
        }
    }

    if let Some((cached_theme, _)) = load_cached_theme() {
        set_theme(cached_theme);
    } else {
        set_theme(DEFAULT_THEME);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_hex() {
        assert_eq!(parse_hex("#131318"), Some(0x131318));
        assert_eq!(parse_hex("bfc2ff"), Some(0xbfc2ff));
        assert_eq!(parse_hex("invalid"), None);
    }

    #[test]
    fn test_parse_colors_json() {
        let sample = r##"{
            "wallpaper": "/some/wall.jpg",
            "colors": {
                "surfaceContainer": "#1a1a11",
                "surfaceContainerHigh": "#202016",
                "colorOnSurface": "#e9e6d3",
                "colorOnSurfaceVariant": "#adac9a",
                "primary": "#caca8f",
                "colorOnPrimary": "#414215",
                "outline": "#777666"
            }
        }"##;
        let theme = parse_colors_json(sample).expect("parse sample");
        assert_eq!(theme.surface, 0x1a1a11);
        assert_eq!(theme.surface_high, 0x202016);
        assert_eq!(theme.foreground, 0xe9e6d3);
        assert_eq!(theme.muted, 0xadac9a);
        assert_eq!(theme.primary, 0xcaca8f);
        assert_eq!(theme.on_primary, 0x414215);
        assert_eq!(theme.outline, 0x777666);
    }

    #[test]
    fn test_material_colors_json_roundtrip() {
        let json = material_colors_json(Rgb::new(0x42, 0x85, 0xf4), "/some/wall.jpg");
        let theme = parse_colors_json(&json).expect("parse generated json");
        assert_ne!(theme, DEFAULT_THEME);
        let parsed: ColorsJson = serde_json::from_str(&json).expect("valid json");
        assert_eq!(parsed.wallpaper.as_deref(), Some("/some/wall.jpg"));
        assert!(parsed.colors.contains_key("colorOnSurface"));
    }
}
