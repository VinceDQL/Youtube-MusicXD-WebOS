// Screen implementations for YouTube Music XD
// Home, Explore, Search, Library, NowPlaying, Settings, Pair (Sign-in)

use anyhow::Result;
use std::collections::HashMap;
use std::sync::Arc;
use parking_lot::RwLock;
use tokio::sync::mpsc;
use tracing::{debug, info, warn};

use crate::api::{YoutubeMusicClient, HomeResponse, ShelfSection, ShelfItem, SearchResponse, Album, Artist, Playlist, LyricsResponse, LyricLine, Track};
use crate::auth::{AuthManager, AuthState, DeviceCodeResponse};
use crate::player::Player;
use crate::render::Renderer;
use crate::ui::{FocusManager, FocusKey, Direction, NavAction, Component, Container, Button, Rect};

pub struct ScreenManager {
    current_screen: ScreenType,
    screens: HashMap<ScreenType, Box<dyn Screen>>,
    focus_manager: Arc<RwLock<FocusManager>>,
    // Navigation stack for back button
    nav_stack: Vec<ScreenType>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScreenType {
    Home,
    Explore,
    Search,
    Library,
    NowPlaying,
    NowPlayingFullscreen,
    Settings,
    Pair,
    LocalMusic,
    Detail, // Album/Artist/Playlist detail
}

pub trait Screen: Send + Sync {
    fn screen_type(&self) -> ScreenType;
    fn enter(&mut self, sm: &mut ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager);
    fn exit(&mut self);
    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()>;
    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()>;
    fn handle_input(&mut self, action: NavAction, sm: &mut ScreenManager, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool;
    fn focus_key(&self) -> Option<FocusKey> { None }
}

impl ScreenManager {
    pub fn new() -> Result<Self> {
        let focus_manager = Arc::new(RwLock::new(FocusManager::new()));
        let mut screens: HashMap<ScreenType, Box<dyn Screen>> = HashMap::new();

        // Register all screens
        screens.insert(ScreenType::Home, Box::new(HomeScreen::new(focus_manager.clone())?));
        screens.insert(ScreenType::Explore, Box::new(ExploreScreen::new(focus_manager.clone())?));
        screens.insert(ScreenType::Search, Box::new(SearchScreen::new(focus_manager.clone())?));
        screens.insert(ScreenType::Library, Box::new(LibraryScreen::new(focus_manager.clone())?));
        screens.insert(ScreenType::NowPlaying, Box::new(NowPlayingScreen::new(focus_manager.clone())?));
        screens.insert(ScreenType::NowPlayingFullscreen, Box::new(NowPlayingFullscreenScreen::new(focus_manager.clone())?));
        screens.insert(ScreenType::Settings, Box::new(SettingsScreen::new(focus_manager.clone())?));
        screens.insert(ScreenType::Pair, Box::new(PairScreen::new(focus_manager.clone())?));
        screens.insert(ScreenType::LocalMusic, Box::new(LocalMusicScreen::new(focus_manager.clone())?));
        screens.insert(ScreenType::Detail, Box::new(DetailScreen::new(focus_manager.clone())?));

        Ok(Self {
            current_screen: ScreenType::Home,
            screens,
            focus_manager,
            nav_stack: Vec::new(),
        })
    }

    pub fn current_screen(&self) -> ScreenType {
        self.current_screen
    }

