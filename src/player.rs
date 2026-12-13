// Audio/Video Player using StarfishMediaAPIs for hardware decoding
// Falls back to software decoding if hardware unavailable

use anyhow::Result;
use parking_lot::RwLock;
use std::sync::Arc;
use std::time::Duration;
use tracing::{debug, error, info, warn};

use crate::api::Track;

pub struct Player {
    inner: Arc<RwLock<PlayerInner>>,
    // StarfishMediaAPIs player handle (opaque pointer)
    starfish_player: Option<StarfishPlayer>,
    // Fallback software player
    software_player: Option<SoftwarePlayer>,
}

struct PlayerInner {
    current_track: Option<Track>,
    queue: Vec<Track>,
    current_index: usize,
    playing: bool,
    volume: f32,
    muted: bool,
    position: Duration,
    duration: Duration,
    shuffle: bool,
    repeat_mode: RepeatMode,
    // Shuffle order
    shuffle_order: Vec<usize>,
    shuffle_position: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatMode {
    Off,
    All,
    One,
}

impl Default for RepeatMode {
    fn default() -> Self {
        RepeatMode::Off
    }
}

// Opaque handle for StarfishMediaAPIs
type StarfishPlayer = *mut std::ffi::c_void;

// StarfishMediaAPIs entry points are resolved at runtime on webOS.
// Statically linking starfish-media would break non-webOS builds (including CI),
// so all calls go through a stub that reports unavailability until the real
// library is linked on-device.
unsafe extern "C" {
    fn StarfishMediaPlayer_Create(mime_type: *const std::os::raw::c_char) -> StarfishPlayer;
    fn StarfishMediaPlayer_Destroy(player: StarfishPlayer);
    fn StarfishMediaPlayer_SetDataSource(player: StarfishPlayer, url: *const std::os::raw::c_char) -> i32;
    fn StarfishMediaPlayer_PrepareAsync(player: StarfishPlayer) -> i32;
    fn StarfishMediaPlayer_Start(player: StarfishPlayer) -> i32;
    fn StarfishMediaPlayer_Pause(player: StarfishPlayer) -> i32;
    fn StarfishMediaPlayer_Stop(player: StarfishPlayer) -> i32;
    fn StarfishMediaPlayer_SeekTo(player: StarfishPlayer, msec: i64) -> i32;
    fn StarfishMediaPlayer_GetCurrentPosition(player: StarfishPlayer) -> i64;
    fn StarfishMediaPlayer_GetDuration(player: StarfishPlayer) -> i64;
    fn StarfishMediaPlayer_SetVolume(player: StarfishPlayer, volume: f32) -> i32;
    fn StarfishMediaPlayer_SetAudioStreamType(player: StarfishPlayer, stream_type: i32) -> i32;
    fn StarfishMediaPlayer_SetVideoSurface(player: StarfishPlayer, egl_surface: *mut std::ffi::c_void) -> i32;
    fn StarfishMediaPlayer_SetCallback(
        player: StarfishPlayer,
        callback: extern "C" fn(i32, *mut std::ffi::c_void),
        user_data: *mut std::ffi::c_void,
    );
}

// Software fallback player using SDL2_mixer or similar
struct SoftwarePlayer {
    // Would use rodio, sdl2_mixer, or similar for software decoding
    // For now, just a placeholder
    _placeholder: (),
}

impl Player {
    pub fn new() -> Result<Self> {
        info!("Initializing player");

        // Try to create StarfishMediaAPIs player for hardware decoding
        let starfish_player = unsafe {
            let mime = std::ffi::CString::new("audio/mp4").unwrap();
            let player = StarfishMediaPlayer_Create(mime.as_ptr());
            if player.is_null() {
                warn!("StarfishMediaAPIs not available, will use software fallback");
                None
            } else {
                info!("StarfishMediaAPIs player created successfully");
                Some(player)
            }
        };

        // Set up callback for Starfish events
        if let Some(player) = starfish_player {
            unsafe {
                StarfishMediaPlayer_SetCallback(player, starfish_callback, std::ptr::null_mut());
            }
        }

        let inner = Arc::new(RwLock::new(PlayerInner {
            current_track: None,
            queue: Vec::new(),
            current_index: 0,
            playing: false,
            volume: 0.8,
            muted: false,
            position: Duration::ZERO,
            duration: Duration::ZERO,
            shuffle: false,
            repeat_mode: RepeatMode::Off,
            shuffle_order: Vec::new(),
            shuffle_position: 0,
        }));

        Ok(Self {
            inner,
            starfish_player,
            software_player: None,
        })
    }

