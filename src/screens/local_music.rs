// Local Music Screen - USB drive / folder browser

use anyhow::Result;
use std::sync::Arc;
use parking_lot::RwLock;

use crate::api::{YoutubeMusicClient, LocalFolder, Track};
use crate::auth::AuthManager;
use crate::player::Player;
use crate::render::Renderer;
use crate::ui::{FocusManager, FocusKey, Direction, NavAction, Component, Container, Button, Rect};
use crate::utils;

pub struct LocalMusicScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    folders: Vec<LocalFolder>,
    current_path: Vec<LocalFolder>, // breadcrumbs
    loading: bool,
    error: Option<String>,
    selected_index: usize,
    rescan_button: Option<Button>,
    up_button: Option<Button>,
    folder_buttons: Vec<Button>,
    track_buttons: Vec<Button>,
    needs_rebuild: bool,
}

impl LocalMusicScreen {
    pub fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        Ok(Self {
            focus_manager,
            folders: Vec::new(),
            current_path: Vec::new(),
            loading: true,
            error: None,
            selected_index: 0,
            rescan_button: None,
            up_button: None,
            folder_buttons: Vec::new(),
            track_buttons: Vec::new(),
            needs_rebuild: true,
        })
    }

    fn rebuild_ui(&mut self) {
        if !self.needs_rebuild {
            return;
        }

        let mut fm = self.focus_manager.write();
        self.rescan_button = Some(Button::new(&mut *fm, 400.0, 60.0, 200.0, 80.0, "Rescan"));
        self.up_button = Some(Button::new(&mut *fm, 650.0, 60.0, 150.0, 80.0, "↑ Up"));

        self.folder_buttons.clear();
        self.track_buttons.clear();

        let start_y = 180.0;
        let all_items: Vec<(&LocalFolder, bool)> = self.folders.iter()
            .map(|f| (f, true))
            .chain(self.folders.iter().flat_map(|f| f.tracks.iter().map(move |t| (t, false))))
            .collect();

        for (i, (item, is_folder)) in all_items.iter().enumerate().take(20) {
            let y = start_y + i as f32 * 116.0;
            let btn = Button::new(&mut *fm, 400.0, y, 1200.0, 100.0, &format!("{}\n{}", item.name, if is_folder { "Folder" } else { "Track" }));
            if is_folder {
                self.folder_buttons.push(btn);
            } else {
                self.track_buttons.push(btn);
            }
        }

        self.needs_rebuild = false;
    }
}

impl super::Screen for LocalMusicScreen {
    fn screen_type(&self) -> super::ScreenType {
        super::ScreenType::LocalMusic
    }

