// Now Playing Screens - Mini player, fullscreen with lyrics and queue

use anyhow::Result;
use std::sync::Arc;
use parking_lot::RwLock;

use crate::api::{YoutubeMusicClient, LyricsResponse, LyricLine, Track};
use crate::auth::AuthManager;
use crate::player::Player;
use crate::render::Renderer;
use crate::ui::{FocusManager, FocusKey, Direction, NavAction};
use crate::utils;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NowPlayingTab {
    UpNext,
    Lyrics,
    Queue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FullscreenMode {
    Lyrics,
    Queue,
}

pub struct NowPlayingScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    tab: NowPlayingTab,
    lyrics: Option<LyricsResponse>,
    lyrics_loading: bool,
    lyrics_offset: f32,
    up_next: Vec<Track>,
}

impl NowPlayingScreen {
    pub fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        Ok(Self {
            focus_manager,
            tab: NowPlayingTab::UpNext,
            lyrics: None,
            lyrics_loading: false,
            lyrics_offset: 0.0,
            up_next: Vec::new(),
        })
    }
}

impl super::Screen for NowPlayingScreen {
    fn screen_type(&self) -> super::ScreenType {
        super::ScreenType::NowPlaying
    }

    fn enter(&mut self, sm: &mut super::ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {
        // Load lyrics for current track
        if let Some(track) = player.current_track() {
            self.lyrics_loading = true;
            let client = client.clone();
            let track_id = track.id.clone();

            tokio::spawn(async move {
                match client.get_lyrics(&track_id).await {
                    Ok(response) => {
                        // Update lyrics
                    }
                    Err(_) => {}
                }
            });

            // Load up next
            let client2 = client.clone();
            tokio::spawn(async move {
                match client2.get_up_next(&track_id).await {
                    Ok(items) => {
                        // Update up_next
                    }
                    Err(_) => {}
                }
            });
        }
    }

    fn exit(&mut self) {}

    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()> {
        // Update lyrics offset for karaoke scrolling
        if self.tab == NowPlayingTab::Lyrics {
            if let Some(track) = player.current_track() {
                if let Some(lyrics) = &self.lyrics {
                    if let Some(lines) = &lyrics.lines {
                        let duration = player.duration().as_secs_f32();
                        if duration > 0.0 {
                            let progress = player.progress();
                            // Auto-scroll to active line
                            let target_offset = progress * lines.len() as f32 * 50.0;
                            self.lyrics_offset = utils::lerp(self.lyrics_offset, target_offset, dt * 2.0);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> {
        let ui = renderer.ui_renderer();
        let gl = &renderer.gl;
        let shader = &renderer.shader;

        if let Some(track) = player.current_track() {
            let thumbnail = renderer.texture_manager().get_or_load(&track.thumbnail_url)?;

            // Background with artwork
            ui.draw_rect(gl, shader, 0.0, 0.0, 1920.0, 1080.0, utils::YT_BG, 0.0);

            // Large artwork on left
            let art_size = 500.0;
            let art_x = 120.0;
            let art_y = (1080.0 - art_size) * 0.5;
            ui.draw_rounded_image(gl, shader, thumbnail, art_x, art_y, art_size, art_size, 36.0);

            // Ambient glow from artwork
            // (Would extract palette from artwork)

            // Track info
            let info_x = art_x + art_size + 80.0;
            ui.draw_text(gl, shader, &track.name, info_x, art_y + 50.0, 60.0, utils::YT_TEXT, "manrope_bold");
            ui.draw_text(gl, shader, &track.artist, info_x, art_y + 130.0, 32.0, utils::YT_TEXT_SECONDARY, "manrope_medium");

            // Progress bar
            let progress = player.progress();
            let bar_w = 800.0;
            let bar_y = art_y + 200.0;
            ui.draw_rect(gl, shader, info_x, bar_y, bar_w, 12.0, [0.3, 0.3, 0.4, 1.0], 6.0);
            ui.draw_rect(gl, shader, info_x, bar_y, bar_w * progress, 12.0, utils::YT_RED, 6.0);

            // Time
            let pos = player.position();
            let dur = player.duration();
            ui.draw_text(gl, shader, &utils::format_duration(pos), info_x, bar_y + 30.0, 24.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
            ui.draw_text(gl, shader, &utils::format_duration(dur), info_x + bar_w - 80.0, bar_y + 30.0, 24.0, utils::YT_TEXT_SECONDARY, "manrope_medium");

            // Controls
            let ctrl_y = art_y + 300.0;
            self.render_controls(ui, renderer, info_x, ctrl_y, player)?;

            // Tabs
            let tabs_y = ctrl_y + 150.0;
            self.render_tabs(ui, renderer, info_x, tabs_y)?;

            // Panel content
            let panel_y = tabs_y + 100.0;
            let panel_h = 1080.0 - panel_y - 100.0;
            match self.tab {
                NowPlayingTab::Lyrics => self.render_lyrics_panel(ui, renderer, info_x, panel_y, 800.0, panel_h)?,
                NowPlayingTab::Queue => self.render_queue_panel(ui, renderer, info_x, panel_y, 800.0, panel_h, player)?,
                NowPlayingTab::UpNext => self.render_up_next_panel(ui, renderer, info_x, panel_y, 800.0, panel_h)?,
            }
        }

        Ok(())
    }

    fn handle_input(&mut self, action: NavAction, sm: &mut super::ScreenManager, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool {
        match action {
            NavAction::Arrow(_, Direction::Left) => {
                if self.tab != NowPlayingTab::UpNext {
                    self.tab = NowPlayingTab::UpNext;
                    return true;
                }
            }
            NavAction::Arrow(_, Direction::Right) => {
                if self.tab != NowPlayingTab::Queue {
                    self.tab = NowPlayingTab::Queue;
                    return true;
                }
            }
            NavAction::Arrow(_, Direction::Up) => {
                if self.tab == NowPlayingTab::Lyrics {
                    self.lyrics_offset = (self.lyrics_offset - 240.0).max(0.0);
                    return true;
                }
            }
            NavAction::Arrow(_, Direction::Down) => {
                if self.tab == NowPlayingTab::Lyrics {
                    if let Some(lyrics) = &self.lyrics {
                        if let Some(lines) = &lyrics.lines {
                            let max_offset = (lines.len() as f32 * 50.0).max(0.0);
                            self.lyrics_offset = (self.lyrics_offset + 240.0).min(max_offset);
                        }
                    }
                    return true;
                }
            }
            NavAction::Press(_) => {
                let _ = player.toggle_play_pause();
                return true;
            }
            _ => {}
        }
        false
    }
}

impl NowPlayingScreen {
    fn render_controls(&self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer, x: f32, y: f32, player: &Player) -> Result<()> {
        let gl = &renderer.gl;
        let shader = &renderer.shader;

        let btn_size = 104.0;
        let gap = 30.0;

        // Shuffle
        let shuffle_active = player.shuffle();
        ui.draw_rect(gl, shader, x, y, btn_size, btn_size,
            if shuffle_active { utils::YT_RED } else { utils::YT_SURFACE }, btn_size * 0.5);
        ui.draw_text(gl, shader, "⇄", x + 30.0, y + 20.0, 58.0, utils::YT_TEXT, "icons");

        // Previous
        ui.draw_rect(gl, shader, x + btn_size + gap, y, btn_size, btn_size, utils::YT_SURFACE, btn_size * 0.5);
        ui.draw_text(gl, shader, "⏮", x + btn_size + gap + 30.0, y + 20.0, 58.0, utils::YT_TEXT, "icons");

        // Play/Pause
        let play_size = 132.0;
        let play_x = x + 2 * (btn_size + gap);
        let play_y = y - (play_size - btn_size) * 0.5;
        ui.draw_rect(gl, shader, play_x, play_y, play_size, play_size, utils::YT_TEXT, play_size * 0.5);
        let icon = if player.is_playing() { "⏸" } else { "▶" };
        ui.draw_text(gl, shader, icon, play_x + 40.0, play_y + 20.0, 72.0, utils::YT_BG, "icons");

        // Next
        let next_x = play_x + play_size + gap;
        ui.draw_rect(gl, shader, next_x, y, btn_size, btn_size, utils::YT_SURFACE, btn_size * 0.5);
        ui.draw_text(gl, shader, "⏭", next_x + 30.0, y + 20.0, 58.0, utils::YT_TEXT, "icons");

        // Repeat
        let repeat_mode = player.repeat_mode();
        let repeat_active = repeat_mode != crate::player::RepeatMode::Off;
        ui.draw_rect(gl, shader, next_x + btn_size + gap, y, btn_size, btn_size,
            if repeat_active { utils::YT_RED } else { utils::YT_SURFACE }, btn_size * 0.5);
        let repeat_icon = match repeat_mode {
            crate::player::RepeatMode::One => "🔂",
            crate::player::RepeatMode::All => "🔁",
            _ => "🔁",
        };
        ui.draw_text(gl, shader, repeat_icon, next_x + btn_size + gap + 30.0, y + 20.0, 58.0, utils::YT_TEXT, "icons");

        Ok(())
    }

    fn render_tabs(&self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer, x: f32, y: f32) -> Result<()> {
        let gl = &renderer.gl;
        let shader = &renderer.shader;

        let tabs = [
            ("Up next", NowPlayingTab::UpNext),
            ("Lyrics", NowPlayingTab::Lyrics),
            ("Queue", NowPlayingTab::Queue),
        ];
        let tab_w = 140.0;
        let tab_h = 72.0;

        for (i, (label, tab)) in tabs.iter().enumerate() {
            let tab_x = x + i as f32 * (tab_w + 22.0);
            let active = self.tab == *tab;
            let bg = if active { [1.0, 1.0, 1.0, 0.14] } else { [1.0, 1.0, 1.0, 0.06] };
            let text_color = if active { utils::YT_TEXT } else { utils::YT_TEXT_SECONDARY };

            ui.draw_rect(gl, shader, tab_x, y, tab_w, tab_h, bg, tab_h * 0.5);
            ui.draw_text(gl, shader, label, tab_x + 20.0, y + 18.0, 26.0, text_color, "manrope_bold");
        }

        Ok(())
    }

    fn render_lyrics_panel(&self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer, x: f32, y: f32, w: f32, h: f32) -> Result<()> {
        let gl = &renderer.gl;
        let shader = &renderer.shader;

        ui.draw_rect(gl, shader, x, y, w, h, [0.0, 0.0, 0.0, 0.4], 28.0);

        if self.lyrics_loading {
            ui.draw_text(gl, shader, "Loading lyrics…", x + 40.0, y + h * 0.5, 34.0, utils::YT_TEXT_SECONDARY, "manrope_bold");
        } else if let Some(lyrics) = &self.lyrics {
            if let Some(lines) = &lyrics.lines {
                let line_h = 50.0;
                for (i, line) in lines.iter().enumerate() {
                    let line_y = y + 30.0 + i as f32 * line_h - self.lyrics_offset;
                    if line_y > y - line_h && line_y < y + h {
                        // Determine if this is the active line based on playback position
                        let progress = 0.0f32; // Would get from player
                        let active_threshold = progress * lines.len() as f32;
                        let is_active = (i as f32 - active_threshold).abs() < 0.5;

                        let color = if is_active { utils::YT_TEXT } else if i as f32 < active_threshold { utils::YT_TEXT_SECONDARY } else { utils::YT_TEXT_MUTED };
                        let size = if is_active { 38.0 } else { 34.0 };

                        ui.draw_text(gl, shader, &line.text, x + 40.0, line_y, size, color, if is_active { "manrope_bold" } else { "manrope_medium" });
                    }
                }
            } else {
                ui.draw_text(gl, shader, "No lyrics available for this song.", x + 40.0, y + h * 0.5, 34.0, utils::YT_TEXT_SECONDARY, "manrope_bold");
            }
        } else {
            ui.draw_text(gl, shader, "No lyrics available", x + 40.0, y + h * 0.5, 34.0, utils::YT_TEXT_SECONDARY, "manrope_bold");
        }

        Ok(())
    }

    fn render_queue_panel(&self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer, x: f32, y: f32, w: f32, h: f32, player: &Player) -> Result<()> {
        let gl = &renderer.gl;
        let shader = &renderer.shader;

        let queue = player.queue();
        let current_idx = player.current_index();

        if queue.is_empty() {
            ui.draw_text(gl, shader, "The queue is empty.", x + 40.0, y + h * 0.5, 34.0, utils::YT_TEXT_SECONDARY, "manrope_bold");
            return Ok(());
        }

        let row_h = 80.0;
        let visible = (h / row_h) as usize + 1;

        for i in 0..visible.min(queue.len()) {
            let track = &queue[i];
            let row_y = y + 20.0 + i as f32 * row_h;

            let bg = if i == current_idx { [0.2, 0.15, 0.2, 1.0] } else { utils::YT_SURFACE };
            ui.draw_rect(gl, shader, x, row_y, w - 40.0, row_h - 10.0, bg, 12.0);

            let texture = renderer.texture_manager().get_or_load(&track.thumbnail_url)?;
            ui.draw_rounded_image(gl, shader, texture, x + 16.0, row_y + 8.0, 64.0, 64.0, 14.0);

            let prefix = if i == current_idx { "♪ " } else { &format!("{}. ", i + 1) };
            ui.draw_text(gl, shader, &format!("{}{}", prefix, track.name), x + 100.0, row_y + 10.0, 26.0, utils::YT_TEXT, "manrope_bold");
            ui.draw_text(gl, shader, &track.artist, x + 100.0, row_y + 42.0, 22.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
        }

        Ok(())
    }

    fn render_up_next_panel(&self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer, x: f32, y: f32, w: f32, h: f32) -> Result<()> {
        let gl = &renderer.gl;
        let shader = &renderer.shader;

        if self.up_next.is_empty() {
            ui.draw_text(gl, shader, "Nothing suggested after this song.", x + 40.0, y + h * 0.5, 34.0, utils::YT_TEXT_SECONDARY, "manrope_bold");
            return Ok(());
        }

        let row_h = 100.0;
        let visible = (h / row_h) as usize + 1;

        for i in 0..visible.min(self.up_next.len()) {
            let track = &self.up_next[i];
            let row_y = y + 20.0 + i as f32 * row_h;

            let texture = renderer.texture_manager().get_or_load(&track.thumbnail_url)?;
            ui.draw_rounded_image(gl, shader, texture, x + 16.0, row_y + 10.0, 80.0, 80.0, 14.0);

            ui.draw_text(gl, shader, &track.name, x + 120.0, row_y + 10.0, 26.0, utils::YT_TEXT, "manrope_bold");
            ui.draw_text(gl, shader, &track.artist, x + 120.0, row_y + 42.0, 22.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
        }

        Ok(())
    }
}

// ============================================================
// Now Playing Fullscreen Screen (ByTune-style cinematic view)
// ============================================================

pub struct NowPlayingFullscreenScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    mode: FullscreenMode,
    lyrics: Option<LyricsResponse>,
    lyrics_offset: f32,
    artwork_palette: ArtworkPalette,
    show_controls: bool,
    idle_timer: f32,
}

#[derive(Debug, Clone)]
pub struct ArtworkPalette {
    pub background: [f32; 3],
    pub accent: [f32; 3],
    pub wash: [f32; 3],
}

impl NowPlayingFullscreenScreen {
    pub fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        Ok(Self {
            focus_manager,
            mode: FullscreenMode::Lyrics,
            lyrics: None,
            lyrics_offset: 0.0,
            artwork_palette: ArtworkPalette {
                background: utils::YT_BG,
                accent: utils::YT_RED,
                wash: [0.2, 0.1, 0.15],
            },
            show_controls: true,
            idle_timer: 0.0,
        })
    }

    fn extract_palette(&mut self, _image_url: &str) {
        // Extract color palette from album art
        // Would use image processing to get dominant colors
    }
}

impl super::Screen for NowPlayingFullscreenScreen {
    fn screen_type(&self) -> super::ScreenType {
        super::ScreenType::NowPlayingFullscreen
    }

    fn enter(&mut self, sm: &mut super::ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {
        self.show_controls = true;
        self.idle_timer = 0.0;

        // Load lyrics
        if let Some(track) = player.current_track() {
            self.lyrics = None; // Would load asynchronously
            self.extract_palette(&track.thumbnail_url);
        }
    }

    fn exit(&mut self) {}

    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()> {
        // Idle timer for auto-hiding controls
        if player.is_playing() {
            self.idle_timer += dt;
            if self.idle_timer > 3.0 {
                self.show_controls = false;
            }
        } else {
            self.idle_timer = 0.0;
            self.show_controls = true;
        }

        // Update lyrics offset
        if self.mode == FullscreenMode::Lyrics {
            if let Some(track) = player.current_track() {
                if let Some(lyrics) = &self.lyrics {
                    if let Some(lines) = &lyrics.lines {
                        let duration = player.duration().as_secs_f32();
                        if duration > 0.0 {
                            let progress = player.progress();
                            let target_offset = progress * lines.len() as f32 * 60.0;
                            self.lyrics_offset = utils::lerp(self.lyrics_offset, target_offset, dt * 3.0);
                        }
                    }
                }
            }
        }

        Ok(())
    }

    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> {
        if let Some(track) = player.current_track() {
            let ui = renderer.ui_renderer();
            let gl = &renderer.gl;
            let shader = &renderer.shader;

            // Fullscreen background with artwork colors
            ui.draw_rect(gl, shader, 0.0, 0.0, 1920.0, 1080.0,
                [self.artwork_palette.background[0], self.artwork_palette.background[1], self.artwork_palette.background[2], 1.0], 0.0);

            // Ambient artwork glow layers
            self.render_ambient_glow(ui, renderer)?;

            // Large artwork on left (hero)
            let art_size = 500.0;
            let art_x = 120.0;
            let art_y = (1080.0 - art_size) * 0.5;
            let texture = renderer.texture_manager().get_or_load(&track.thumbnail_url)?;
            ui.draw_rounded_image(gl, shader, texture, art_x, art_y, art_size, art_size, 36.0);

            // Artwork ambient glow behind it
            self.render_artwork_glow(ui, renderer, art_x, art_y, art_size)?;

            // Track info on right of artwork
            let info_x = art_x + art_size + 80.0;
            ui.draw_text(gl, shader, &track.name, info_x, art_y + 50.0, 60.0, utils::YT_TEXT, "manrope_bold");
            ui.draw_text(gl, shader, &track.artist, info_x, art_y + 130.0, 32.0, utils::YT_TEXT_SECONDARY, "manrope_medium");

            // Progress bar
            let progress = player.progress();
            let bar_w = 800.0;
            let bar_y = art_y + 200.0;
            ui.draw_rect(gl, shader, info_x, bar_y, bar_w, 12.0, [0.3, 0.3, 0.4, 1.0], 6.0);
            ui.draw_rect(gl, shader, info_x, bar_y, bar_w * progress, 12.0, utils::YT_RED, 6.0);

            // Time
            let pos = player.position();
            let dur = player.duration();
            ui.draw_text(gl, shader, &utils::format_duration(pos), info_x, bar_y + 30.0, 24.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
            ui.draw_text(gl, shader, &utils::format_duration(dur), info_x + bar_w - 80.0, bar_y + 30.0, 24.0, utils::YT_TEXT_SECONDARY, "manrope_medium");

            // Controls (fade in/out based on idle)
            if self.show_controls {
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

            // Entry hint (Esc to exit)
            if self.idle_timer < 3.0 {
                ui.draw_rect(gl, shader, 800.0, 50.0, 320.0, 60.0, [0.0, 0.0, 0.0, 0.8], 12.0);
                ui.draw_text(gl, shader, "Press ESC to exit", 820.0, 70.0, 24.0, utils::YT_TEXT, "manrope_medium");
            }
        }
        Ok(())
    }

    fn handle_input(&mut self, action: NavAction, sm: &mut super::ScreenManager, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool {
        // Reset idle timer on any input
        self.idle_timer = 0.0;
        self.show_controls = true;

        match action {
            NavAction::Arrow(_, Direction::Left) => {
                if self.mode != FullscreenMode::Lyrics {
                    self.mode = FullscreenMode::Lyrics;
                    return true;
                }
            }
            NavAction::Arrow(_, Direction::Right) => {
                if self.mode != FullscreenMode::Queue {
                    self.mode = FullscreenMode::Queue;
                    return true;
                }
            }
            NavAction::Arrow(_, Direction::Up) => {
                if self.mode == FullscreenMode::Lyrics {
                    self.lyrics_offset = (self.lyrics_offset - 240.0).max(0.0);
                    return true;
                }
            }
            NavAction::Arrow(_, Direction::Down) => {
                if self.mode == FullscreenMode::Lyrics {
                    if let Some(lyrics) = &self.lyrics {
                        if let Some(lines) = &lyrics.lines {
                            let max_offset = (lines.len() as f32 * 60.0).max(0.0);
                            self.lyrics_offset = (self.lyrics_offset + 240.0).min(max_offset);
                        }
                    }
                    return true;
                }
            }
            NavAction::Press(_) => {
                let _ = player.toggle_play_pause();
                return true;
            }
            _ => {}
        }
        false
    }
}

impl NowPlayingFullscreenScreen {
    fn render_ambient_glow(&self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer) -> Result<()> {
        let gl = &renderer.gl;
        let shader = &renderer.shader;

        // Two radial gradients for ambient lighting
        // This is a simplified version - real implementation would use shader effects

        // Warm glow bottom right
        let bg = self.artwork_palette.background;
        let wash = self.artwork_palette.wash;
        let accent = self.artwork_palette.accent;

        // Layer 1: Background wash
        ui.draw_rect(gl, shader, 0.0, 0.0, 1920.0, 1080.0,
            [bg[0] * 0.9, bg[1] * 0.9, bg[2] * 0.9, 1.0], 0.0);

        // Layer 2: Accent glow (simplified as rect)
        ui.draw_rect(gl, shader, 1200.0, 500.0, 800.0, 600.0,
            [accent[0] * 0.15, accent[1] * 0.15, accent[2] * 0.15, 0.3], 0.0);

        // Layer 3: Wash glow
        ui.draw_rect(gl, shader, 200.0, 200.0, 600.0, 500.0,
            [wash[0] * 0.2, wash[1] * 0.2, wash[2] * 0.2, 0.2], 0.0);

        Ok(())
    }

    fn render_artwork_glow(&self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer, x: f32, y: f32, size: f32) -> Result<()> {
        let gl = &renderer.gl;
        let shader = &renderer.shader;

        // Glow behind artwork
        let accent = self.artwork_palette.accent;
        let glow_size = size * 1.4;

        ui.draw_rect(gl, shader,
            x - (glow_size - size) * 0.5,
            y - (glow_size - size) * 0.5,
            glow_size, glow_size,
            [accent[0] * 0.13, accent[1] * 0.13, accent[2] * 0.13, 0.3], 0.0);

        Ok(())
    }

    fn render_controls(&self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer, x: f32, y: f32, player: &Player) -> Result<()> {
        let gl = &renderer.gl;
        let shader = &renderer.shader;

        let btn_size = 104.0;
        let gap = 30.0;

        // Shuffle
        let shuffle_active = player.shuffle();
        ui.draw_rect(gl, shader, x, y, btn_size, btn_size,
            if shuffle_active { utils::YT_RED } else { utils::YT_SURFACE }, btn_size * 0.5);
        ui.draw_text(gl, shader, "⇄", x + 30.0, y + 20.0, 58.0, utils::YT_TEXT, "icons");

        // Previous
        ui.draw_rect(gl, shader, x + btn_size + gap, y, btn_size, btn_size, utils::YT_SURFACE, btn_size * 0.5);
        ui.draw_text(gl, shader, "⏮", x + btn_size + gap + 30.0, y + 20.0, 58.0, utils::YT_TEXT, "icons");

        // Play/Pause
        let play_size = 132.0;
        let play_x = x + 2 * (btn_size + gap);
        let play_y = y - (play_size - btn_size) * 0.5;
        ui.draw_rect(gl, shader, play_x, play_y, play_size, play_size, utils::YT_TEXT, play_size * 0.5);
        let icon = if player.is_playing() { "⏸" } else { "▶" };
        ui.draw_text(gl, shader, icon, play_x + 40.0, play_y + 20.0, 72.0, utils::YT_BG, "icons");

        // Next
        let next_x = play_x + play_size + gap;
        ui.draw_rect(gl, shader, next_x, y, btn_size, btn_size, utils::YT_SURFACE, btn_size * 0.5);
        ui.draw_text(gl, shader, "⏭", next_x + 30.0, y + 20.0, 58.0, utils::YT_TEXT, "icons");

        // Repeat
        let repeat_mode = player.repeat_mode();
        let repeat_active = repeat_mode != crate::player::RepeatMode::Off;
        ui.draw_rect(gl, shader, next_x + btn_size + gap, y, btn_size, btn_size,
            if repeat_active { utils::YT_RED } else { utils::YT_SURFACE }, btn_size * 0.5);
        let repeat_icon = match repeat_mode {
            crate::player::RepeatMode::One => "🔂",
            crate::player::RepeatMode::All => "🔁",
            _ => "🔁",
        };
        ui.draw_text(gl, shader, repeat_icon, next_x + btn_size + gap + 30.0, y + 20.0, 58.0, utils::YT_TEXT, "icons");

        Ok(())
    }

    fn render_mode_tabs(&self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer, x: f32, y: f32) -> Result<()> {
        let gl = &renderer.gl;
        let shader = &renderer.shader;

        let tabs = [("Lyrics", FullscreenMode::Lyrics), ("Queue", FullscreenMode::Queue)];
        let tab_w = 140.0;
        let tab_h = 72.0;

        for (i, (label, mode)) in tabs.iter().enumerate() {
            let tab_x = x + i as f32 * (tab_w + 22.0);
            let active = self.mode == *mode;
            let bg = if active { [1.0, 1.0, 1.0, 0.14] } else { [1.0, 1.0, 1.0, 0.06] };
            let text_color = if active { utils::YT_TEXT } else { utils::YT_TEXT_SECONDARY };

            ui.draw_rect(gl, shader, tab_x, y, tab_w, tab_h, bg, tab_h * 0.5);
            ui.draw_text(gl, shader, label, tab_x + 20.0, y + 18.0, 26.0, text_color, "manrope_bold");
        }

        Ok(())
    }

    fn render_lyrics_panel(&self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer, x: f32, y: f32, w: f32, h: f32) -> Result<()> {
        let gl = &renderer.gl;
        let shader = &renderer.shader;

        ui.draw_rect(gl, shader, x, y, w, h, [0.0, 0.0, 0.0, 0.4], 28.0);

        if let Some(lyrics) = &self.lyrics {
            if let Some(lines) = &lyrics.lines {
                let line_h = 60.0;
                for (i, line) in lines.iter().enumerate() {
                    let line_y = y + 30.0 + i as f32 * line_h - self.lyrics_offset;
                    if line_y > y - line_h && line_y < y + h {
                        let color = if i as f32 * line_h - self.lyrics_offset < 100.0 {
                            utils::YT_TEXT
                        } else {
                            utils::YT_TEXT_SECONDARY
                        };
                        ui.draw_text(gl, shader, &line.text, x + 40.0, line_y, 34.0, color, "manrope_bold");
                    }
                }
            } else {
                ui.draw_text(gl, shader, "No lyrics available for this song.", x + 40.0, y + h * 0.5, 34.0, utils::YT_TEXT_SECONDARY, "manrope_bold");
            }
        } else {
            ui.draw_text(gl, shader, "Loading lyrics…", x + 40.0, y + h * 0.5, 34.0, utils::YT_TEXT_SECONDARY, "manrope_bold");
        }

        Ok(())
    }

    fn render_queue_panel(&self, ui: &mut crate::render::UiRenderer, renderer: &mut Renderer, x: f32, y: f32, w: f32, h: f32, player: &Player) -> Result<()> {
        let gl = &renderer.gl;
        let shader = &renderer.shader;

        let queue = player.queue();
        let current_idx = player.current_index();

        if queue.is_empty() {
            ui.draw_text(gl, shader, "The queue is empty.", x + 40.0, y + h * 0.5, 34.0, utils::YT_TEXT_SECONDARY, "manrope_bold");
            return Ok(());
        }

        let row_h = 80.0;
        let visible = (h / row_h) as usize + 1;

        for i in 0..visible.min(queue.len()) {
            let track = &queue[i];
            let row_y = y + 20.0 + i as f32 * row_h;

            let bg = if i == current_idx { [0.2, 0.15, 0.2, 1.0] } else { utils::YT_SURFACE };
            ui.draw_rect(gl, shader, x, row_y, w - 40.0, row_h - 10.0, bg, 12.0);

            let texture = renderer.texture_manager().get_or_load(&track.thumbnail_url)?;
            ui.draw_rounded_image(gl, shader, texture, x + 16.0, row_y + 8.0, 64.0, 64.0, 14.0);

            let prefix = if i == current_idx { "♪ " } else { &format!("{}. ", i + 1) };
            ui.draw_text(gl, shader, &format!("{}{}", prefix, track.name), x + 100.0, row_y + 10.0, 26.0, utils::YT_TEXT, "manrope_bold");
            ui.draw_text(gl, shader, &track.artist, x + 100.0, row_y + 42.0, 22.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
        }

        Ok(())
    }
}