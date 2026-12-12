// YouTube Music XD - Native webOS TV App
// A complete rewrite in Rust with ByTune-style UI

#![warn(missing_docs)]
#![warn(clippy::all)]

pub mod api;
pub mod auth;
pub mod local;
pub mod player;
pub mod render;
pub mod screens;
pub mod ui;
pub mod utils;

use anyhow::Result;

/// Application version
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Application name
pub const APP_NAME: &str = "YouTube Music XD";

/// Default screen resolution for webOS TV
pub const DEFAULT_WIDTH: u32 = 1920;
pub const DEFAULT_HEIGHT: u32 = 1080;

/// Target frame rate
pub const TARGET_FPS: u32 = 60;

/// Initialize the application
pub fn init() -> Result<()> {
    utils::init_logging();
    tracing::info!("{} v{} starting...", APP_NAME, VERSION);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version() {
        assert!(!VERSION.is_empty());
    }

    #[test]
    fn test_format_duration() {
        assert_eq!(utils::format_duration(std::time::Duration::from_secs(65)), "1:05");
        assert_eq!(utils::format_duration(std::time::Duration::from_secs(3661)), "61:01");
    }
}