// Search Screen - Search with live suggestions and filters

use anyhow::Result;
use std::sync::Arc;
use parking_lot::RwLock;

use crate::api::{YoutubeMusicClient, SearchResponse, ShelfItem};
use crate::auth::AuthManager;
use crate::player::Player;
use crate::render::Renderer;
use crate::ui::{FocusManager, FocusKey, Direction, NavAction, Component, Container, Button, Rect};
use crate::utils;

pub struct SearchScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    query: String,
    results: Vec<ShelfItem>,
    selected_filter: usize,
    filters: Vec<String>,
    loading: bool,
    searched: bool,
    error: Option<String>,
    suggestions: Vec<String>,
    suggestion_focused: Option<usize>,
    filter_focused: bool,
    result_focused: Option<usize>,
    search_field: Option<Button>,
    suggestion_buttons: Vec<Button>,
    filter_buttons: Vec<Button>,
    result_buttons: Vec<Button>,
    needs_rebuild: bool,
}

impl SearchScreen {
    pub fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        Ok(Self {
            focus_manager,
            query: String::new(),
            results: Vec::new(),
            selected_filter: 0,
            filters: vec!["Songs".to_string(), "Albums".to_string(), "Artists".to_string(), "Playlists".to_string()],
            loading: false,
            searched: false,
            error: None,
            suggestions: Vec::new(),
            suggestion_focused: None,
            filter_focused: false,
            result_focused: None,
            search_field: None,
            suggestion_buttons: Vec::new(),
            filter_buttons: Vec::new(),
            result_buttons: Vec::new(),
            needs_rebuild: true,
        })
    }

    fn rebuild_ui(&mut self) {
        if !self.needs_rebuild {
            return;
        }

        let mut fm = self.focus_manager.write();

        // Search field
        self.search_field = Some(Button::new(&mut *fm, 400.0, 60.0, 1200.0, 100.0, "Search…"));

        // Suggestions
        self.suggestion_buttons.clear();
        for (i, sugg) in self.suggestions.iter().enumerate().take(6) {
            let y = 180.0 + i as f32 * 86.0;
            let mut btn = Button::new(&mut *fm, 400.0, y, 1200.0, 76.0, sugg);
            self.suggestion_buttons.push(btn);
        }

        // Filter chips
        self.filter_buttons.clear();
        for (i, filter) in self.filters.iter().enumerate() {
            let x = 400.0 + i as f32 * 250.0;
            let y = self.suggestions.is_empty() ? 180.0 : 180.0 + self.suggestions.len().min(6) as f32 * 86.0 + 40.0;
            let mut btn = Button::new(&mut *fm, x, y, 220.0, 80.0, filter);
            btn.set_active(i == self.selected_filter);
            self.filter_buttons.push(btn);
        }

        // Results
        self.result_buttons.clear();
        let results_y = 180.0 + self.suggestions.len().min(6) as f32 * 86.0 + 40.0 + 100.0;
        for (i, item) in self.results.iter().enumerate().take(8) {
            let row = i / 4;
            let col = i % 4;
            let x = 400.0 + col as f32 * 380.0;
            let y = results_y + row as f32 * 400.0;
            let mut btn = Button::new(&mut *fm, x, y, 360.0, 360.0, &format!("{}\n{}", item.name, item.subtitle));
            self.result_buttons.push(btn);
        }

        self.needs_rebuild = false;
    }
}

impl super::Screen for SearchScreen {
    fn screen_type(&self) -> super::ScreenType {
        super::ScreenType::Search
    }

