// Detail Screen - Album, Artist, Playlist detail view

use anyhow::Result;
use std::sync::Arc;
use parking_lot::RwLock;

use crate::api::{YoutubeMusicClient, Album, Artist, Playlist, Track, ShelfSection, ShelfItem};
use crate::auth::AuthManager;
use crate::player::Player;
use crate::render::Renderer;
use crate::ui::{FocusManager, FocusKey, Direction, NavAction, Component, Container, Button, Rect};
use crate::utils;

pub struct DetailScreen {
    focus_manager: Arc<RwLock<FocusManager>>,
    detail_type: DetailType,
    detail_id: String,
    album: Option<Album>,
    artist: Option<Artist>,
    playlist: Option<Playlist>,
    loading: bool,
    error: Option<String>,
    selected_tab: usize,
    play_button: Option<Button>,
    shuffle_button: Option<Button>,
    shelf_focused: Option<(usize, usize)>,
    needs_rebuild: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailType {
    Album,
    Artist,
    Playlist,
}

impl DetailScreen {
    pub fn new(focus_manager: Arc<RwLock<FocusManager>>) -> Result<Self> {
        Ok(Self {
            focus_manager,
            detail_type: DetailType::Album,
            detail_id: String::new(),
            album: None,
            artist: None,
            playlist: None,
            loading: true,
            error: None,
            selected_tab: 0,
            play_button: None,
            shuffle_button: None,
            shelf_focused: None,
            needs_rebuild: true,
        })
    }

    fn rebuild_ui(&mut self) {
        if !self.needs_rebuild {
            return;
        }

        let mut fm = self.focus_manager.write();
        self.play_button = Some(Button::new(&mut *fm, 400.0, 500.0, 200.0, 100.0, "▶ Play"));
        self.shuffle_button = Some(Button::new(&mut *fm, 650.0, 500.0, 200.0, 100.0, "⇄ Shuffle"));
        self.needs_rebuild = false;
    }

    fn set_detail(&mut self, detail_type: DetailType, id: String) {
        self.detail_type = detail_type;
        self.detail_id = id;
        self.loading = true;
        self.error = None;
        self.album = None;
        self.artist = None;
        self.playlist = None;
        self.needs_rebuild = true;
    }
}

impl super::Screen for DetailScreen {
    fn screen_type(&self) -> super::ScreenType {
        super::ScreenType::Detail
    }

