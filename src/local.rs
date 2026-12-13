// Local music file scanning and playback
// Supports USB drives and local folders on webOS TV

use anyhow::Result;
use std::path::{Path, PathBuf};
use std::collections::HashMap;
use walkdir::WalkDir;
use lofty::prelude::*;
use lofty::probe::Probe;
use tracing::{debug, info, warn};

use crate::api::{Track, LocalFolder, LocalScanResult};

pub struct LocalMusicManager {
    scan_roots: Vec<PathBuf>,
    cache: HashMap<String, LocalFolder>,
    supported_extensions: Vec<String>,
}

impl LocalMusicManager {
    pub fn new() -> Self {
        Self {
            scan_roots: Vec::new(),
            cache: HashMap::new(),
            supported_extensions: vec![
                "mp3".to_string(),
                "m4a".to_string(),
                "aac".to_string(),
                "flac".to_string(),
                "wav".to_string(),
                "ogg".to_string(),
                "opus".to_string(),
            ],
        }
    }

    pub fn add_scan_root(&mut self, path: PathBuf) {
        if path.exists() && path.is_dir() {
            self.scan_roots.push(path);
        }
    }

    pub fn remove_scan_root(&mut self, path: &Path) {
        self.scan_roots.retain(|p| p != path);
    }

    pub async fn scan_all(&mut self) -> Result<LocalScanResult> {
        info!("Scanning local music roots: {:?}", self.scan_roots);

        let mut roots = Vec::new();

        for root in &self.scan_roots {
            if let Ok(folder) = self.scan_folder_sync(root) {
                roots.push(folder);
            }
        }

        let result = LocalScanResult { roots: roots.clone() };

        // Update cache
        for root in &roots {
            self.cache.insert(root.id.clone(), root.clone());
        }

        Ok(result)
    }

    fn scan_folder_sync(&self, path: &Path) -> Result<LocalFolder> {
        let mut folders = Vec::new();
        let mut tracks = Vec::new();

        for entry in WalkDir::new(path).max_depth(1).into_iter().filter_map(|e| e.ok()) {
            let path = entry.path();

            if path.is_dir() {
                // Recursively scan subfolder
                if let Ok(subfolder) = self.scan_folder_sync(path) {
                    if !subfolder.tracks.is_empty() || !subfolder.folders.is_empty() {
                        folders.push(subfolder);
                    }
                }
            } else if path.is_file() {
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    if self.supported_extensions.iter().any(|e| e.eq_ignore_ascii_case(ext)) {
                        if let Ok(track) = self.extract_track_metadata(path) {
                            tracks.push(track);
                        }
                    }
                }
            }
        }

        // Generate stable ID from path
        let id = self.path_to_id(path);

        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Unknown")
            .to_string();

        Ok(LocalFolder {
            id,
            name,
            path: path.to_string_lossy().to_string(),
            folders,
            tracks,
        })
    }

    fn extract_track_metadata(&self, path: &Path) -> Result<Track> {
        // Use lofty to read audio metadata
        let tagged = Probe::open(path)?.read()?;

        let title = tagged
            .primary_tag()
            .and_then(|t| t.title())
            .map(|c| c.into_owned())
            .unwrap_or_else(|| path.file_stem().and_then(|s| s.to_str()).unwrap_or("Unknown").to_string());

        let artist = tagged
            .primary_tag()
            .and_then(|t| t.artist())
            .map(|c| c.into_owned())
            .unwrap_or_else(|| "Unknown Artist".to_string());

        let album = tagged
            .primary_tag()
            .and_then(|t| t.album())
            .map(|c| c.into_owned());

        let duration = tagged.properties().duration().as_secs() as i64;

        // Generate ID from path
        let id = self.path_to_id(path);

        // For local files, we use file:// URL
        let stream_url = format!("file://{}", path.to_string_lossy());

        // Try to get embedded artwork
        let thumbnail_url = self.extract_artwork(path).unwrap_or_default();

        Ok(Track {
            id,
            name: title,
            artist,
            album,
            duration: Some(duration),
            thumbnail_url,
            stream_url,
            client_type: "LOCAL".to_string(),
            is_local: true,
            local_path: Some(path.to_string_lossy().to_string()),
        })
    }

    fn extract_artwork(&self, path: &Path) -> Result<String> {
        let tagged = Probe::open(path)?.read()?;

        if let Some(picture) = tagged.primary_tag().and_then(|t| t.pictures().first()) {
            // Save artwork to cache and return local URL
            let artwork_data = picture.data();
            let mime = picture.mime_type();

            let ext = match mime {
                Some(lofty::picture::MimeType::Jpeg) => "jpg",
                Some(lofty::picture::MimeType::Png) => "png",
                _ => "jpg",
            };

            let cache_dir = dirs::cache_dir()
                .unwrap_or_else(|| PathBuf::from("/tmp"))
                .join("youtube-music-xd/artwork");

            std::fs::create_dir_all(&cache_dir)?;

            let artwork_path = cache_dir.join(format!("{}.{}", self.path_to_id(path), ext));
            std::fs::write(&artwork_path, artwork_data)?;

            return Ok(format!("file://{}", artwork_path.to_string_lossy()));
        }

        Ok(String::new())
    }

    fn path_to_id(&self, path: &Path) -> String {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        path.to_string_lossy().hash(&mut hasher);
        format!("local_{:x}", hasher.finish())
    }

    pub fn get_folder(&self, id: &str) -> Option<&LocalFolder> {
        self.cache.get(id)
    }

    pub fn resolve_track(&self, id: &str) -> Option<Track> {
        // Search through cache for track with matching ID
        for folder in self.cache.values() {
            if let Some(track) = folder.tracks.iter().find(|t| t.id == id) {
                return Some(track.clone());
            }
            // Search recursively
            if let Some(track) = self.find_track_in_folder(folder, id) {
                return Some(track);
            }
        }
        None
    }

    fn find_track_in_folder(&self, folder: &LocalFolder, id: &str) -> Option<Track> {
        for track in &folder.tracks {
            if track.id == id {
                return Some(track.clone());
            }
        }
        for subfolder in &folder.folders {
            if let Some(track) = self.find_track_in_folder(subfolder, id) {
                return Some(track);
            }
        }
        None
    }
}

impl Default for LocalMusicManager {
    fn default() -> Self {
        Self::new()
    }
}

// Auto-detect USB drives on webOS
pub async fn detect_usb_drives() -> Vec<PathBuf> {
    let mut drives = Vec::new();

    // webOS typically mounts USB drives under /media/
    let media_path = Path::new("/media");
    if media_path.exists() {
        if let Ok(entries) = std::fs::read_dir(media_path) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    // Check if it has audio files
                    if has_audio_files(&path) {
                        drives.push(path);
                    }
                }
            }
        }
    }

    // Also check /mnt/ for mounted drives
    let mnt_path = Path::new("/mnt");
    if mnt_path.exists() {
        if let Ok(entries) = std::fs::read_dir(mnt_path) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() && has_audio_files(&path) {
                    drives.push(path);
                }
            }
        }
    }

    drives
}

fn has_audio_files(path: &Path) -> bool {
    const EXTS: &[&str] = &["mp3", "m4a", "aac", "flac", "wav", "ogg", "opus"];

    for entry in WalkDir::new(path).max_depth(3).into_iter().filter_map(|e| e.ok()) {
        if entry.path().is_file() {
            if let Some(ext) = entry.path().extension().and_then(|e| e.to_str()) {
                if EXTS.iter().any(|e| e.eq_ignore_ascii_case(ext)) {
                    return true;
                }
            }
        }
    }

    false
}