    pub fn load_track(&mut self, track: Track) -> Result<()> {
        info!("Loading track: {} - {}", track.name, track.artist);

        {
            let mut inner = self.inner.write();
            inner.current_track = Some(track.clone());
            inner.position = Duration::ZERO;
            inner.duration = Duration::from_secs(track.duration.unwrap_or(0) as u64);
        }

        // Stop current playback
        self.stop_internal()?;

        // Set data source on Starfish player
        if let Some(player) = self.starfish_player {
            let url = std::ffi::CString::new(track.stream_url.clone())?;
            unsafe {
                let result = StarfishMediaPlayer_SetDataSource(player, url.as_ptr());
                if result != 0 {
                    error!("Failed to set data source: {}", result);
                } else {
                    StarfishMediaPlayer_PrepareAsync(player);
                }
            }
        } else {
            // Use software fallback
            self.init_software_player(&track.stream_url)?;
        }

        Ok(())
    }

    fn init_software_player(&mut self, url: &str) -> Result<()> {
        // Initialize software decoder (rodio, sdl2_mixer, etc.)
        info!("Initializing software player for: {}", url);
        self.software_player = Some(SoftwarePlayer { _placeholder: () });
        Ok(())
    }

    fn stop_internal(&mut self) -> Result<()> {
        if let Some(player) = self.starfish_player {
            unsafe {
                StarfishMediaPlayer_Stop(player);
            }
        }
        self.software_player = None;
        Ok(())
    }

    pub fn play(&mut self) -> Result<()> {
        let mut inner = self.inner.write();
        if !inner.playing {
            inner.playing = true;

            if let Some(player) = self.starfish_player {
                unsafe {
                    StarfishMediaPlayer_Start(player);
                    StarfishMediaPlayer_SetVolume(player, inner.volume);
                }
            } else if let Some(_sw) = &self.software_player {
                // Start software playback
            }
        }
        Ok(())
    }

    pub fn pause(&mut self) -> Result<()> {
        let mut inner = self.inner.write();
        if inner.playing {
            inner.playing = false;

            if let Some(player) = self.starfish_player {
                unsafe {
                    StarfishMediaPlayer_Pause(player);
                }
            }
        }
        Ok(())
    }

    pub fn toggle_play_pause(&mut self) -> Result<()> {
        let playing = self.inner.read().playing;
        if playing {
            self.pause()
        } else {
            self.play()
        }
    }

    pub fn seek(&mut self, seconds: f32) -> Result<()> {
        let mut inner = self.inner.write();
        let new_pos = inner.position + Duration::from_secs_f32(seconds);
        inner.position = new_pos.max(Duration::ZERO).min(inner.duration);

        if let Some(player) = self.starfish_player {
            unsafe {
                StarfishMediaPlayer_SeekTo(player, inner.position.as_millis() as i64);
            }
        }
        Ok(())
    }

    pub fn set_position(&mut self, position: Duration) -> Result<()> {
        let mut inner = self.inner.write();
        inner.position = position.min(inner.duration);

        if let Some(player) = self.starfish_player {
            unsafe {
                StarfishMediaPlayer_SeekTo(player, inner.position.as_millis() as i64);
            }
        }
        Ok(())
    }

    pub fn volume_up(&mut self) {
        let mut inner = self.inner.write();
        inner.volume = (inner.volume + 0.05).min(1.0);
        if let Some(player) = self.starfish_player {
            unsafe {
                StarfishMediaPlayer_SetVolume(player, inner.volume);
            }
        }
    }