    pub fn navigate_to(&mut self, screen: ScreenType, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {
        if self.current_screen != screen {
            // Exit current screen
            if let Some(current) = self.screens.get_mut(&self.current_screen) {
                current.exit();
            }

            // Push to nav stack (except for modal screens)
            if !matches!(screen, ScreenType::NowPlayingFullscreen | ScreenType::Pair) {
                self.nav_stack.push(self.current_screen);
            }

            // Enter new screen
            self.current_screen = screen;
            if let Some(new_screen) = self.screens.get_mut(&screen) {
                new_screen.enter(self, player, client, auth);
            }
        }
    }

    pub fn go_back(&mut self, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {
        if let Some(prev) = self.nav_stack.pop() {
            self.navigate_to(prev, player, client, auth);
        }
    }

    pub fn is_now_playing_screen(&self) -> bool {
        matches!(self.current_screen, ScreenType::NowPlaying | ScreenType::NowPlayingFullscreen)
    }

    pub fn is_fullscreen_now_playing(&self) -> bool {
        self.current_screen == ScreenType::NowPlayingFullscreen
    }

    pub fn exit_fullscreen_now_playing(&mut self) {
        if self.current_screen == ScreenType::NowPlayingFullscreen {
            if let Some(prev) = self.nav_stack.pop() {
                self.navigate_to(prev, &Player::new().unwrap(), &YoutubeMusicClient::new().unwrap(), &AuthManager::new().unwrap());
            }
        }
    }

    pub fn toggle_lyrics(&mut self) {
        // Handled by now playing screen
    }

    pub fn toggle_queue(&mut self) {
        // Handled by now playing screen
    }

    pub fn toggle_fullscreen_now_playing(&mut self) {
        match self.current_screen {
            ScreenType::NowPlaying => {
                self.navigate_to(ScreenType::NowPlayingFullscreen, &Player::new().unwrap(), &YoutubeMusicClient::new().unwrap(), &AuthManager::new().unwrap());
            }
            ScreenType::NowPlayingFullscreen => {
                self.exit_fullscreen_now_playing();
            }
            _ => {
                self.navigate_to(ScreenType::NowPlayingFullscreen, &Player::new().unwrap(), &YoutubeMusicClient::new().unwrap(), &AuthManager::new().unwrap());
            }
        }
    }

    pub fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()> {
        if let Some(screen) = self.screens.get_mut(&self.current_screen) {
            screen.update(dt, player, client, auth)?;
        }
        Ok(())
    }

    pub fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> {
        if let Some(screen) = self.screens.get_mut(&self.current_screen) {
            screen.render(renderer, player)?;
        }
        Ok(())
    }

    pub fn handle_input(&mut self, action: NavAction, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool {
        if let Some(screen) = self.screens.get_mut(&self.current_screen) {
            screen.handle_input(action, self, player, client, auth)
        } else {
            false
        }
    }

    pub fn focus_manager(&self) -> Arc<RwLock<FocusManager>> {
        self.focus_manager.clone()
    }
}

// ============================================================
// Home Screen - Dashboard with shelves
// ============================================================

struct HomeScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    sections: Vec<ShelfSection>,
    loading: bool,
    error: Option<String>,
    selected_section: usize,
    selected_item: usize,
    container: Container,
}

impl HomeScreen {
    fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        Ok(Self {
            focus_manager,
            sections: Vec::new(),
            loading: true,
            error: None,
            selected_section: 0,
            selected_item: 0,
            container: Container::new(&mut *focus_manager.write(), 0.0, 0.0, 1920.0, 1080.0),
        })
    }
}

impl Screen for HomeScreen {
    fn screen_type(&self) -> ScreenType {
        ScreenType::Home
    }

