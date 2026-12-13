// Home Screen - Dashboard with shelves and quick access tiles

use anyhow::Result;
use std::collections::HashMap;
use std::sync::Arc;
use parking_lot::RwLock;
use tokio::sync::mpsc;
use tracing::{debug, info, warn};
use chrono::{Datelike, Local};

use crate::api::{YoutubeMusicClient, HomeResponse, ShelfSection, ShelfItem, Track};
use crate::auth::AuthManager;
use crate::player::Player;
use crate::render::Renderer;
use crate::ui::{FocusManager, FocusKey, Direction, NavAction, Component, Container, Button, Rect};

pub struct HomeScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    sections: Vec<ShelfSection>,
    loading: bool,
    error: Option<String>,
    selected_section: usize,
    selected_item: usize,
    sidebar_focused: bool,
    quick_tile_focused: Option<usize>,
    shelf_focused: Option<(usize, usize)>, // (section_idx, item_idx)
    container: Container,
    sidebar_buttons: Vec<Button>,
    quick_tiles: Vec<Button>,
    needs_ui_rebuild: bool,
}

impl HomeScreen {
    pub fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        let container = {
            let mut fm = focus_manager.write();
            Container::new(&mut *fm, 0.0, 0.0, 1920.0, 1080.0)
        };

        // Pre-create sidebar buttons
        let nav_items = [
            ("Home", true),
            ("Explore", false),
            ("Search", false),
            ("Library", false),
            ("USB Music", false),
            ("Settings", false),
        ];

        let mut sidebar_buttons = Vec::new();
        for (i, (label, active)) in nav_items.iter().enumerate() {
            let y = 140.0 + i as f32 * 92.0;
            let mut fm = focus_manager.write();
            let mut btn = Button::new(&mut *fm, 20.0, y, 300.0, 84.0, label);
            btn.set_active(*active);
            sidebar_buttons.push(btn);
        }

        // Quick access tiles
        let tiles = [
            ("Search", "Find any song"),
            ("Library", "Your playlists and likes"),
            ("USB Music", "Play your own files"),
            ("Explore", "New music and moods"),
        ];

        let mut quick_tiles = Vec::new();
        for (i, (label, sub)) in tiles.iter().enumerate() {
            let x = 60.0 + i as f32 * 460.0;
            let y = 160.0;
            let mut fm = focus_manager.write();
            let mut btn = Button::new(&mut *fm, x, y, 420.0, 120.0, &format!("{}\n{}", label, sub));
            quick_tiles.push(btn);
        }

        Ok(Self {
            focus_manager,
            sections: Vec::new(),
            loading: true,
            error: None,
            selected_section: 0,
            selected_item: 0,
            sidebar_focused: false,
            quick_tile_focused: None,
            shelf_focused: None,
            container,
            sidebar_buttons,
            quick_tiles,
            needs_ui_rebuild: true,
        })
    }

    fn rebuild_ui(&mut self) {
        if !self.needs_ui_rebuild {
            return;
        }

        let mut fm = self.focus_manager.write();
        self.container = Container::new(&mut *fm, 0.0, 0.0, 1920.0, 1080.0);

        // Recreate sidebar buttons with current focus state
        self.sidebar_buttons.clear();
        let nav_items = [
            ("Home", true),
            ("Explore", false),
            ("Search", false),
            ("Library", false),
            ("USB Music", false),
            ("Settings", false),
        ];

        for (i, (label, active)) in nav_items.iter().enumerate() {
            let y = 140.0 + i as f32 * 92.0;
            let mut btn = Button::new(&mut *fm, 20.0, y, 300.0, 84.0, label);
            btn.set_active(*active);
            self.sidebar_buttons.push(btn);
        }

        // Recreate quick tiles
        self.quick_tiles.clear();
        let tiles = [
            ("Search", "Find any song"),
            ("Library", "Your playlists and likes"),
            ("USB Music", "Play your own files"),
            ("Explore", "New music and moods"),
        ];

        for (i, (label, sub)) in tiles.iter().enumerate() {
            let x = 60.0 + i as f32 * 460.0;
            let y = 160.0;
            let mut btn = Button::new(&mut *fm, x, y, 420.0, 120.0, &format!("{}\n{}", label, sub));
            self.quick_tiles.push(btn);
        }

        self.needs_ui_rebuild = false;
    }
}

impl super::Screen for HomeScreen {
    fn screen_type(&self) -> super::ScreenType {
        super::ScreenType::Home
    }