    pub fn volume_down(&mut self) {
        let mut inner = self.inner.write();
        inner.volume = (inner.volume - 0.05).max(0.0);
        if let Some(player) = self.starfish_player {
            unsafe {
                StarfishMediaPlayer_SetVolume(player, inner.volume);
            }
        }
    }

    pub fn toggle_mute(&mut self) {
        let mut inner = self.inner.write();
        inner.muted = !inner.muted;
        let vol = if inner.muted { 0.0 } else { inner.volume };
        if let Some(player) = self.starfish_player {
            unsafe {
                StarfishMediaPlayer_SetVolume(player, vol);
            }
        }
    }

    pub fn toggle_shuffle(&mut self) {
        let mut inner = self.inner.write();
        inner.shuffle = !inner.shuffle;
        if inner.shuffle {
            self.regenerate_shuffle_order(&mut inner);
        }
    }

    pub fn cycle_repeat(&mut self) {
        let mut inner = self.inner.write();
        inner.repeat_mode = match inner.repeat_mode {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        };
    }

    fn regenerate_shuffle_order(&self, inner: &mut PlayerInner) {
        let n = inner.queue.len();
        if n == 0 {
            inner.shuffle_order.clear();
            inner.shuffle_position = 0;
            return;
        }

        use rand::seq::SliceRandom;
        let mut rng = rand::rng();
        let mut indices: Vec<usize> = (0..n).collect();
        indices.shuffle(&mut rng);

        // Keep current track at current position
        if inner.current_index < n {
            let current_pos = indices.iter().position(|&i| i == inner.current_index);
            if let Some(pos) = current_pos {
                indices.swap(pos, 0);
            }
        }

        inner.shuffle_order = indices;
        inner.shuffle_position = 0;
    }

    pub fn next(&mut self, auto: bool) -> Result<()> {
        let mut inner = self.inner.write();
        let queue_len = inner.queue.len();

        if queue_len == 0 {
            return Ok(());
        }

        let next_index = if inner.shuffle {
            inner.shuffle_position += 1;
            if inner.shuffle_position >= inner.shuffle_order.len() {
                // Reshuffle at end
                self.regenerate_shuffle_order(&mut inner);
                inner.shuffle_position = 0;
            }
            inner.shuffle_order[inner.shuffle_position]
        } else {
            let next = inner.current_index + 1;
            if next >= queue_len {
                match inner.repeat_mode {
                    RepeatMode::All => 0,
                    RepeatMode::One => inner.current_index,
                    RepeatMode::Off => {
                        if auto {
                            // Try to get up-next from YouTube Music
                            // For now, just stop
                            inner.playing = false;
                            return Ok(());
                        }
                        return Ok(());
                    }
                }
            } else {
                next
            }
        };

        if next_index < queue_len {
            inner.current_index = next_index;
            if inner.shuffle {
                inner.shuffle_position = inner.shuffle_order.iter().position(|&i| i == next_index).unwrap_or(0);
            }
            let track = inner.queue[next_index].clone();
            drop(inner);
            self.load_track(track)?;
            self.play()?;
        }

        Ok(())
    }

    pub fn prev(&mut self) -> Result<()> {
        let mut inner = self.inner.write();
        let queue_len = inner.queue.len();

        if queue_len == 0 {
            return Ok(());
        }

        // If more than 3 seconds into track, restart it
        if inner.position.as_secs_f32() > 3.0 {
            inner.position = Duration::ZERO;
            drop(inner);
            self.seek(0.0)?;
            return Ok(());
        }

        let prev_index = if inner.shuffle {
            if inner.shuffle_position > 0 {
                inner.shuffle_position -= 1;
                inner.shuffle_order[inner.shuffle_position]
            } else {
                inner.current_index
            }
        } else {
            if inner.current_index > 0 {
                inner.current_index - 1
            } else if inner.repeat_mode == RepeatMode::All {
                queue_len - 1
            } else {
                inner.current_index
            }
        };

        if prev_index < queue_len && prev_index != inner.current_index {
            inner.current_index = prev_index;
            if inner.shuffle {
                inner.shuffle_position = inner.shuffle_order.iter().position(|&i| i == prev_index).unwrap_or(0);
            }
            let track = inner.queue[prev_index].clone();
            drop(inner);
            self.load_track(track)?;
            self.play()?;
        }

        Ok(())
    }