    fn enter(&mut self, sm: &mut super::ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {
        self.needs_rebuild = true;

        // Load detail data based on type
        let client = client.clone();
        let detail_type = self.detail_type;
        let detail_id = self.detail_id.clone();

        tokio::spawn(async move {
            match detail_type {
                DetailType::Album => {
                    let _ = client.get_album(&detail_id).await;
                }
                DetailType::Artist => {
                    let _ = client.get_artist(&detail_id).await;
                }
                DetailType::Playlist => {
                    let _ = client.get_playlist(&detail_id).await;
                }
            }
        });
    }

    fn exit(&mut self) {}

    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> Result<()> {
        self.rebuild_ui();
        Ok(())
    }

    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> Result<()> {

        // Background
        renderer.draw_rect( 340.0, 0.0, 1580.0, 1080.0, utils::YT_BG, 0.0);

        if self.loading {
            renderer.draw_text( "Loading…", 1100.0, 540.0, 34.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
        } else if let Some(err) = &self.error {
            renderer.draw_text( &format!("Couldn't load this page: {}", err), 400.0, 540.0, 28.0, utils::YT_RED, "manrope_medium");
        } else {
            match self.detail_type {
                DetailType::Album => {
                    if let Some(album) = self.album.clone() {
                        self.render_album_detail(renderer, &album, player)?;
                    }
                }
                DetailType::Artist => {
                    if let Some(artist) = self.artist.clone() {
                        self.render_artist_detail(renderer, &artist, player)?;
                    }
                }
                DetailType::Playlist => {
                    if let Some(playlist) = self.playlist.clone() {
                        self.render_playlist_detail(renderer, &playlist, player)?;
                    }
                }
            }
        }

        Ok(())
    }

    fn handle_input(&mut self, action: NavAction, sm: &mut super::ScreenManager, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool {
        match action {
            NavAction::Arrow(_, Direction::Left) => {
                sm.go_back(player, client, auth);
                true
            }
            NavAction::Arrow(_, Direction::Up) => {
                // Navigate to play/shuffle buttons or shelves
                if self.shelf_focused.is_some() {
                    let (section_idx, _) = self.shelf_focused.unwrap();
                    if section_idx > 0 {
                        self.shelf_focused = Some((section_idx - 1, 0));
                    } else {
                        self.shelf_focused = None;
                    }
                }
                true
            }
            NavAction::Arrow(_, Direction::Down) => {
                if self.shelf_focused.is_none() {
                    self.shelf_focused = Some((0, 0));
                } else {
                    let (section_idx, _) = self.shelf_focused.unwrap();
                    // Would check if more sections
                }
                true
            }
            NavAction::Press(_) => {
                if let Some(btn) = &self.play_button {
                    // Check if play button pressed
                    if let Some(album) = &self.album {
                        let tracks: Vec<Track> = album.tracks.clone();
                        if !tracks.is_empty() {
                            let _ = player.set_queue(tracks, 0);
                            let _ = player.play();
                            sm.navigate_to(super::ScreenType::NowPlayingFullscreen, player, client, auth);
                        }
                    } else if let Some(playlist) = &self.playlist {
                        let tracks: Vec<Track> = playlist.tracks.clone();
                        if !tracks.is_empty() {
                            let _ = player.set_queue(tracks, 0);
                            let _ = player.play();
                            sm.navigate_to(super::ScreenType::NowPlayingFullscreen, player, client, auth);
                        }
                    }
                }
                true
            }
            _ => false,
        }
    }
}

impl DetailScreen {
    fn render_album_detail(&mut self, renderer: &mut Renderer, album: &Album, player: &Player) -> Result<()> {
                // Artwork
        let art_size = 340.0;
        let art_x = 400.0;
        let art_y = 60.0;
        let texture = renderer.load_texture(&album.thumbnail_url)?;
        renderer.draw_rounded_image( texture, art_x, art_y, art_size, art_size, 26.0);

        // Info
        let info_x = art_x + art_size + 56.0;
        renderer.draw_text( &album.name, info_x, art_y + 10.0, 58.0, utils::YT_TEXT, "manrope_bold");
        renderer.draw_text( &album.artist, info_x, art_y + 100.0, 30.0, utils::YT_TEXT_SECONDARY, "manrope_medium");

        // Play/Shuffle buttons
        if let Some(btn) = &self.play_button {
            let focused = false;
            let bg = if focused { utils::YT_TEXT } else { utils::YT_RED };
            let text_color = if focused { utils::YT_BG } else { utils::YT_TEXT };

            renderer.draw_rect( info_x, art_y + 150.0, 200.0, 100.0, bg, 50.0);
            renderer.draw_text( "▶ Play", info_x + 40.0, art_y + 178.0, 32.0, text_color, "manrope_bold");
        }

        if let Some(btn) = &self.shuffle_button {
            let focused = false;
            let bg = if focused { utils::YT_TEXT } else { utils::YT_SURFACE };
            let text_color = if focused { utils::YT_BG } else { utils::YT_TEXT };

            renderer.draw_rect( info_x + 250.0, art_y + 150.0, 200.0, 100.0, bg, 50.0);
            renderer.draw_text( "⇄ Shuffle", info_x + 270.0, art_y + 178.0, 32.0, text_color, "manrope_bold");
        }

        // Tracks
        if !album.tracks.is_empty() {
            renderer.draw_text( "Tracks", 400.0, 480.0, 34.0, utils::YT_TEXT, "manrope_bold");

            for (i, track) in album.tracks.iter().enumerate().take(12) {
                let y = 530.0 + i as f32 * 116.0;
                let focused = self.shelf_focused == Some((0, i));

                let bg = if focused { [0.3, 0.3, 0.4, 1.0] } else { utils::YT_SURFACE };
                renderer.draw_rect( 400.0, y, 1200.0, 100.0, bg, 12.0);

                let prefix = if player.current_track().map(|t| t.id == track.id).unwrap_or(false) {
                    "♪"
                } else {
                    &format!("{}. ", i + 1)
                };
                let color = if player.current_track().map(|t| t.id == track.id).unwrap_or(false) {
                    utils::YT_RED
                } else {
                    utils::YT_TEXT_SECONDARY
                };
                renderer.draw_text( prefix, 420.0, y + 20.0, 30.0, color, "manrope_bold");

                let texture = renderer.load_texture(&track.thumbnail_url)?;
                renderer.draw_rounded_image( texture, 500.0, y + 8.0, 84.0, 84.0, 14.0);

                renderer.draw_text( &track.name, 610.0, y + 10.0, 26.0, utils::YT_TEXT, "manrope_bold");
                renderer.draw_text( &track.artist, 610.0, y + 42.0, 22.0, utils::YT_TEXT_SECONDARY, "manrope_medium");

                if let Some(dur) = track.duration {
                    renderer.draw_text( &utils::format_duration(std::time::Duration::from_secs(dur as u64)), 1500.0, y + 38.0, 24.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
                }
            }
        }
        Ok(())
    }

    fn render_artist_detail(&mut self, renderer: &mut Renderer, artist: &Artist, player: &Player) -> Result<()> {
                // Artwork (circular)
        let art_size = 340.0;
        let art_x = 400.0;
        let art_y = 60.0;
        if let Some(url) = &artist.thumbnail_url {
            let texture = renderer.load_texture(url)?;
            renderer.draw_rounded_image( texture, art_x, art_y, art_size, art_size, 170.0);
        } else {
            renderer.draw_rect( art_x, art_y, art_size, art_size, utils::YT_SURFACE, 170.0);
            renderer.draw_text( "👤", art_x + 100.0, art_y + 120.0, 100.0, utils::YT_TEXT_SECONDARY, "icons");
        }

        // Info
        let info_x = art_x + art_size + 56.0;
        renderer.draw_text( &artist.name, info_x, art_y + 10.0, 58.0, utils::YT_TEXT, "manrope_bold");
        renderer.draw_text( "Artist", info_x, art_y + 100.0, 30.0, utils::YT_TEXT_SECONDARY, "manrope_medium");

        // Play/Shuffle
        if let Some(btn) = &self.play_button {
            let focused = false;
            let bg = if focused { utils::YT_TEXT } else { utils::YT_RED };
            let text_color = if focused { utils::YT_BG } else { utils::YT_TEXT };

            renderer.draw_rect( info_x, art_y + 150.0, 200.0, 100.0, bg, 50.0);
            renderer.draw_text( "▶ Play", info_x + 40.0, art_y + 178.0, 32.0, text_color, "manrope_bold");
        }

        if let Some(btn) = &self.shuffle_button {
            let focused = false;
            let bg = if focused { utils::YT_TEXT } else { utils::YT_SURFACE };
            let text_color = if focused { utils::YT_BG } else { utils::YT_TEXT };

            renderer.draw_rect( info_x + 250.0, art_y + 150.0, 200.0, 100.0, bg, 50.0);
            renderer.draw_text( "⇄ Shuffle", info_x + 270.0, art_y + 178.0, 32.0, text_color, "manrope_bold");
        }

        // Shelves
        let shelves = [
            ("Top songs", &artist.top_songs),
            ("Albums", &Vec::new()), // Simplified
        ];

        let mut shelf_y = 480.0;
        for (section_idx, (title, items)) in shelves.iter().enumerate() {
            if items.is_empty() { continue; }

            renderer.draw_rect( 400.0, shelf_y, 8.0, 34.0, utils::YT_RED, 4.0);
            renderer.draw_text( title, 420.0, shelf_y, 34.0, utils::YT_TEXT, "manrope_bold");

            let item_y = shelf_y + 50.0;
            for (i, item) in items.iter().enumerate().take(6) {
                let x = 400.0 + i as f32 * 340.0;
                let texture = renderer.load_texture(item.thumbnail_url.as_str())?;
                renderer.draw_rounded_image( texture, x, item_y, 300.0, 300.0, 24.0);

                renderer.draw_text( &item.name, x, item_y + 320.0, 30.0, utils::YT_TEXT, "manrope_bold");
                renderer.draw_text( &item.artist, x, item_y + 355.0, 24.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
            }

            shelf_y += 420.0;
        }

        Ok(())
    }

    fn render_playlist_detail(&mut self, renderer: &mut Renderer, playlist: &Playlist, player: &Player) -> Result<()> {
                // Artwork
        let art_size = 340.0;
        let art_x = 400.0;
        let art_y = 60.0;
        if let Some(url) = &playlist.thumbnail_url {
            let texture = renderer.load_texture(url)?;
            renderer.draw_rounded_image( texture, art_x, art_y, art_size, art_size, 26.0);
        } else {
            renderer.draw_rect( art_x, art_y, art_size, art_size, utils::YT_SURFACE, 26.0);
            renderer.draw_text( "📋", art_x + 100.0, art_y + 120.0, 100.0, utils::YT_TEXT_SECONDARY, "icons");
        }

        // Info
        let info_x = art_x + art_size + 56.0;
        renderer.draw_text( &playlist.name, info_x, art_y + 10.0, 58.0, utils::YT_TEXT, "manrope_bold");
        renderer.draw_text( &format!("{} tracks", playlist.track_count), info_x, art_y + 100.0, 30.0, utils::YT_TEXT_SECONDARY, "manrope_medium");

        // Play/Shuffle
        if let Some(btn) = &self.play_button {
            let focused = false;
            let bg = if focused { utils::YT_TEXT } else { utils::YT_RED };
            let text_color = if focused { utils::YT_BG } else { utils::YT_TEXT };

            renderer.draw_rect( info_x, art_y + 150.0, 200.0, 100.0, bg, 50.0);
            renderer.draw_text( "▶ Play", info_x + 40.0, art_y + 178.0, 32.0, text_color, "manrope_bold");
        }

        if let Some(btn) = &self.shuffle_button {
            let focused = false;
            let bg = if focused { utils::YT_TEXT } else { utils::YT_SURFACE };
            let text_color = if focused { utils::YT_BG } else { utils::YT_TEXT };

            renderer.draw_rect( info_x + 250.0, art_y + 150.0, 200.0, 100.0, bg, 50.0);
            renderer.draw_text( "⇄ Shuffle", info_x + 270.0, art_y + 178.0, 32.0, text_color, "manrope_bold");
        }

        // Tracks
        if !playlist.tracks.is_empty() {
            renderer.draw_text( "Tracks", 400.0, 480.0, 34.0, utils::YT_TEXT, "manrope_bold");

            for (i, track) in playlist.tracks.iter().enumerate().take(12) {
                let y = 530.0 + i as f32 * 116.0;
                let focused = self.shelf_focused == Some((0, i));

                let bg = if focused { [0.3, 0.3, 0.4, 1.0] } else { utils::YT_SURFACE };
                renderer.draw_rect( 400.0, y, 1200.0, 100.0, bg, 12.0);

                let prefix = if player.current_track().map(|t| t.id == track.id).unwrap_or(false) {
                    "♪"
                } else {
                    &format!("{}. ", i + 1)
                };
                let color = if player.current_track().map(|t| t.id == track.id).unwrap_or(false) {
                    utils::YT_RED
                } else {
                    utils::YT_TEXT_SECONDARY
                };
                renderer.draw_text( prefix, 420.0, y + 20.0, 30.0, color, "manrope_bold");

                let texture = renderer.load_texture(&track.thumbnail_url)?;
                renderer.draw_rounded_image( texture, 500.0, y + 8.0, 84.0, 84.0, 14.0);

                renderer.draw_text( &track.name, 610.0, y + 10.0, 26.0, utils::YT_TEXT, "manrope_bold");
                renderer.draw_text( &track.artist, 610.0, y + 42.0, 22.0, utils::YT_TEXT_SECONDARY, "manrope_medium");

                if let Some(dur) = track.duration {
                    renderer.draw_text( &utils::format_duration(std::time::Duration::from_secs(dur as u64)), 1500.0, y + 38.0, 24.0, utils::YT_TEXT_SECONDARY, "manrope_medium");
                }
            }
        }
        Ok(())
    }
}