    fn enter(&mut self, sm: &mut super::ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {
        self.loading = true;
        self.error = None;
        self.needs_rebuild = true;

        // Load local music
        // Would scan USB drives or configured folders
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
        ui.draw_text(gl, shader, "USB Music", 400.0, 60.0, 64.0, utils::YT_TEXT, "manrope_bold");

        // Breadcrumb / Up button
        if !self.current_path.is_empty() {
            if let Some(btn) = &self.up_button {
                let focused = false;
                let bg = if focused { utils::YT_TEXT } else { utils::YT_SURFACE };
                let text_color = if focused { utils::YT_BG } else { utils::YT_TEXT };

                ui.draw_rect(gl, shader, 650.0, 60.0, 150.0, 80.0, bg, 40.0);
                ui.draw_text(gl, shader, "↑ Up", 670.0, 80.0, 30.0, text_color, "manrope_bold");
            }
        }

        // Rescan button
        if let Some(btn) = &self.rescan_button {
            let focused = false;
            let bg = if focused { utils::YT_TEXT } else { utils::YT_SURFACE };
            let text_color = if focused { utils::YT_BG } else { utils::YT_TEXT };

            ui.draw_rect(gl, shader, 400.0, 60.0, 200.0, 80.0, bg, 40.0);
            ui.draw_text(gl, shader, "Rescan", 440.0, 80.0, 30.0, text_color, "manrope_bold");
        }

        // Content
        if self.loading {
            ui.draw_text(gl, shader, "Reading the folder…", 400.0, 300.0, 34.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
        } else if let Some(err) = &self.error {
            ui.draw_text(gl, shader, err, 400.0, 300.0, 28.0, utils::YT_RED, "manrope_medium");
        } else {
            let hint = "Files are read from a USB drive plugged into this TV. Plug one in and choose Rescan.";

            if self.folders.is_empty() && self.current_path.is_empty() {
                ui.draw_text(gl, shader, &format!("No audio files here. {}", hint), 400.0, 300.0, 28.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
            } else {
                let start_y = 180.0;
                for (i, folder) in self.folders.iter().enumerate() {
                    let y = start_y + i as f32 * 116.0;
                    let focused = self.selected_index == i && i < self.folders.len();

                    let bg = if focused { [0.3, 0.3, 0.4, 1.0] } else { utils::YT_SURFACE };
                    ui.draw_rect(gl, shader, 400.0, y, 1200.0, 100.0, bg, 12.0);

                    // Folder icon
                    ui.draw_text(gl, shader, "📁", 420.0, y + 20.0, 64.0, utils::YT_TEXT, "icons");
                    ui.draw_text(gl, shader, &folder.name, 510.0, y + 10.0, 30.0, utils::YT_TEXT, "manrope_bold");
                    ui.draw_text(gl, shader, &format!("{} playlists", folder.folders.len()), 510.0, y + 50.0, 22.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
                }

                // Tracks in current folder
                let track_offset = self.folders.len();
                for (i, track) in self.folders.first().map(|f| &f.tracks).unwrap_or(&Vec::new()).iter().enumerate() {
                    let y = start_y + (track_offset + i) as f32 * 116.0;
                    let focused = self.selected_index == track_offset + i;

                    let bg = if focused { [0.3, 0.3, 0.4, 1.0] } else { utils::YT_SURFACE };
                    ui.draw_rect(gl, shader, 400.0, y, 1200.0, 100.0, bg, 12.0);

                    // Track number / playing indicator
                    let prefix = if player.current_track().map(|t| t.id == track.id).unwrap_or(false) {
                        "♪"
                    } else {
                        &format!("{}. ", track_offset + i + 1)
                    };
                    let color = if player.current_track().map(|t| t.id == track.id).unwrap_or(false) {
                        utils::YT_RED
                    } else {
                        utils::YT_TEXT_SECONDARY
                    };
                    ui.draw_text(gl, shader, prefix, 420.0, y + 20.0, 30.0, color, "manrope_bold");

                    // Thumbnail
                    let texture = renderer.texture_manager().get_or_load(&track.thumbnail_url)?;
                    ui.draw_rounded_image(gl, shader, texture, 500.0, y + 8.0, 84.0, 84.0, 14.0);

                    // Title and artist
                    ui.draw_text(gl, shader, &track.name, 610.0, y + 10.0, 26.0, utils::YT_TEXT, "manrope_bold");
                    ui.draw_text(gl, shader, &track.artist, 610.0, y + 42.0, 22.0, utils::YT_TEXT_SECONDARY, "manrope_medium");

                    // Duration
                    if let Some(dur) = track.duration {
                        ui.draw_text(gl, shader, &utils::format_duration(std::time::Duration::from_secs(dur as u64)), 1500.0, y + 38.0, 24.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
                    }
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
                if self.selected_index > 0 {
                    self.selected_index -= 1;
                }
                true
            }
            NavAction::Arrow(_, Direction::Down) => {
                let total_items = self.folders.len() + self.folders.first().map(|f| f.tracks.len()).unwrap_or(0);
                if self.selected_index + 1 < total_items {
                    self.selected_index += 1;
                }
                true
            }
            NavAction::Press(_) => {
                // Check rescan button
                // Check up button
                // Check folders/tracks
                if self.selected_index < self.folders.len() {
                    // Enter folder
                    // Would push to current_path and load new folder
                } else {
                    // Play track
                    let track_idx = self.selected_index - self.folders.len();
                    if let Some(folder) = self.folders.first() {
                        if let Some(track) = folder.tracks.get(track_idx) {
                            // Play from this folder
                        }
                    }
                }
                true
            }
            _ => false,
        }
    }
}