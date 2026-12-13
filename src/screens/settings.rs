// Settings Screen - Proxy configuration, account, audio quality

use anyhow::Result;
use std::sync::Arc;
use parking_lot::RwLock;
use tracing::debug;

use crate::api::YoutubeMusicClient;
use crate::auth::AuthManager;
use crate::player::Player;
use crate::render::Renderer;
use crate::ui::{FocusManager, FocusKey, Direction, NavAction, Component, Container, Button, Rect};
use crate::utils;

pub struct SettingsScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    proxy_url: String,
    proxy_url_editing: bool,
    audio_quality: usize, // 0 = normal, 1 = lossless
    connection_status: String,
    signed_in: bool,
    error: Option<String>,
    focused_element: SettingsFocus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsFocus {
    ProxyField,
    SaveProxy,
    UseLocal,
    SignIn,
    SignOut,
    AudioQuality,
}

impl SettingsScreen {
    pub fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        Ok(Self {
            focus_manager,
            proxy_url: String::new(),
            proxy_url_editing: false,
            audio_quality: 0,
            connection_status: String::new(),
            signed_in: false,
            error: None,
            focused_element: SettingsFocus::ProxyField,
        })
    }
}

impl super::Screen for SettingsScreen {
    fn screen_type(&self) -> super::ScreenType {
        super::ScreenType::Settings
    }

