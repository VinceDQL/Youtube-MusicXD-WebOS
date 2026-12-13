// Utility functions and helpers

use std::time::Duration;

pub fn format_duration(duration: Duration) -> String {
    let secs = duration.as_secs();
    let mins = secs / 60;
    let secs = secs % 60;
    format!("{}:{:02}", mins, secs)
}

pub fn format_duration_full(duration: Duration) -> String {
    let secs = duration.as_secs();
    let hours = secs / 3600;
    let mins = (secs % 3600) / 60;
    let secs = secs % 60;

    if hours > 0 {
        format!("{}:{:02}:{:02}", hours, mins, secs)
    } else {
        format!("{}:{:02}", mins, secs)
    }
}

pub fn parse_duration(s: &str) -> Option<Duration> {
    let parts: Vec<&str> = s.split(':').collect();
    match parts.len() {
        2 => {
            let mins: u64 = parts[0].parse().ok()?;
            let secs: u64 = parts[1].parse().ok()?;
            Some(Duration::from_secs(mins * 60 + secs))
        }
        3 => {
            let hours: u64 = parts[0].parse().ok()?;
            let mins: u64 = parts[1].parse().ok()?;
            let secs: u64 = parts[2].parse().ok()?;
            Some(Duration::from_secs(hours * 3600 + mins * 60 + secs))
        }
        _ => None,
    }
}

pub fn clamp<T: PartialOrd>(value: T, min: T, max: T) -> T {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// Color utilities
pub fn hex_to_rgb(hex: &str) -> Option<[f32; 3]> {
    let hex = hex.trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }

    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;

    Some([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0])
}

pub fn rgb_to_hex(rgb: [f32; 3]) -> String {
    let r = (rgb[0].clamp(0.0, 1.0) * 255.0) as u8;
    let g = (rgb[1].clamp(0.0, 1.0) * 255.0) as u8;
    let b = (rgb[2].clamp(0.0, 1.0) * 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", r, g, b)
}

// YouTube-style color palette (RGBA)
pub const YT_RED: [f32; 4] = [1.0, 0.0, 0.2, 1.0];
pub const YT_RED_DARK: [f32; 4] = [0.8, 0.0, 0.15, 1.0];
pub const YT_ORANGE: [f32; 4] = [1.0, 0.59, 0.0, 1.0];
pub const YT_PURPLE: [f32; 4] = [0.38, 0.31, 1.0, 1.0];
pub const YT_GREEN: [f32; 4] = [0.0, 0.63, 0.47, 1.0];
pub const YT_BG: [f32; 4] = [0.04, 0.04, 0.06, 1.0];
pub const YT_SURFACE: [f32; 4] = [0.1, 0.1, 0.15, 1.0];
pub const YT_TEXT: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
pub const YT_TEXT_SECONDARY: [f32; 4] = [0.66, 0.67, 0.74, 1.0];
pub const YT_TEXT_MUTED: [f32; 4] = [0.4, 0.4, 0.5, 1.0];
pub const YT_BORDER: [f32; 4] = [0.2, 0.2, 0.25, 1.0];

// Easing functions
pub fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

pub fn ease_in_out_cubic(t: f32) -> f32 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

pub fn ease_out_elastic(t: f32) -> f32 {
    const C4: f32 = (2.0 * std::f32::consts::PI) / 3.0;
    if t == 0.0 {
        0.0
    } else if t == 1.0 {
        1.0
    } else {
        2.0_f32.powf(-10.0 * t) * ((t * 10.0 - 0.75) * C4).sin() + 1.0
    }
}

// Async utilities
pub async fn timeout_after<F, T>(duration: Duration, future: F) -> Result<T, &'static str>
where
    F: std::future::Future<Output = T>,
{
    tokio::select! {
        result = future => Ok(result),
        _ = tokio::time::sleep(duration) => Err("timeout"),
    }
}

pub async fn retry_with_backoff<F, Fut, T, E>(mut f: F, max_retries: u32, base_delay: Duration) -> Result<T, E>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, E>>,
    E: std::fmt::Debug,
{
    let mut delay = base_delay;

    for attempt in 0..=max_retries {
        match f().await {
            Ok(result) => return Ok(result),
            Err(e) => {
                if attempt == max_retries {
                    return Err(e);
                }
                tokio::time::sleep(delay).await;
                delay *= 2;
            }
        }
    }

    unreachable!()
}

// String utilities
pub fn truncate(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        format!("{}…", &s[..max_len.saturating_sub(1)])
    }
}

pub fn truncate_with_suffix(s: &str, max_len: usize, suffix: &str) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        let keep = max_len.saturating_sub(suffix.len());
        format!("{}{}", &s[..keep], suffix)
    }
}

// File utilities
pub fn get_file_size(path: &std::path::Path) -> Option<u64> {
    std::fs::metadata(path).ok()?.len().into()
}

pub fn ensure_dir(path: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(path)
}

// Platform detection
#[cfg(target_os = "linux")]
pub fn is_webos_tv() -> bool {
    // Check for webOS-specific files or environment
    std::path::Path::new("/etc/webos-device").exists()
        || std::env::var("WEBOS_TV").is_ok()
}

#[cfg(not(target_os = "linux"))]
pub fn is_webos_tv() -> bool {
    false
}

// Logging initialization
pub fn init_logging() {
    use tracing_subscriber::{fmt, EnvFilter};

    fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .with_target(false)
        .with_thread_ids(false)
        .with_file(false)
        .with_line_number(false)
        .init();
}