    fn enter(&mut self, sm: &mut ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {
        info!("Entering Home screen");
        self.loading = true;
        self.error = None;

        // Load home data asynchronously
        let client = client.clone();
        tokio::spawn(async move {
            match client.get_home().await {
                Ok(response) => {
                    // Update screen with data
                }
                Err(e) => {
                    warn!("Failed to load home: {}", e);
                }
            }
        });

        // Set up UI container
        self.setup_ui();
    }

    fn exit(&mut self) {
        // Clean up
    }

    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()> {
        Ok(())
    }

    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> {
        let ui = renderer.ui_renderer();

        // Draw background gradient
        ui.draw_rect(&renderer.gl, &renderer.shader, 0.0, 0.0, 1920.0, 1080.0, [0.04, 0.04, 0.06, 1.0], 0.0);

        // Draw greeting
        let hour = chrono::Local::now().hour();
        let greeting = if hour < 5 { "Good night" } else if hour < 12 { "Good morning" } else if hour < 18 { "Good afternoon" } else { "Good evening" };
        ui.draw_text(&renderer.gl, &renderer.shader, greeting, 60.0, 60.0, 64.0, [1.0, 1.0, 1.0, 1.0], "manrope_bold");

        // Draw quick access tiles
        self.render_quick_tiles(ui, renderer)?;

        // Draw shelves
        for (i, section) in self.sections.iter().enumerate() {
            let y = 380.0 + i as f32 * 420.0;
            self.render_shelf(ui, renderer, section, y, i == self.selected_section)?;
        }

        // Draw sidebar
        self.render_sidebar(ui, renderer)?;

        Ok(())
    }

    fn handle_input(&mut self, action: NavAction, sm: &mut ScreenManager, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool {
        match action {
            NavAction::Arrow(_, Direction::Left) => {
                // Focus sidebar
                sm.focus_manager.write().set_focus(FocusKey(1)); // Sidebar key
                true
            }
            NavAction::Arrow(_, Direction::Right) => {
                // Navigate within shelf
                true
            }
            NavAction::Arrow(_, Direction::Up) => {
                if self.selected_section > 0 {
                    self.selected_section -= 1;
                    self.selected_item = 0;
                }
                true
            }
            NavAction::Arrow(_, Direction::Down) => {
                if self.selected_section + 1 < self.sections.len() {
                    self.selected_section += 1;
                    self.selected_item = 0;
                }
                true
            }
            NavAction::Press(_) => {
                // Play selected item
                if let Some(section) = self.sections.get(self.selected_section) {
                    if let Some(item) = section.items.get(self.selected_item) {
                        // Navigate to detail or play
                    }
                }
                true
            }
            _ => false,
        }
    }
}

impl HomeScreen {
    fn setup_ui(&mut self) {
        // Set up sidebar, quick tiles, shelves
    }

    fn render_quick_tiles(&mut self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer) -> Result<()> {
        let tiles = [
            ("Search", "Find any song", "search"),
            ("Library", "Your playlists and likes", "library"),
            ("USB Music", "Play your own files", "usb"),
            ("Explore", "New music and moods", "explore"),
        ];

        for (i, (label, sub, _icon)) in tiles.iter().enumerate() {
            let x = 60.0 + i as f32 * 460.0;
            let y = 160.0;
            let w = 420.0;
            let h = 120.0;

            let bg_color = match i {
                0 => [1.0, 0.0, 0.2, 0.3],
                1 => [0.38, 0.31, 1.0, 0.3],
                2 => [0.0, 0.63, 0.47, 0.28],
                3 => [1.0, 0.59, 0.0, 0.26],
                _ => [0.15, 0.15, 0.2, 1.0],
            };

            ui.draw_rect(&renderer.gl, &renderer.shader, x, y, w, h, bg_color, 26.0);
            ui.draw_text(&renderer.gl, &renderer.shader, label, x + 30.0, y + 20.0, 28.0, [1.0, 1.0, 1.0, 1.0], "manrope_bold");
            ui.draw_text(&renderer.gl, &renderer.shader, sub, x + 30.0, y + 60.0, 21.0, [0.66, 0.67, 0.74, 1.0], "manrope_medium");
        }

        Ok(())
    }

    fn render_shelf(&mut self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer, section: &ShelfSection, y: f32, focused: bool) -> Result<()> {
        // Section title
        ui.draw_text(&renderer.gl, &renderer.shader, &section.title, 60.0, y, 34.0, [1.0, 1.0, 1.0, 1.0], "manrope_bold");

        // Items
        for (i, item) in section.items.iter().enumerate().take(6) {
            let x = 60.0 + i as f32 * 340.0;
            let item_y = y + 50.0;

            let is_focused = focused && i == self.selected_item;
            let texture = renderer.texture_manager().get_or_load(item.thumbnail_url.as_deref().unwrap_or(""))?;

            ui.draw_rounded_image(&renderer.gl, &renderer.shader, texture, x, item_y, 300.0, 300.0, 24.0);

            if is_focused {
                ui.draw_rect(&renderer.gl, &renderer.shader, x - 4.0, item_y - 4.0, 308.0, 308.0, [1.0, 1.0, 1.0, 1.0], 28.0);
                ui.draw_rounded_image(&renderer.gl, &renderer.shader, texture, x, item_y, 300.0, 300.0, 24.0);
            }

            ui.draw_text(&renderer.gl, &renderer.shader, &item.name, x, item_y + 320.0, 30.0, [1.0, 1.0, 1.0, 1.0], "manrope_bold");
            ui.draw_text(&renderer.gl, &renderer.shader, &item.subtitle, x, item_y + 355.0, 24.0, [0.66, 0.67, 0.74, 1.0], "manrope_medium");
        }

        Ok(())
    }

    fn render_sidebar(&mut self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer) -> Result<()> {
        // Sidebar background
        ui.draw_rect(&renderer.gl, &renderer.shader, 0.0, 0.0, 340.0, 1080.0, [0.06, 0.06, 0.09, 0.96], 0.0);

        // Brand
        ui.draw_text(&renderer.gl, &renderer.shader, "Music", 40.0, 40.0, 40.0, [1.0, 1.0, 1.0, 1.0], "manrope_bold");
        ui.draw_text(&renderer.gl, &renderer.shader, "XD", 160.0, 40.0, 40.0, [1.0, 0.0, 0.2, 1.0], "manrope_bold");

        // Nav items
        let nav_items = [
            ("Home", "home", true),
            ("Explore", "explore", false),
            ("Search", "search", false),
            ("Library", "library", false),
            ("USB Music", "usb", false),
            ("Settings", "gear", false),
        ];

        for (i, (label, _icon, active)) in nav_items.iter().enumerate() {
            let y = 140.0 + i as f32 * 92.0;
            let bg_color = if *active {
                [1.0, 0.0, 0.2, 0.25]
            } else {
                [0.0, 0.0, 0.0, 0.0]
            };
            let text_color = if *active { [1.0, 1.0, 1.0, 1.0] } else { [0.56, 0.57, 0.65, 1.0] };

            ui.draw_rect(&renderer.gl, &renderer.shader, 20.0, y, 300.0, 84.0, bg_color, 42.0);
            ui.draw_text(&renderer.gl, &renderer.shader, label, 80.0, y + 24.0, 30.0, text_color, "manrope_bold");
        }

        // Now playing mini in sidebar
        if player.has_current_track() {
            // Draw current track thumbnail
        }

        Ok(())
    }
}

// ============================================================
// Explore Screen
// ============================================================

struct ExploreScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    sections: Vec<ShelfSection>,
    loading: bool,
}

impl ExploreScreen {
    fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        Ok(Self {
            focus_manager,
            sections: Vec::new(),
            loading: true,
        })
    }
}

impl Screen for ExploreScreen {
    fn screen_type(&self) -> ScreenType { ScreenType::Explore }
    fn enter(&mut self, sm: &mut ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {}
    fn exit(&mut self) {}
    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()> { Ok(()) }
    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> { Ok(()) }
    fn handle_input(&mut self, action: NavAction, sm: &mut ScreenManager, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool { false }
}

// ============================================================
// Search Screen
// ============================================================

struct SearchScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    query: String,
    results: Vec<crate::api::ShelfItem>,
    selected_filter: usize,
    filters: Vec<String>,
    loading: bool,
}

impl SearchScreen {
    fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        Ok(Self {
            focus_manager,
            query: String::new(),
            results: Vec::new(),
            selected_filter: 0,
            filters: vec!["Songs".to_string(), "Albums".to_string(), "Artists".to_string(), "Playlists".to_string()],
            loading: false,
        })
    }
}

impl Screen for SearchScreen {
    fn screen_type(&self) -> ScreenType { ScreenType::Search }
    fn enter(&mut self, sm: &mut ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {}
    fn exit(&mut self) {}
    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()> { Ok(()) }
    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> { Ok(()) }
    fn handle_input(&mut self, action: NavAction, sm: &mut ScreenManager, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool { false }
}

// ============================================================
// Library Screen
// ============================================================

struct LibraryScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    sections: Vec<ShelfSection>,
    filters: Vec<String>,
    selected_filter: usize,
    signed_in: bool,
}

impl LibraryScreen {
    fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        Ok(Self {
            focus_manager,
            sections: Vec::new(),
            filters: vec!["Playlists".to_string(), "Albums".to_string(), "Artists".to_string(), "Songs".to_string()],
            selected_filter: 0,
            signed_in: false,
        })
    }
}

impl Screen for LibraryScreen {
    fn screen_type(&self) -> ScreenType { ScreenType::Library }
    fn enter(&mut self, sm: &mut ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {}
    fn exit(&mut self) {}
    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()> { Ok(()) }
    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> { Ok(()) }
    fn handle_input(&mut self, action: NavAction, sm: &mut ScreenManager, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool { false }
}

// ============================================================
// Now Playing Screen (Mini)
// ============================================================

struct NowPlayingScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    tab: NowPlayingTab,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NowPlayingTab {
    UpNext,
    Lyrics,
    Queue,
}

impl NowPlayingScreen {
    fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        Ok(Self {
            focus_manager,
            tab: NowPlayingTab::UpNext,
        })
    }
}

impl Screen for NowPlayingScreen {
    fn screen_type(&self) -> ScreenType { ScreenType::NowPlaying }
    fn enter(&mut self, sm: &mut ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {}
    fn exit(&mut self) {}
    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()> { Ok(()) }
    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> { Ok(()) }
    fn handle_input(&mut self, action: NavAction, sm: &mut ScreenManager, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool { false }
}

// ============================================================
// Now Playing Fullscreen (ByTune-style)
// ============================================================

struct NowPlayingFullscreenScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    mode: FullscreenMode,
    lyrics: Option<LyricsResponse>,
    lyrics_offset: f32,
    artwork_palette: ArtworkPalette,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FullscreenMode {
    Lyrics,
    Queue,
}

#[derive(Debug, Clone)]
struct ArtworkPalette {
    background: [f32; 3],
    accent: [f32; 3],
    wash: [f32; 3],
}

impl NowPlayingFullscreenScreen {
    fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        Ok(Self {
            focus_manager,
            mode: FullscreenMode::Lyrics,
            lyrics: None,
            lyrics_offset: 0.0,
            artwork_palette: ArtworkPalette {
                background: [0.04, 0.04, 0.06],
                accent: [1.0, 0.0, 0.2],
                wash: [0.2, 0.1, 0.15],
            },
        })
    }

    fn extract_palette(&mut self, image_url: &str) {
        // Extract color palette from album art
        // Would use image processing to get dominant colors
    }
}

impl Screen for NowPlayingFullscreenScreen {
    fn screen_type(&self) -> ScreenType { ScreenType::NowPlayingFullscreen }
    fn enter(&mut self, sm: &mut ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {}
    fn exit(&mut self) {}
    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()> { Ok(()) }
    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> {
        if let Some(track) = player.current_track() {
            let ui = renderer.ui_renderer();

            // Fullscreen background with artwork colors
            ui.draw_rect(&renderer.gl, &renderer.shader, 0.0, 0.0, 1920.0, 1080.0,
                [self.artwork_palette.background[0], self.artwork_palette.background[1], self.artwork_palette.background[2], 1.0], 0.0);

            // Large artwork on left
            let art_size = 500.0;
            let art_x = 120.0;
            let art_y = (1080.0 - art_size) * 0.5;
            let texture = renderer.texture_manager().get_or_load(&track.thumbnail_url)?;
            ui.draw_rounded_image(&renderer.gl, &renderer.shader, texture, art_x, art_y, art_size, art_size, 36.0);

            // Track info
            let info_x = art_x + art_size + 80.0;
            ui.draw_text(&renderer.gl, &renderer.shader, &track.name, info_x, art_y + 50.0, 60.0, [1.0, 1.0, 1.0, 1.0], "manrope_bold");
            ui.draw_text(&renderer.gl, &renderer.shader, &track.artist, info_x, art_y + 130.0, 32.0, [0.66, 0.67, 0.74, 1.0], "manrope_medium");

            // Progress bar
            let progress = player.progress();
            let bar_w = 800.0;
            ui.draw_rect(&renderer.gl, &renderer.shader, info_x, art_y + 200.0, bar_w, 12.0, [0.3, 0.3, 0.4, 1.0], 6.0);
            ui.draw_rect(&renderer.gl, &renderer.shader, info_x, art_y + 200.0, bar_w * progress, 12.0, [1.0, 0.0, 0.2, 1.0], 6.0);

            // Time
            let pos = player.position();
            let dur = player.duration();
            ui.draw_text(&renderer.gl, &renderer.shader, &format_time(pos), info_x, art_y + 230.0, 24.0, [0.66, 0.67, 0.74, 1.0], "manrope_medium");
            ui.draw_text(&renderer.gl, &renderer.shader, &format_time(dur), info_x + bar_w - 80.0, art_y + 230.0, 24.0, [0.66, 0.67, 0.74, 1.0], "manrope_medium");

            // Controls
            let ctrl_y = art_y + 300.0;
            self.render_controls(ui, renderer, info_x, ctrl_y, player)?;

            // Mode tabs
            let tabs_y = ctrl_y + 150.0;
            self.render_mode_tabs(ui, renderer, info_x, tabs_y)?;

            // Lyrics or Queue panel
            let panel_y = tabs_y + 100.0;
            let panel_h = 1080.0 - panel_y - 100.0;
            match self.mode {
                FullscreenMode::Lyrics => self.render_lyrics_panel(ui, renderer, info_x, panel_y, 800.0, panel_h)?,
                FullscreenMode::Queue => self.render_queue_panel(ui, renderer, info_x, panel_y, 800.0, panel_h, player)?,
            }
        }
        Ok(())
    }

    fn handle_input(&mut self, action: NavAction, sm: &mut ScreenManager, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool {
        match action {
            NavAction::Arrow(_, Direction::Left) => {
                self.mode = FullscreenMode::Lyrics;
                true
            }
            NavAction::Arrow(_, Direction::Right) => {
                self.mode = FullscreenMode::Queue;
                true
            }
            NavAction::Press(_) => {
                // Toggle play/pause
                let _ = player.toggle_play_pause();
                true
            }
            _ => false,
        }
    }
}

impl NowPlayingFullscreenScreen {
    fn render_controls(&self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer, x: f32, y: f32, player: &Player) -> Result<()> {
        let btn_size = 104.0;
        let gap = 30.0;

        // Shuffle
        let shuffle_active = player.shuffle();
        ui.draw_rect(&renderer.gl, &renderer.shader, x, y, btn_size, btn_size,
            if shuffle_active { [1.0, 0.0, 0.2, 1.0] } else { [0.15, 0.15, 0.2, 1.0] }, btn_size * 0.5);
        ui.draw_text(&renderer.gl, &renderer.shader, "⇄", x + 30.0, y + 20.0, 58.0, [1.0, 1.0, 1.0, 1.0], "icons");

        // Previous
        ui.draw_rect(&renderer.gl, &renderer.shader, x + btn_size + gap, y, btn_size, btn_size, [0.15, 0.15, 0.2, 1.0], btn_size * 0.5);
        ui.draw_text(&renderer.gl, &renderer.shader, "⏮", x + btn_size + gap + 30.0, y + 20.0, 58.0, [1.0, 1.0, 1.0, 1.0], "icons");

        // Play/Pause
        let play_size = 132.0;
        let play_x = x + 2 * (btn_size + gap);
        let play_y = y - (play_size - btn_size) * 0.5;
        ui.draw_rect(&renderer.gl, &renderer.shader, play_x, play_y, play_size, play_size, [1.0, 1.0, 1.0, 1.0], play_size * 0.5);
        let icon = if player.is_playing() { "⏸" } else { "▶" };
        ui.draw_text(&renderer.gl, &renderer.shader, icon, play_x + 40.0, play_y + 20.0, 72.0, [0.04, 0.04, 0.06, 1.0], "icons");

        // Next
        let next_x = play_x + play_size + gap;
        ui.draw_rect(&renderer.gl, &renderer.shader, next_x, y, btn_size, btn_size, [0.15, 0.15, 0.2, 1.0], btn_size * 0.5);
        ui.draw_text(&renderer.gl, &renderer.shader, "⏭", next_x + 30.0, y + 20.0, 58.0, [1.0, 1.0, 1.0, 1.0], "icons");

        // Repeat
        let repeat_mode = player.repeat_mode();
        let repeat_active = repeat_mode != crate::player::RepeatMode::Off;
        ui.draw_rect(&renderer.gl, &renderer.shader, next_x + btn_size + gap, y, btn_size, btn_size,
            if repeat_active { [1.0, 0.0, 0.2, 1.0] } else { [0.15, 0.15, 0.2, 1.0] }, btn_size * 0.5);
        let repeat_icon = match repeat_mode {
            crate::player::RepeatMode::One => "🔂",
            crate::player::RepeatMode::All => "🔁",
            _ => "🔁",
        };
        ui.draw_text(&renderer.gl, &renderer.shader, repeat_icon, next_x + btn_size + gap + 30.0, y + 20.0, 58.0, [1.0, 1.0, 1.0, 1.0], "icons");

        Ok(())
    }

    fn render_mode_tabs(&self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer, x: f32, y: f32) -> Result<()> {
        let tabs = [("Lyrics", FullscreenMode::Lyrics), ("Queue", FullscreenMode::Queue)];
        let tab_w = 140.0;
        let tab_h = 72.0;

        for (i, (label, mode)) in tabs.iter().enumerate() {
            let tab_x = x + i as f32 * (tab_w + 22.0);
            let active = self.mode == *mode;
            let bg = if active { [1.0, 1.0, 1.0, 0.14] } else { [1.0, 1.0, 1.0, 0.06] };
            let text_color = if active { [1.0, 1.0, 1.0, 1.0] } else { [1.0, 1.0, 1.0, 0.55] };

            ui.draw_rect(&renderer.gl, &renderer.shader, tab_x, y, tab_w, tab_h, bg, tab_h * 0.5);
            ui.draw_text(&renderer.gl, &renderer.shader, label, tab_x + 20.0, y + 18.0, 26.0, text_color, "manrope_bold");
        }

        Ok(())
    }

    fn render_lyrics_panel(&self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer, x: f32, y: f32, w: f32, h: f32) -> Result<()> {
        ui.draw_rect(&renderer.gl, &renderer.shader, x, y, w, h, [0.0, 0.0, 0.0, 0.4], 28.0);

        if let Some(lyrics) = &self.lyrics {
            if let Some(lines) = &lyrics.lines {
                let line_h = 50.0;
                for (i, line) in lines.iter().enumerate() {
                    let line_y = y + 30.0 + i as f32 * line_h - self.lyrics_offset;
                    if line_y > y - line_h && line_y < y + h {
                        let color = if i as f32 * line_h - self.lyrics_offset < 100.0 {
                            [1.0, 1.0, 1.0, 1.0]
                        } else {
                            [0.66, 0.67, 0.74, 1.0]
                        };
                        ui.draw_text(&renderer.gl, &renderer.shader, &line.text, x + 40.0, line_y, 34.0, color, "manrope_bold");
                    }
                }
            } else {
                ui.draw_text(&renderer.gl, &renderer.shader, "No lyrics available", x + 40.0, y + h * 0.5, 34.0, [0.66, 0.67, 0.74, 1.0], "manrope_bold");
            }
        } else {
            ui.draw_text(&renderer.gl, &renderer.shader, "Loading lyrics…", x + 40.0, y + h * 0.5, 34.0, [0.66, 0.67, 0.74, 1.0], "manrope_bold");
        }

        Ok(())
    }

    fn render_queue_panel(&self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer, x: f32, y: f32, w: f32, h: f32, player: &Player) -> Result<()> {
        let queue = player.queue();
        let current_idx = player.current_index();

        if queue.is_empty() {
            ui.draw_text(&renderer.gl, &renderer.shader, "The queue is empty.", x + 40.0, y + h * 0.5, 34.0, [0.66, 0.67, 0.74, 1.0], "manrope_bold");
            return Ok(());
        }

        let row_h = 80.0;
        let visible = (h / row_h) as usize + 1;

        for i in 0..visible.min(queue.len()) {
            let idx = i;
            let track = &queue[idx];
            let row_y = y + 20.0 + i as f32 * row_h;

            let bg = if idx == current_idx { [0.2, 0.15, 0.2, 1.0] } else { [0.12, 0.12, 0.15, 1.0] };
            ui.draw_rect(&renderer.gl, &renderer.shader, x, row_y, w - 40.0, row_h - 10.0, bg, 12.0);

            let texture = renderer.texture_manager().get_or_load(&track.thumbnail_url)?;
            ui.draw_rounded_image(&renderer.gl, &renderer.shader, texture, x + 16.0, row_y + 8.0, 64.0, 64.0, 14.0);

            let prefix = if idx == current_idx { "♪ " } else { &format!("{}. ", idx + 1) };
            ui.draw_text(&renderer.gl, &renderer.shader, &format!("{}{}", prefix, track.name), x + 100.0, row_y + 10.0, 26.0, [1.0, 1.0, 1.0, 1.0], "manrope_bold");
            ui.draw_text(&renderer.gl, &renderer.shader, &track.artist, x + 100.0, row_y + 42.0, 22.0, [0.66, 0.67, 0.74, 1.0], "manrope_medium");
        }

        Ok(())
    }
}

// ============================================================
// Settings Screen
// ============================================================

struct SettingsScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    proxy_url: String,
    connection_status: String,
}

impl SettingsScreen {
    fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        Ok(Self {
            focus_manager,
            proxy_url: String::new(),
            connection_status: String::new(),
        })
    }
}

impl Screen for SettingsScreen {
    fn screen_type(&self) -> ScreenType { ScreenType::Settings }
    fn enter(&mut self, sm: &mut ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {}
    fn exit(&mut self) {}
    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()> { Ok(()) }
    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> { Ok(()) }
    fn handle_input(&mut self, action: NavAction, sm: &mut ScreenManager, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool { false }
}

// ============================================================
// Pair Screen (Sign-in with QR code)
// ============================================================

struct PairScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    state: PairState,
    device_code_data: Option<DeviceCodeResponse>,
    qr_code: Option<Vec<u8>>,
    error: Option<String>,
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
    fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        Ok(Self {
            focus_manager,
            state: PairState::Starting,
            device_code_data: None,
            qr_code: None,
            error: None,
        })
    }
}

impl Screen for PairScreen {
    fn screen_type(&self) -> ScreenType { ScreenType::Pair }
    fn enter(&mut self, sm: &mut ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {
        // Start device code flow
        let auth = auth.clone();
        tokio::spawn(async move {
            match auth.start_sign_in().await {
                Ok(data) => {
                    // Update screen with device code
                }
                Err(e) => {
                    error!("Sign in failed: {}", e);
                }
            }
        });
    }
    fn exit(&mut self) {}
    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()> { Ok(()) }
    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> { Ok(()) }
    fn handle_input(&mut self, action: NavAction, sm: &mut ScreenManager, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool { false }
}

// ============================================================
// Local Music Screen
// ============================================================

struct LocalMusicScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    folders: Vec<crate::api::LocalFolder>,
    current_path: String,
    loading: bool,
}

impl LocalMusicScreen {
    fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        Ok(Self {
            focus_manager,
            folders: Vec::new(),
            current_path: String::new(),
            loading: true,
        })
    }
}

impl Screen for LocalMusicScreen {
    fn screen_type(&self) -> ScreenType { ScreenType::LocalMusic }
    fn enter(&mut self, sm: &mut ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {}
    fn exit(&mut self) {}
    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()> { Ok(()) }
    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> { Ok(()) }
    fn handle_input(&mut self, action: NavAction, sm: &mut ScreenManager, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool { false }
}

// ============================================================
// Detail Screen (Album/Artist/Playlist)
// ============================================================

struct DetailScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    detail_type: DetailType,
    data: Option<DetailData>,
    loading: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DetailType {
    Album,
    Artist,
    Playlist,
}

#[derive(Debug, Clone)]
enum DetailData {
    Album(Album),
    Artist(Artist),
    Playlist(Playlist),
}

impl DetailScreen {
    fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        Ok(Self {
            focus_manager,
            detail_type: DetailType::Album,
            data: None,
            loading: true,
        })
    }
}

impl Screen for DetailScreen {
    fn screen_type(&self) -> ScreenType { ScreenType::Detail }
    fn enter(&mut self, sm: &mut ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {}
    fn exit(&mut self) {}
    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()> { Ok(()) }
    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> { Ok(()) }
    fn handle_input(&mut self, action: NavAction, sm: &mut ScreenManager, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool { false }
}

// Helper function
fn format_time(duration: std::time::Duration) -> String {
    let secs = duration.as_secs();
    let mins = secs / 60;
    let secs = secs % 60;
    format!("{}:{:02}", mins, secs)
}