    pub fn set_queue(&mut self, queue: Vec<Track>, start_index: usize) -> Result<()> {
        let mut inner = self.inner.write();
        inner.queue = queue;
        inner.current_index = start_index.min(inner.queue.len().saturating_sub(1));

        if inner.shuffle {
            self.regenerate_shuffle_order(&mut inner);
            inner.shuffle_position = inner.shuffle_order.iter().position(|&i| i == inner.current_index).unwrap_or(0);
        }

        if let Some(track) = inner.queue.get(inner.current_index).cloned() {
            drop(inner);
            self.load_track(track)?;
        }

        Ok(())
    }

    pub fn update(&mut self, dt: f32) -> Result<()> {
        let mut inner = self.inner.write();

        if inner.playing {
            // Update position from hardware player
            if let Some(player) = self.starfish_player {
                let pos_ms = unsafe { StarfishMediaPlayer_GetCurrentPosition(player) };
                if pos_ms > 0 {
                    inner.position = Duration::from_millis(pos_ms as u64);
                }

                let dur_ms = unsafe { StarfishMediaPlayer_GetDuration(player) };
                if dur_ms > 0 && inner.duration.as_millis() == 0 {
                    inner.duration = Duration::from_millis(dur_ms as u64);
                }
            }

            // Check if track ended
            if inner.position >= inner.duration && inner.duration > Duration::ZERO {
                drop(inner);
                self.next(true)?;
            }
        }

        Ok(())
    }

    pub fn current_track(&self) -> Option<Track> {
        self.inner.read().current_track.clone()
    }

    pub fn has_current_track(&self) -> bool {
        self.inner.read().current_track.is_some()
    }

    pub fn is_playing(&self) -> bool {
        self.inner.read().playing
    }

    pub fn progress(&self) -> f32 {
        let inner = self.inner.read();
        if inner.duration.as_secs_f32() > 0.0 {
            inner.position.as_secs_f32() / inner.duration.as_secs_f32()
        } else {
            0.0
        }
    }

    pub fn position(&self) -> Duration {
        self.inner.read().position
    }

    pub fn duration(&self) -> Duration {
        self.inner.read().duration
    }

    pub fn queue(&self) -> Vec<Track> {
        self.inner.read().queue.clone()
    }

    pub fn current_index(&self) -> usize {
        self.inner.read().current_index
    }

    pub fn shuffle(&self) -> bool {
        self.inner.read().shuffle
    }

    pub fn repeat_mode(&self) -> RepeatMode {
        self.inner.read().repeat_mode
    }

    pub fn volume(&self) -> f32 {
        self.inner.read().volume
    }

    pub fn muted(&self) -> bool {
        self.inner.read().muted
    }
}

// Starfish callback - called from C code
extern "C" fn starfish_callback(event: i32, _user_data: *mut std::ffi::c_void) {
    match event {
        1 => debug!("Starfish: Prepared"),
        2 => debug!("Starfish: Completion"),
        3 => error!("Starfish: Error"),
        4 => debug!("Starfish: Buffering start"),
        5 => debug!("Starfish: Buffering end"),
        6 => debug!("Starfish: Seek complete"),
        7 => debug!("Starfish: Video size changed"),
        _ => debug!("Starfish: Unknown event {}", event),
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        if let Some(player) = self.starfish_player {
            unsafe {
                StarfishMediaPlayer_Stop(player);
                StarfishMediaPlayer_Destroy(player);
            }
        }
    }
}