    fn enter(&mut self, sm: &mut super::ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {
        info!("Entering Home screen");
        self.loading = true;
        self.error = None;
        self.needs_ui_rebuild = true;

        // Load home data asynchronously
        let client = client.clone();
        let focus_mgr = self.focus_manager.clone();

        tokio::spawn(async move {
            match client.get_home().await {
                Ok(response) => {
                    // In a real implementation, send response back via channel
                    debug!("Home data loaded: {} sections", response.sections.len());
                }
                Err(e) => {
                    warn!("Failed to load home: {}", e);
                }
            }
        });
    }

    fn exit(&mut self) {
        // Clean up
    }

    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()> {
        self.rebuild_ui();
        Ok(())
    }

    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> {

        // Draw background gradient
        renderer.draw_rect( 0.0, 0.0, 1920.0, 1080.0, crate::utils::YT_BG, 0.0);

        // Draw sidebar
        self.render_sidebar(renderer, player)?;

        // Draw main content area
        let main_x = 340.0;
        let main_w = 1920.0 - 340.0;

        // Greeting
        let hour = chrono::Timelike::hour(&Local::now());
        let greeting = if hour < 5 { "Good night" } else if hour < 12 { "Good morning" } else if hour < 18 { "Good afternoon" } else { "Good evening" };
        renderer.draw_text( greeting, main_x + 60.0, 60.0, 64.0, crate::utils::YT_TEXT, "manrope_bold");

        // Resume playback button if playing
        if let Some(track) = player.current_track() {
            let resume_y = 140.0;
            let texture = renderer.load_texture(&track.thumbnail_url)?;

            renderer.draw_rect( main_x + 60.0, resume_y, 800.0, 104.0, crate::utils::YT_SURFACE, 52.0);
            renderer.draw_rounded_image( texture, main_x + 72.0, resume_y + 12.0, 80.0, 80.0, 40.0);
            renderer.draw_text( &track.name, main_x + 170.0, resume_y + 20.0, 27.0, crate::utils::YT_TEXT, "manrope_bold");
            renderer.draw_text( if player.is_playing() { "Now playing" } else { "Resume" }, main_x + 170.0, resume_y + 55.0, 20.0, crate::utils::YT_ORANGE, "manrope_bold");
            renderer.draw_text( &track.artist, main_x + 170.0, resume_y + 55.0, 20.0, crate::utils::YT_TEXT_SECONDARY, "manrope_medium");

            let play_icon = if player.is_playing() { "⏸" } else { "▶" };
            renderer.draw_text( play_icon, main_x + 780.0, resume_y + 30.0, 44.0, crate::utils::YT_TEXT, "icons");
        }

        // Quick access tiles
        self.render_quick_tiles(renderer)?;

        // Shelves
        let shelf_start_y = if player.current_track().is_some() { 380.0 } else { 300.0 };
        let shelf_focused = self.shelf_focused;
        let sections = self.sections.clone();
        for (i, section) in sections.iter().enumerate() {
            let y = shelf_start_y + i as f32 * 420.0;
            let focused = shelf_focused == Some((i, 0));
            self.render_shelf(renderer, section, y, focused, i)?;
        }

        // Loading/error states
        if self.loading {
            renderer.draw_text( "Loading…", main_x + main_w * 0.5 - 60.0, 540.0, 34.0, crate::utils::YT_TEXT_SECONDARY, "manrope_medium");
        } else if let Some(err) = &self.error {
            renderer.draw_text( &format!("Error: {}", err), main_x + 60.0, 540.0, 28.0, crate::utils::YT_RED, "manrope_medium");
        } else if self.sections.is_empty() {
            renderer.draw_text( "Nothing to show here yet.", main_x + 60.0, 540.0, 28.0, crate::utils::YT_TEXT_SECONDARY, "manrope_medium");
        }

        Ok(())
    }

    fn handle_input(&mut self, action: NavAction, sm: &mut super::ScreenManager, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool {
        match action {
            NavAction::Arrow(_, Direction::Left) => {
                // Focus sidebar
                self.sidebar_focused = true;
                self.quick_tile_focused = None;
                self.shelf_focused = None;
                if let Some(btn) = self.sidebar_buttons.first() {
                    sm.focus_manager().write().set_focus(btn.focus_key());
                }
                true
            }
            NavAction::Arrow(_, Direction::Right) => {
                if self.sidebar_focused {
                    self.sidebar_focused = false;
                    self.quick_tile_focused = Some(0);
                    if let Some(btn) = self.quick_tiles.first() {
                        sm.focus_manager().write().set_focus(btn.focus_key());
                    }
                }
                true
            }
            NavAction::Arrow(_, Direction::Up) => {
                if self.shelf_focused.is_some() {
                    let (section_idx, _) = self.shelf_focused.unwrap();
                    if section_idx > 0 {
                        self.shelf_focused = Some((section_idx - 1, 0));
                    } else {
                        self.shelf_focused = None;
                        self.quick_tile_focused = Some(0);
                    }
                } else if self.quick_tile_focused.is_some() {
                    self.quick_tile_focused = None;
                    self.sidebar_focused = true;
                }
                true
            }
            NavAction::Arrow(_, Direction::Down) => {
                if self.sidebar_focused {
                    self.sidebar_focused = false;
                    self.quick_tile_focused = Some(0);
                } else if self.quick_tile_focused.is_some() {
                    self.quick_tile_focused = None;
                    self.shelf_focused = Some((0, 0));
                } else if let Some((section_idx, _)) = self.shelf_focused {
                    if section_idx + 1 < self.sections.len() {
                        self.shelf_focused = Some((section_idx + 1, 0));
                    }
                }
                true
            }
            NavAction::Press(key) => {
                // Check sidebar buttons
                for (i, btn) in self.sidebar_buttons.iter().enumerate() {
                    if btn.focus_key() == key {
                        match i {
                            0 => sm.navigate_to(super::ScreenType::Home, player, client, auth),
                            1 => sm.navigate_to(super::ScreenType::Explore, player, client, auth),
                            2 => sm.navigate_to(super::ScreenType::Search, player, client, auth),
                            3 => sm.navigate_to(super::ScreenType::Library, player, client, auth),
                            4 => sm.navigate_to(super::ScreenType::LocalMusic, player, client, auth),
                            5 => sm.navigate_to(super::ScreenType::Settings, player, client, auth),
                            _ => {}
                        }
                        return true;
                    }
                }

                // Check quick tiles
                for (i, btn) in self.quick_tiles.iter().enumerate() {
                    if btn.focus_key() == key {
                        match i {
                            0 => sm.navigate_to(super::ScreenType::Search, player, client, auth),
                            1 => sm.navigate_to(super::ScreenType::Library, player, client, auth),
                            2 => sm.navigate_to(super::ScreenType::LocalMusic, player, client, auth),
                            3 => sm.navigate_to(super::ScreenType::Explore, player, client, auth),
                            _ => {}
                        }
                        return true;
                    }
                }

                // Check shelves
                for (section_idx, section) in self.sections.iter().enumerate() {
                    for (item_idx, item) in section.items.iter().enumerate() {
                        // Would need focus keys for shelf items
                        // For now, just navigate to detail
                        if self.shelf_focused == Some((section_idx, item_idx)) {
                            sm.navigate_to(super::ScreenType::Detail, player, client, auth);
                            return true;
                        }
                    }
                }

                // Resume playback
                if player.current_track().is_some() {
                    sm.navigate_to(super::ScreenType::NowPlayingFullscreen, player, client, auth);
                    return true;
                }

                false
            }
            _ => false,
        }
    }
}

impl HomeScreen {
    fn render_sidebar(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> {
                // Sidebar background
        renderer.draw_rect( 0.0, 0.0, 340.0, 1080.0, [0.06, 0.06, 0.09, 0.96], 0.0);
        renderer.draw_rect( 339.0, 0.0, 1.0, 1080.0, [1.0, 1.0, 1.0, 0.06], 0.0);

        // Brand
        renderer.draw_text( "Music", 40.0, 40.0, 40.0, crate::utils::YT_TEXT, "manrope_bold");
        renderer.draw_text( "XD", 160.0, 40.0, 40.0, crate::utils::YT_RED, "manrope_bold");

        // Nav items
        let nav_items = [
            ("Home", true),
            ("Explore", false),
            ("Search", false),
            ("Library", false),
            ("USB Music", false),
            ("Settings", false),
        ];

        for (i, (label, active)) in nav_items.iter().enumerate() {
            let y = 140.0 + i as f32 * 92.0;
            let focused = self.sidebar_focused && self.get_sidebar_focus_index() == Some(i);

            let bg_color = if focused {
                [1.0, 1.0, 1.0, 1.0]
            } else if *active {
                [1.0, 0.0, 0.2, 0.25]
            } else {
                [0.0, 0.0, 0.0, 0.0]
            };

            let text_color = if focused {
                crate::utils::YT_BG
            } else if *active {
                crate::utils::YT_TEXT
            } else {
                crate::utils::YT_TEXT_SECONDARY
            };

            renderer.draw_rect( 20.0, y, 300.0, 84.0, bg_color, 42.0);

            // Icon placeholder (would use SVG icons)
            renderer.draw_text( "▶", 30.0, y + 21.0, 42.0, text_color, "icons");
            renderer.draw_text( label, 90.0, y + 24.0, 30.0, text_color, "manrope_bold");
        }

        // Now playing mini in sidebar
        if let Some(track) = player.current_track() {
            let y = 1080.0 - 160.0;
            let texture = renderer.load_texture(&track.thumbnail_url)?;
            renderer.draw_rounded_image( texture, 20.0, y, 100.0, 100.0, 20.0);
            renderer.draw_text( &track.name, 140.0, y + 10.0, 20.0, crate::utils::YT_TEXT, "manrope_bold");
            renderer.draw_text( &track.artist, 140.0, y + 40.0, 16.0, crate::utils::YT_TEXT_SECONDARY, "manrope_medium");
        }

        Ok(())
    }

    fn get_sidebar_focus_index(&self) -> Option<usize> {
        // Would track which sidebar item is focused
        Some(0)
    }

    fn render_quick_tiles(&mut self, renderer: &mut Renderer) -> Result<()> {
                let tiles = [
            ("Search", "Find any song", crate::utils::YT_RED, crate::utils::YT_ORANGE),
            ("Library", "Your playlists and likes", crate::utils::YT_PURPLE, [0.4, 0.3, 1.0, 1.0]),
            ("USB Music", "Play your own files", crate::utils::YT_GREEN, [0.0, 0.8, 0.5, 1.0]),
            ("Explore", "New music and moods", crate::utils::YT_ORANGE, [1.0, 0.7, 0.0, 1.0]),
        ];

        for (i, (label, sub, color1, color2)) in tiles.iter().enumerate() {
            let x = 340.0 + 60.0 + i as f32 * 460.0;
            let y = 160.0;
            let w = 420.0;
            let h = 120.0;

            let focused = self.quick_tile_focused == Some(i);

            let bg_color = if focused {
                [1.0, 1.0, 1.0, 1.0]
            } else {
                // Gradient approximation - use first color with alpha
                [color1[0], color1[1], color1[2], 0.3]
            };

            let text_color = if focused { crate::utils::YT_BG } else { crate::utils::YT_TEXT };
            let sub_color = if focused { [0.1, 0.1, 0.15, 1.0] } else { crate::utils::YT_TEXT_SECONDARY };

            renderer.draw_rect( x, y, w, h, bg_color, 26.0);

            if focused {
                renderer.draw_rect( x, y, w, h, [1.0, 1.0, 1.0, 1.0], 26.0); // Focus ring
                // Redraw content
                renderer.draw_rect( x, y, w, h, bg_color, 26.0);
            }

            renderer.draw_text( label, x + 30.0, y + 20.0, 28.0, text_color, "manrope_bold");
            renderer.draw_text( sub, x + 30.0, y + 60.0, 21.0, sub_color, "manrope_medium");
        }

        Ok(())
    }

    fn render_shelf(&mut self, renderer: &mut Renderer, section: &ShelfSection, y: f32, focused: bool, section_idx: usize) -> Result<()> {
                // Section title with accent bar
        renderer.draw_rect( 340.0 + 60.0, y, 8.0, 34.0, crate::utils::YT_RED, 4.0);
        renderer.draw_text( &section.title, 340.0 + 80.0, y, 34.0, crate::utils::YT_TEXT, "manrope_bold");

        // Items
        let item_y = y + 50.0;
        for (i, item) in section.items.iter().enumerate().take(6) {
            let x = 340.0 + 60.0 + i as f32 * 340.0;
            let item_focused = focused && i == 0; // Simplified

            let texture = renderer.load_texture(item.thumbnail_url.as_deref().unwrap_or(""))?;

            renderer.draw_rounded_image( texture, x, item_y, 300.0, 300.0, 24.0);

            if item_focused {
                renderer.draw_rect( x - 4.0, item_y - 4.0, 308.0, 308.0, crate::utils::YT_TEXT, 28.0);
                renderer.draw_rounded_image( texture, x, item_y, 300.0, 300.0, 24.0);
            }

            // Title
            renderer.draw_text( &item.name, x, item_y + 320.0, 30.0, crate::utils::YT_TEXT, "manrope_bold");
            // Subtitle
            renderer.draw_text( &item.subtitle, x, item_y + 355.0, 24.0, crate::utils::YT_TEXT_SECONDARY, "manrope_medium");
        }

        Ok(())
    }
}