    fn enter(&mut self, sm: &mut super::ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {
        self.needs_rebuild = true;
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

        // Search field
        if let Some(btn) = &self.search_field {
            let focused = !self.filter_focused && self.suggestion_focused.is_none() && self.result_focused.is_none();
            let bg = if focused { [1.0, 1.0, 1.0, 1.0] } else { utils::YT_SURFACE };
            let text_color = if focused { utils::YT_BG } else { utils::YT_TEXT };

            ui.draw_rect(gl, shader, 400.0, 60.0, 1200.0, 100.0, bg, 50.0);
            ui.draw_text(gl, shader, if self.query.is_empty() { "Search songs, albums, artists and playlists" } else { &self.query }, 440.0, 82.0, 36.0, text_color, "manrope_medium");
        }

        // Suggestions
        if !self.suggestions.is_empty() {
            for (i, btn) in self.suggestion_buttons.iter().enumerate() {
                let focused = self.suggestion_focused == Some(i);
                let bg = if focused { utils::YT_TEXT } else { utils::YT_SURFACE };
                let text_color = if focused { utils::YT_BG } else { utils::YT_TEXT };

                ui.draw_rect(gl, shader, 400.0, 180.0 + i as f32 * 86.0, 1200.0, 76.0, bg, 38.0);
                ui.draw_text(gl, shader, "🔍 ", 420.0, 190.0 + i as f32 * 86.0, 36.0, utils::YT_TEXT_SECONDARY, "icons");
                ui.draw_text(gl, shader, &self.suggestions[i], 480.0, 190.0 + i as f32 * 86.0, 30.0, text_color, "manrope_medium");
            }
        }

        // Filters
        for (i, btn) in self.filter_buttons.iter().enumerate() {
            let focused = self.filter_focused && i == 0;
            let active = i == self.selected_filter;
            let bg = if focused { utils::YT_TEXT } else if active { utils::YT_RED } else { utils::YT_SURFACE };
            let text_color = if focused || active { utils::YT_BG } else { utils::YT_TEXT };

            let y = self.suggestions.is_empty() ? 180.0 : 180.0 + self.suggestions.len().min(6) as f32 * 86.0 + 40.0;
            ui.draw_rect(gl, shader, 400.0 + i as f32 * 250.0, y, 220.0, 80.0, bg, 40.0);
            ui.draw_text(gl, shader, &self.filters[i], 430.0 + i as f32 * 250.0, y + 20.0, 30.0, text_color, "manrope_bold");
        }

        // Results
        if self.loading {
            ui.draw_text(gl, shader, "Searching…", 1100.0, 540.0, 34.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
        } else if let Some(err) = &self.error {
            ui.draw_text(gl, shader, err, 400.0, 540.0, 28.0, utils::YT_RED, "manrope_medium");
        } else if self.searched && self.results.is_empty() {
            ui.draw_text(gl, shader, &format!("Nothing found for “{}”.", self.query), 400.0, 540.0, 28.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
        } else {
            let results_y = self.suggestions.is_empty() ? 180.0 : 180.0 + self.suggestions.len().min(6) as f32 * 86.0 + 40.0 + 100.0;
            for (i, item) in self.results.iter().enumerate().take(8) {
                let row = i / 4;
                let col = i % 4;
                let x = 400.0 + col as f32 * 380.0;
                let y = results_y + row as f32 * 400.0;

                let texture = renderer.texture_manager().get_or_load(item.thumbnail_url.as_deref().unwrap_or(""))?;
                ui.draw_rounded_image(gl, shader, texture, x, y, 360.0, 360.0, 24.0);

                let focused = self.result_focused == Some(i);
                if focused {
                    ui.draw_rect(gl, shader, x - 4.0, y - 4.0, 368.0, 368.0, utils::YT_TEXT, 28.0);
                    ui.draw_rounded_image(gl, shader, texture, x, y, 360.0, 360.0, 24.0);
                }

                ui.draw_text(gl, shader, &item.name, x, y + 380.0, 30.0, utils::YT_TEXT, "manrope_bold");
                ui.draw_text(gl, shader, &item.subtitle, x, y + 415.0, 24.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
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
                if self.result_focused.is_some() {
                    if let Some(idx) = self.result_focused {
                        if idx >= 4 {
                            self.result_focused = Some(idx - 4);
                        } else {
                            self.result_focused = None;
                            self.filter_focused = true;
                        }
                    }
                } else if self.filter_focused {
                    self.filter_focused = false;
                    self.suggestion_focused = self.suggestions.len().min(6).saturating_sub(1);
                } else if let Some(idx) = self.suggestion_focused {
                    if idx > 0 {
                        self.suggestion_focused = Some(idx - 1);
                    } else {
                        self.suggestion_focused = None;
                        // Focus search field
                    }
                }
                true
            }
            NavAction::Arrow(_, Direction::Down) => {
                if self.suggestion_focused.is_some() {
                    let idx = self.suggestion_focused.unwrap();
                    if idx + 1 < self.suggestions.len().min(6) {
                        self.suggestion_focused = Some(idx + 1);
                    } else {
                        self.suggestion_focused = None;
                        self.filter_focused = true;
                    }
                } else if self.filter_focused {
                    self.filter_focused = false;
                    self.result_focused = Some(0);
                } else if let Some(idx) = self.result_focused {
                    if idx + 4 < self.results.len().min(8) {
                        self.result_focused = Some(idx + 4);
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
                    // Trigger search with new filter
                } else if let Some(idx) = self.result_focused {
                    let row = idx / 4;
                    let col = idx % 4;
                    let new_col = match action {
                        NavAction::Arrow(_, Direction::Left) => {
                            if col > 0 { col - 1 } else { 3 }
                        }
                        _ => (col + 1) % 4,
                    };
                    let new_idx = row * 4 + new_col;
                    if new_idx < self.results.len().min(8) {
                        self.result_focused = Some(new_idx);
                    }
                }
                true
            }
            NavAction::Press(_) => {
                if self.filter_focused {
                    // Already handled by filter change
                } else if let Some(idx) = self.suggestion_focused {
                    if idx < self.suggestions.len() {
                        self.query = self.suggestions[idx].clone();
                        self.search(client).await;
                    }
                } else if let Some(idx) = self.result_focused {
                    if idx < self.results.len() {
                        // Navigate to detail
                        sm.navigate_to(super::ScreenType::Detail, player, client, auth);
                    }
                }
                true
            }
            _ => false,
        }
    }
}

impl SearchScreen {
    async fn search(&mut self, client: &YoutubeMusicClient) {
        self.loading = true;
        self.searched = true;
        self.error = None;
        self.results.clear();
        self.needs_rebuild = true;

        let filter = match self.selected_filter {
            0 => "songs",
            1 => "albums",
            2 => "artists",
            3 => "playlists",
            _ => "songs",
        };

        match client.search(&self.query, filter, 24).await {
            Ok(response) => {
                self.results = response.results;
            }
            Err(e) => {
                self.error = Some(format!("Search failed: {}", e));
            }
        }

        self.loading = false;
        self.needs_rebuild = true;
    }
}