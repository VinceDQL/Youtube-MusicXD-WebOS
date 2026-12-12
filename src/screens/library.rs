// Library Screen - User's playlists, liked songs, albums, artists

use anyhow::Result;
use std::sync::Arc;
use parking_lot::RwLock;

use crate::api::{YoutubeMusicClient, ShelfSection, ShelfItem};
use crate::auth::AuthManager;
use crate::player::Player;
use crate::render::Renderer;
use crate::ui::{FocusManager, FocusKey, Direction, NavAction, Component, Container, Button, Rect};
use crate::utils;

pub struct LibraryScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    sections: Vec<ShelfSection>,
    filters: Vec<String>,
    selected_filter: usize,
    signed_in: bool,
    loading: bool,
    error: Option<String>,
    filter_focused: bool,
    shelf_focused: Option<(usize, usize)>,
    filter_buttons: Vec<Button>,
    needs_rebuild: bool,
}

impl LibraryScreen {
    pub fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        Ok(Self {
            focus_manager,
            sections: Vec::new(),
            filters: vec!["All".to_string(), "Playlists".to_string(), "Albums".to_string(), "Artists".to_string(), "Songs".to_string()],
            selected_filter: 0,
            signed_in: false,
            loading: true,
            error: None,
            filter_focused: false,
            shelf_focused: None,
            filter_buttons: Vec::new(),
            needs_rebuild: true,
        })
    }

    fn rebuild_ui(&mut self) {
        if !self.needs_rebuild {
            return;
        }

        let mut fm = self.focus_manager.write();
        self.filter_buttons.clear();

        let y = 140.0;
        for (i, filter) in self.filters.iter().enumerate() {
            let x = 400.0 + i as f32 * 200.0;
            let mut btn = Button::new(&mut *fm, x, y, 180.0, 80.0, filter);
            btn.set_active(i == self.selected_filter);
            self.filter_buttons.push(btn);
        }

        self.needs_rebuild = false;
    }
}

impl super::Screen for LibraryScreen {
    fn screen_type(&self) -> super::ScreenType {
        super::ScreenType::Library
    }

    fn enter(&mut self, sm: &mut super::ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {
        self.needs_rebuild = true;
        self.signed_in = auth.get_tokens().await.is_some();

        if self.signed_in {
            self.loading = true;
            let client = client.clone();
            tokio::spawn(async move {
                // Load library data
            });
        }
    }

    fn exit(&mut self) {}

    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()> {
        self.rebuild_ui();
        Ok(())
    }

    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> {
        let ui = renderer.ui_renderer();
        let gl = &renderer.gl;
        let shader = &renderer.shader;

        // Background
        ui.draw_rect(gl, shader, 340.0, 0.0, 1580.0, 1080.0, utils::YT_BG, 0.0);

        // Title
        ui.draw_text(gl, shader, "Library", 400.0, 60.0, 64.0, utils::YT_TEXT, "manrope_bold");

        if !self.signed_in {
            // Sign in prompt
            ui.draw_text(gl, shader, "Sign in to play your playlists, liked songs, albums and artists on this TV.", 400.0, 200.0, 28.0, utils::YT_TEXT_SECONDARY, "manrope_medium");

            let btn_w = 400.0;
            let btn_h = 100.0;
            let btn_x = 400.0;
            let btn_y = 300.0;

            let bg = if self.filter_focused { utils::YT_TEXT } else { utils::YT_RED };
            let text_color = if self.filter_focused { utils::YT_BG } else { utils::YT_TEXT };

            ui.draw_rect(gl, shader, btn_x, btn_y, btn_w, btn_h, bg, 50.0);
            ui.draw_text(gl, shader, "Sign in to YouTube Music", btn_x + 60.0, btn_y + 28.0, 32.0, text_color, "manrope_bold");
        } else {
            // Filters
            for (i, btn) in self.filter_buttons.iter().enumerate() {
                let focused = self.filter_focused && i == 0;
                let active = i == self.selected_filter;
                let bg = if focused { utils::YT_TEXT } else if active { utils::YT_RED } else { utils::YT_SURFACE };
                let text_color = if focused || active { utils::YT_BG } else { utils::YT_TEXT };

                let x = 400.0 + i as f32 * 200.0;
                ui.draw_rect(gl, shader, x, 140.0, 180.0, 80.0, bg, 40.0);
                ui.draw_text(gl, shader, &self.filters[i], x + 20.0, 160.0, 30.0, text_color, "manrope_bold");
            }

            // Content
            if self.loading {
                ui.draw_text(gl, shader, "Loading…", 1100.0, 540.0, 34.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
            } else if let Some(err) = &self.error {
                ui.draw_text(gl, shader, &format!("Couldn't load your library: {}", err), 400.0, 300.0, 28.0, utils::YT_RED, "manrope_medium");
                ui.draw_text(gl, shader, "If you signed in a while ago, your sign-in may have expired.", 400.0, 350.0, 24.0, utils::YT_TEXT_SECONDARY, "manrope_medium");

                let btn_w = 300.0;
                let btn_h = 80.0;
                let btn_x = 400.0;
                let btn_y = 420.0;

                ui.draw_rect(gl, shader, btn_x, btn_y, btn_w, btn_h, utils::YT_RED, 40.0);
                ui.draw_text(gl, shader, "Sign in again", btn_x + 40.0, btn_y + 20.0, 30.0, utils::YT_TEXT, "manrope_bold");
            } else if self.sections.is_empty() {
                ui.draw_text(gl, shader, "Nothing here yet.", 400.0, 540.0, 28.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
            } else {
                for (i, section) in self.sections.iter().enumerate() {
                    let y = 260.0 + i as f32 * 420.0;
                    let focused = self.shelf_focused == Some((i, 0));
                    self.render_shelf(ui, renderer, section, y, focused, i)?;
                }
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
                if self.shelf_focused.is_some() {
                    let (section_idx, _) = self.shelf_focused.unwrap();
                    if section_idx > 0 {
                        self.shelf_focused = Some((section_idx - 1, 0));
                    } else {
                        self.shelf_focused = None;
                        self.filter_focused = true;
                    }
                } else if self.filter_focused {
                    // Stay on filters
                }
                true
            }
            NavAction::Arrow(_, Direction::Down) => {
                if self.filter_focused {
                    self.filter_focused = false;
                    self.shelf_focused = Some((0, 0));
                } else if let Some((section_idx, _)) = self.shelf_focused {
                    if section_idx + 1 < self.sections.len() {
                        self.shelf_focused = Some((section_idx + 1, 0));
                    }
                }
                true
            }
            NavAction::Arrow(_, Direction::Left) | NavAction::Arrow(_, Direction::Right) => {
                if self.filter_focused {
                    let new = match action {
                        NavAction::Arrow(_, Direction::Left) => {
                            if self.selected_filter > 0 { self.selected_filter - 1 } else { self.filters.len() - 1 }
                        }
                        _ => (self.selected_filter + 1) % self.filters.len(),
                    };
                    self.selected_filter = new;
                    self.needs_rebuild = true;
                }
                true
            }
            NavAction::Press(_) => {
                if self.filter_focused {
                    // Filter changed
                } else if self.shelf_focused.is_some() {
                    // Navigate to detail
                    sm.navigate_to(super::ScreenType::Detail, player, client, auth);
                } else if !self.signed_in {
                    sm.navigate_to(super::ScreenType::Pair, player, client, auth);
                }
                true
            }
            _ => false,
        }
    }
}

impl LibraryScreen {
    fn render_shelf(&mut self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer, section: &ShelfSection, y: f32, focused: bool, section_idx: usize) -> Result<()> {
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