    fn enter(&mut self, sm: &mut super::ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {
        let auth = auth.clone();
        tokio::spawn(async move {
            let signed = auth.get_tokens().await.is_some();
            debug!("Settings enter: signed in = {}", signed);
        });

        // Check service health if using local
        // Would call health endpoint
    }

    fn exit(&mut self) {}

    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()> {
        Ok(())
    }

    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> {

        // Background
        renderer.draw_rect( 340.0, 0.0, 1580.0, 1080.0, utils::YT_BG, 0.0);

        // Title
        renderer.draw_text( "Settings", 400.0, 60.0, 64.0, utils::YT_TEXT, "manrope_bold");

        let mut y = 160.0;

        // Account section
        renderer.draw_text( "Account", 400.0, y, 36.0, utils::YT_TEXT, "manrope_bold");
        y += 60.0;

        if self.signed_in {
            renderer.draw_text( "You're signed in. Your Library is in the menu.", 400.0, y, 26.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
            y += 50.0;

            // Sign out button
            let focused = matches!(self.focused_element, SettingsFocus::SignOut);
            let bg = if focused { utils::YT_TEXT } else { utils::YT_SURFACE };
            let text_color = if focused { utils::YT_BG } else { utils::YT_TEXT };

            renderer.draw_rect( 400.0, y, 360.0, 100.0, bg, 50.0);
            renderer.draw_text( "Sign out", 460.0, y + 28.0, 32.0, text_color, "manrope_bold");
            y += 150.0;
        } else {
            renderer.draw_text( "Sign in to play your playlists and liked songs.", 400.0, y, 26.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
            y += 50.0;

            let focused = matches!(self.focused_element, SettingsFocus::SignIn);
            let bg = if focused { utils::YT_TEXT } else { utils::YT_RED };
            let text_color = if focused { utils::YT_BG } else { utils::YT_TEXT };

            renderer.draw_rect( 400.0, y, 400.0, 100.0, bg, 50.0);
            renderer.draw_text( "Sign in to YouTube Music", 460.0, y + 28.0, 32.0, text_color, "manrope_bold");
            y += 150.0;
        }

        // Connection section
        renderer.draw_text( "Connection", 400.0, y, 36.0, utils::YT_TEXT, "manrope_bold");
        y += 60.0;

        if !self.connection_status.is_empty() {
            renderer.draw_text( &self.connection_status, 400.0, y, 26.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
            y += 50.0;
        }

        renderer.draw_text( "Run the proxy on a computer on this network, then enter the address it prints when it starts.", 400.0, y, 26.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
        y += 50.0;

        // Proxy URL field
        let focused = matches!(self.focused_element, SettingsFocus::ProxyField) && self.proxy_url_editing;
        let bg = if focused { utils::YT_TEXT } else { utils::YT_SURFACE };
        let text_color = if focused { utils::YT_BG } else { utils::YT_TEXT };

        renderer.draw_rect( 400.0, y, 800.0, 100.0, bg, 50.0);
        let placeholder = "http://192.168.1.20:3000";
        let display_text = if self.proxy_url.is_empty() && !focused { placeholder } else { &self.proxy_url };
        renderer.draw_text( display_text, 440.0, y + 22.0, 36.0, text_color, "manrope_medium");
        y += 150.0;

        // Save proxy button
        let focused = matches!(self.focused_element, SettingsFocus::SaveProxy);
        let bg = if focused { utils::YT_TEXT } else { utils::YT_RED };
        let text_color = if focused { utils::YT_BG } else { utils::YT_TEXT };

        renderer.draw_rect( 400.0, y, 400.0, 100.0, bg, 50.0);
        renderer.draw_text( "Save and connect", 460.0, y + 28.0, 32.0, text_color, "manrope_bold");
        y += 150.0;

        // Use TV local
        renderer.draw_text( "No other computer? Run everything on this TV instead (experimental, needs webOS 24 or newer).", 400.0, y, 26.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
        y += 50.0;

        let focused = matches!(self.focused_element, SettingsFocus::UseLocal);
        let bg = if focused { utils::YT_TEXT } else { utils::YT_SURFACE };
        let text_color = if focused { utils::YT_BG } else { utils::YT_TEXT };

        renderer.draw_rect( 400.0, y, 400.0, 100.0, bg, 50.0);
        renderer.draw_text( "Use this TV (experimental)", 460.0, y + 28.0, 32.0, text_color, "manrope_bold");
        y += 150.0;

        // Audio Quality
        renderer.draw_text( "Audio Quality", 400.0, y, 36.0, utils::YT_TEXT, "manrope_bold");
        y += 60.0;

        let qualities = ["Normal (128kbps AAC)", "Lossless (Opus 160kbps)"];
        for (i, q) in qualities.iter().enumerate() {
            let focused = matches!(self.focused_element, SettingsFocus::AudioQuality) && i == 0;
            let active = i == self.audio_quality;
            let bg = if focused { utils::YT_TEXT } else if active { utils::YT_RED } else { utils::YT_SURFACE };
            let text_color = if focused || active { utils::YT_BG } else { utils::YT_TEXT };

            renderer.draw_rect( 400.0, y, 600.0, 80.0, bg, 40.0);
            renderer.draw_text( q, 440.0, y + 20.0, 30.0, text_color, "manrope_bold");

            if active {
                renderer.draw_text( "✓", 950.0, y + 20.0, 30.0, utils::YT_RED, "manrope_bold");
            }

            y += 100.0;
        }

        // Error message
        if let Some(err) = &self.error {
            renderer.draw_text( err, 400.0, y + 50.0, 28.0, utils::YT_RED, "manrope_medium");
        }

        Ok(())
    }

    fn handle_input(&mut self, action: NavAction, sm: &mut super::ScreenManager, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool {
        match action {
            NavAction::Arrow(_, Direction::Left) => {
                sm.navigate_to(super::ScreenType::Home, player, client, auth);
                true
            }
            NavAction::Arrow(_, Direction::Up) => {
                self.focused_element = match self.focused_element {
                    SettingsFocus::ProxyField => SettingsFocus::SignOut,
                    SettingsFocus::SaveProxy => SettingsFocus::ProxyField,
                    SettingsFocus::UseLocal => SettingsFocus::SaveProxy,
                    SettingsFocus::SignIn => SettingsFocus::UseLocal,
                    SettingsFocus::SignOut => SettingsFocus::UseLocal,
                    SettingsFocus::AudioQuality => SettingsFocus::UseLocal,
                };
                true
            }
            NavAction::Arrow(_, Direction::Down) => {
                self.focused_element = match self.focused_element {
                    SettingsFocus::SignOut => SettingsFocus::ProxyField,
                    SettingsFocus::SignIn => SettingsFocus::UseLocal,
                    SettingsFocus::ProxyField => SettingsFocus::SaveProxy,
                    SettingsFocus::SaveProxy => SettingsFocus::UseLocal,
                    SettingsFocus::UseLocal => SettingsFocus::AudioQuality,
                    SettingsFocus::AudioQuality => SettingsFocus::AudioQuality,
                };
                true
            }
            NavAction::Arrow(_, Direction::Left) | NavAction::Arrow(_, Direction::Right) => {
                if matches!(self.focused_element, SettingsFocus::AudioQuality) {
                    self.audio_quality = 1 - self.audio_quality;
                    true
                } else {
                    false
                }
            }
            NavAction::Press(_) => {
                match self.focused_element {
                    SettingsFocus::ProxyField => {
                        self.proxy_url_editing = true;
                        true
                    }
                    SettingsFocus::SaveProxy => {
                        // Save proxy and test connection
                        self.proxy_url_editing = false;
                        true
                    }
                    SettingsFocus::UseLocal => {
                        // Switch to local mode
                        true
                    }
                    SettingsFocus::SignIn => {
                        sm.navigate_to(super::ScreenType::Pair, player, client, auth);
                        true
                    }
                    SettingsFocus::SignOut => {
                        let auth = auth.clone();
                        tokio::spawn(async move {
                            let _ = auth.sign_out().await;
                        });
                        self.signed_in = false;
                        true
                    }
                    SettingsFocus::AudioQuality => {
                        self.audio_quality = 1 - self.audio_quality;
                        true
                    }
                }
            }
            _ => false,
        }
    }
}