// Explore Screen - Moods, genres, new releases

use anyhow::Result;
use std::sync::Arc;
use parking_lot::RwLock;

use crate::api::{YoutubeMusicClient, ShelfSection};
use crate::auth::AuthManager;
use crate::player::Player;
use crate::render::Renderer;
use crate::ui::{FocusManager, FocusKey, Direction, NavAction};
use crate::utils;

pub struct ExploreScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    sections: Vec<ShelfSection>,
    loading: bool,
    error: Option<String>,
    selected_section: usize,
    selected_item: usize,
}

impl ExploreScreen {
    pub fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        Ok(Self {
            focus_manager,
            sections: Vec::new(),
            loading: true,
            error: None,
            selected_section: 0,
            selected_item: 0,
        })
    }
}

impl super::Screen for ExploreScreen {
    fn screen_type(&self) -> super::ScreenType {
        super::ScreenType::Explore
    }

    fn enter(&mut self, sm: &mut super::ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {
        self.loading = true;
        self.error = None;

        let client = client.clone();
        tokio::spawn(async move {
            match client.get_explore().await {
                Ok(response) => {
                    // Update sections
                }
                Err(e) => {
                    // Handle error
                }
            }
        });
    }

    fn exit(&mut self) {}

    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()> {
        Ok(())
    }

    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> {
        let ui = renderer.ui_renderer();
        let gl = &renderer.gl;
        let shader = &renderer.shader;

        // Background
        ui.draw_rect(gl, shader, 340.0, 0.0, 1580.0, 1080.0, utils::YT_BG, 0.0);

        // Title
        ui.draw_text(gl, shader, "Explore", 400.0, 60.0, 64.0, utils::YT_TEXT, "manrope_bold");

        if self.loading {
            ui.draw_text(gl, shader, "Loading…", 1100.0, 540.0, 34.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
        } else if let Some(err) = &self.error {
            ui.draw_text(gl, shader, &format!("Error: {}", err), 400.0, 540.0, 28.0, utils::YT_RED, "manrope_medium");
        } else {
            for (i, section) in self.sections.iter().enumerate() {
                let y = 160.0 + i as f32 * 420.0;
                self.render_shelf(ui, renderer, section, y, i == self.selected_section)?;
            }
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
                if self.selected_section > 0 {
                    self.selected_section -= 1;
                }
                true
            }
            NavAction::Arrow(_, Direction::Down) => {
                if self.selected_section + 1 < self.sections.len() {
                    self.selected_section += 1;
                }
                true
            }
            _ => false,
        }
    }
}

impl ExploreScreen {
    fn render_shelf(&mut self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer, section: &ShelfSection, y: f32, focused: bool) -> Result<()> {
        let gl = &renderer.gl;
        let shader = &renderer.shader;

        ui.draw_rect(gl, shader, 400.0, y, 8.0, 34.0, utils::YT_RED, 4.0);
        ui.draw_text(gl, shader, &section.title, 420.0, y, 34.0, utils::YT_TEXT, "manrope_bold");

        let item_y = y + 50.0;
        for (i, item) in section.items.iter().enumerate().take(6) {
            let x = 400.0 + i as f32 * 340.0;

            let texture = renderer.texture_manager().get_or_load(item.thumbnail_url.as_deref().unwrap_or(""))?;
            ui.draw_rounded_image(gl, shader, texture, x, item_y, 300.0, 300.0, 24.0);

            if focused && i == 0 {
                ui.draw_rect(gl, shader, x - 4.0, item_y - 4.0, 308.0, 308.0, utils::YT_TEXT, 28.0);
                ui.draw_rounded_image(gl, shader, texture, x, item_y, 300.0, 300.0, 24.0);
            }

            ui.draw_text(gl, shader, &item.name, x, item_y + 320.0, 30.0, utils::YT_TEXT, "manrope_bold");
            ui.draw_text(gl, shader, &item.subtitle, x, item_y + 355.0, 24.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
        }

        Ok(())
    }
}