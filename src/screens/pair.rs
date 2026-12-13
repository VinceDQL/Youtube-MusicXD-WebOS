// Pair Screen - Device code OAuth sign-in with QR code

use anyhow::Result;
use std::sync::Arc;
use parking_lot::RwLock;
use tracing::debug;

use crate::api::YoutubeMusicClient;
use crate::auth::{AuthManager, AuthState, DeviceCodeResponse};
use crate::player::Player;
use crate::render::Renderer;
use crate::ui::{FocusManager, FocusKey, Direction, NavAction, Component, Container, Button, Rect};
use crate::utils;

pub struct PairScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    state: PairState,
    device_code_data: Option<DeviceCodeResponse>,
    qr_code: Option<Vec<u8>>,
    error: Option<String>,
    cancel_button: Option<Button>,
    needs_rebuild: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PairState {
    Starting,
    Waiting,
    Done,
    Error,
    Expired,
}

impl PairScreen {
    pub fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        Ok(Self {
            focus_manager,
            state: PairState::Starting,
            device_code_data: None,
            qr_code: None,
            error: None,
            cancel_button: None,
            needs_rebuild: true,
        })
    }

    fn rebuild_ui(&mut self) {
        if !self.needs_rebuild {
            return;
        }

        let mut fm = self.focus_manager.write();
        self.cancel_button = Some(Button::new(&mut *fm, 800.0, 900.0, 320.0, 100.0, "Cancel"));
        self.needs_rebuild = false;
    }
}

impl super::Screen for PairScreen {
    fn screen_type(&self) -> super::ScreenType {
        super::ScreenType::Pair
    }

    fn enter(&mut self, sm: &mut super::ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {
        self.state = PairState::Starting;
        self.error = None;
        self.needs_rebuild = true;

        // Start device code flow
        let auth_spawn = auth.clone();
        let focus_mgr = self.focus_manager.clone();

        tokio::spawn(async move {
            match auth_spawn.start_sign_in().await {
                Ok(data) => {
                    // Generate QR code
                    let qr = auth_spawn.generate_qr_code(&data.verification_url).ok();

                    // Update screen state - would need a channel to communicate back
                    // For now, the screen would poll for status
                }
                Err(e) => {
                    // Handle error
                }
            }
        });

        // Poll for status
        let auth_poll = auth.clone();
        self.start_polling(auth_poll);
    }

    fn exit(&mut self) {}

    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()> {
        self.rebuild_ui();

        // Poll for auth status
        let auth_poll = auth.clone();
        tokio::spawn(async move {
            let status = auth_poll.check_status().await;
            debug!("Pair screen auth status: {:?}", status);
        });

        Ok(())
    }

    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> {

        // Background
        renderer.draw_rect( 340.0, 0.0, 1580.0, 1080.0, utils::YT_BG, 0.0);

        // Title
        renderer.draw_text( "Sign in", 400.0, 60.0, 64.0, utils::YT_TEXT, "manrope_bold");

        let center_x = 340.0 + 1580.0 * 0.5;

        match self.state {
            PairState::Starting => {
                renderer.draw_text( "Asking YouTube for a sign-in code…", center_x - 300.0, 500.0, 34.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
            }
            PairState::Waiting => {
                if let Some(data) = &self.device_code_data {
                    // Instructions
                    renderer.draw_text( "Open this on your phone or computer and enter the code", center_x - 500.0, 200.0, 30.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
                    renderer.draw_text( "— the same sign-in YouTube TV uses.", center_x - 400.0, 250.0, 30.0, utils::YT_TEXT_SECONDARY, "manrope_medium");

                    // QR code
                    let qr_size = 320.0;
                    let qr_x = center_x - qr_size * 0.5 - 200.0;
                    let qr_y = 350.0;

                    if let Some(qr_bytes) = &self.qr_code {
                        // Would render QR code texture
                        // For now, draw placeholder
                        renderer.draw_rect( qr_x, qr_y, qr_size, qr_size, utils::YT_TEXT, 24.0);
                        renderer.draw_text( "QR CODE", qr_x + 100.0, qr_y + 150.0, 26.0, utils::YT_BG, "manrope_bold");
                    } else {
                        renderer.draw_rect( qr_x, qr_y, qr_size, qr_size, utils::YT_SURFACE, 24.0);
                        renderer.draw_text( "Loading…", qr_x + 100.0, qr_y + 150.0, 26.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
                    }

                    // URL and code
                    let side_x = center_x + 50.0;
                    renderer.draw_text( &data.verification_url, side_x, qr_y, 40.0, utils::YT_TEXT, "manrope_bold");

                    renderer.draw_text( "Then enter this code on the page", side_x, qr_y + 80.0, 30.0, utils::YT_TEXT_SECONDARY, "manrope_medium");

                    // User code - large and prominent
                    renderer.draw_rect( side_x, qr_y + 140.0, 400.0, 120.0, utils::YT_SURFACE, 20.0);
                    renderer.draw_text( &data.user_code, side_x + 50.0, qr_y + 170.0, 84.0, utils::YT_TEXT, "manrope_bold");

                    // Waiting indicator
                    let dots = ".".repeat((std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() % 4) as usize);
                    renderer.draw_text( &format!("Waiting for you to finish{}", dots), center_x - 200.0, qr_y + 300.0, 30.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
                }
            }
            PairState::Done => {
                renderer.draw_text( "Signed in successfully!", center_x - 200.0, 500.0, 44.0, utils::YT_GREEN, "manrope_bold");
                renderer.draw_text( "You can now close this screen.", center_x - 180.0, 560.0, 28.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
            }
            PairState::Error => {
                if let Some(err) = &self.error {
                    renderer.draw_text( err, center_x - 400.0, 500.0, 28.0, utils::YT_RED, "manrope_medium");
                }
            }
            PairState::Expired => {
                renderer.draw_text( "Sign-in expired or was cancelled.", center_x - 300.0, 500.0, 28.0, utils::YT_RED, "manrope_medium");
                renderer.draw_text( "Press Back and try again.", center_x - 200.0, 560.0, 28.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
            }
        }

        // Cancel button
        if let Some(btn) = &self.cancel_button {
            let focused = false; // Would track focus
            let bg = if focused { utils::YT_TEXT } else { utils::YT_SURFACE };
            let text_color = if focused { utils::YT_BG } else { utils::YT_TEXT };

            renderer.draw_rect( 800.0, 900.0, 320.0, 100.0, bg, 50.0);
            renderer.draw_text( "Cancel", 880.0, 928.0, 32.0, text_color, "manrope_bold");
        }

        Ok(())
    }

    fn handle_input(&mut self, action: NavAction, sm: &mut super::ScreenManager, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool {
        match action {
            NavAction::Press(key) => {
                if let Some(btn) = &self.cancel_button {
                    if btn.focus_key() == key {
                        let auth_clone = auth.clone();
                        tokio::spawn(async move {
                            let _ = auth_clone.cancel().await;
                        });
                        sm.go_back(player, client, auth);
                        return true;
                    }
                }
            }
            NavAction::Back => {
                let auth_clone = auth.clone();
                tokio::spawn(async move {
                    let _ = auth_clone.cancel().await;
                });
                sm.go_back(player, client, auth);
                return true;
            }
            _ => {}
        }
        false
    }
}

impl PairScreen {
    fn start_polling(&self, auth: AuthManager) {
        // Polling would be done in update()
    }
}