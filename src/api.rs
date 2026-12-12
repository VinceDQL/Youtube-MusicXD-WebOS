// YouTube Music API client using innertube-rs / rustypipe
// Handles all communication with YouTube Music InnerTube API

use anyhow::Result;
use reqwest::{Client, ClientBuilder, CookieStore, Url};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
use tracing::{debug, error, info, warn};

use crate::auth::AuthTokens;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub name: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration: Option<i64>,
    pub thumbnail_url: String,
    pub stream_url: String,
    pub client_type: String,
    pub is_local: bool,
    pub local_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Album {
    pub id: String,
    pub name: String,
    pub artist: String,
    pub year: Option<String>,
    pub thumbnail_url: String,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub thumbnail_url: Option<String>,
    pub top_songs: Vec<Track>,
    pub albums: Vec<Album>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub thumbnail_url: Option<String>,
    pub tracks: Vec<Track>,
    pub track_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShelfSection {
    pub title: String,
    pub items: Vec<ShelfItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShelfItem {
    pub kind: String, // "song", "video", "album", "artist", "playlist"
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub thumbnail_url: Option<String>,
    pub duration: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomeResponse {
    pub sections: Vec<ShelfSection>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResponse {
    pub results: Vec<ShelfItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsResponse {
    pub lines: Option<Vec<LyricLine>>,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricLine {
    pub time: f64,
    pub text: String,
    pub duration: Option<f64>,
    // Word-level timing for synced lyrics
    pub words: Option<Vec<WordTiming>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WordTiming {
    pub text: String,
    pub start: f64,
    pub end: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamResponse {
    pub url: String,
    pub relay_url: Option<String>,
    pub mime_type: String,
    pub codec: Option<String>,
    pub bitrate_kbps: Option<u32>,
    pub expires_at: Option<String>,
    pub client: String,
}

pub struct YoutubeMusicClient {
    http_client: Client,
    base_url: String,
    api_key: String,
    client_version: String,
    auth_tokens: Arc<RwLock<Option<AuthTokens>>>,
    pot_generator: Option<PoTokenGenerator>,
    // Cache for browse responses
    browse_cache: Arc<RwLock<HashMap<String, CachedResponse>>>,
}

struct CachedResponse {
    data: Vec<u8>,
    expires_at: std::time::Instant,
}

struct PoTokenGenerator {
    // Would integrate with bgutils-rs for PO token generation
    // For now, placeholder
}

impl YoutubeMusicClient {
    pub fn new() -> Result<Self> {
        // Create HTTP client with cookie store
        let cookie_store = reqwest::cookie::Jar::default();
        let http_client = ClientBuilder::new()
            .cookie_provider(Arc::new(cookie_store))
            .timeout(Duration::from_secs(30))
            .gzip(true)
            .brotli(true)
            .build()?;

        // Default InnerTube configuration
        // These would be extracted from ytcfg in a real implementation
        let base_url = "https://www.youtube.com/youtubei/v1".to_string();
        let api_key = "AIzaSyAO_FJ2SlqU8Q4STEHLGCilw_Y9_11qcW8".to_string(); // Public Android TV key
        let client_version = "1.20240101.00.00".to_string();

        Ok(Self {
            http_client,
            base_url,
            api_key,
            client_version,
            auth_tokens: Arc::new(RwLock::new(None)),
            pot_generator: None,
            browse_cache: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    pub async fn set_auth(&self, tokens: AuthTokens) {
        let mut auth = self.auth_tokens.write().await;
        *auth = Some(tokens);
    }

    pub async fn clear_auth(&self) {
        let mut auth = self.auth_tokens.write().await;
        *auth = None;
    }

    // InnerTube browse endpoint (POST with JSON body)
    async fn browse(&self, endpoint: &str, body: serde_json::Value) -> Result<serde_json::Value> {
        let url = format!("{}/browse?key={}&prettyPrint=false", self.base_url, self.api_key);

        let mut request_body = serde_json::json!({
            "context": self.client_context(),
            "browseId": endpoint,
        });

        // Merge additional body params
        if let serde_json::Value::Object(map) = body {
            if let serde_json::Value::Object(ref mut req_map) = request_body {
                for (k, v) in map {
                    req_map.insert(k, v);
                }
            }
        }

        debug!("Browse request to: {}", endpoint);

        let response = self
            .http_client
            .post(&url)
            .json(&request_body)
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await?;
            error!("Browse failed: {} - {}", status, text);
            return Err(anyhow::anyhow!("Browse failed: {}", status));
        }

        let json: serde_json::Value = response.json().await?;
        Ok(json)
    }

    // InnerTube player endpoint for stream URLs
    async fn player(&self, video_id: &str) -> Result<serde_json::Value> {
        let url = format!("{}/player?key={}&prettyPrint=false", self.base_url, self.api_key);

        let body = serde_json::json!({
            "context": self.client_context(),
            "videoId": video_id,
            "playbackContext": {
                "contentPlaybackContext": {
                    "html5Preference": "HTML5_PREF_WANTS",
                    "lactMilliseconds": "-1"
                }
            },
            "params": "wgEDCAkQAQ==", // "Allow audio only" param
        });

        let response = self
            .http_client
            .post(&url)
            .json(&body)
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await?;
            error!("Player request failed: {} - {}", status, text);
            return Err(anyhow::anyhow!("Player request failed: {}", status));
        }

        let json: serde_json::Value = response.json().await?;
        Ok(json)
    }

    fn client_context(&self) -> serde_json::Value {
        serde_json::json!({
            "client": {
                "clientName": "TVHTML5_SIMPLY_EMBEDDED_PLAYER",
                "clientVersion": self.client_version,
                "clientFormFactor": "TV",
                "clientScreen": "TV",
                "platform": "TV",
                "osName": "webOS",
                "osVersion": "24",
                "deviceMake": "LG",
                "deviceModel": "webOS TV",
                "userInterfaceTheme": "USER_INTERFACE_THEME_DARK",
                "mainAppWebInfo": {
                    "graftUrl": "/"
                }
            },
            "user": {},
            "request": {
                "useSsl": true,
                "internalExperimentFlags": [],
                "consistencyTokenJars": []
            }
        })
    }

    // Parse streaming data from player response
    fn parse_stream_data(&self, player_response: &serde_json::Value) -> Result<StreamResponse> {
        let streaming_data = player_response
            .get("streamingData")
            .ok_or_else(|| anyhow::anyhow!("No streamingData in response"))?;

        // Try adaptiveFormats first (audio only)
        let formats = streaming_data
            .get("adaptiveFormats")
            .and_then(|f| f.as_array())
            .ok_or_else(|| anyhow::anyhow!("No adaptiveFormats"))?;

        // Find best audio format (prefer AAC/MP4)
        let mut best_format = None;
        let mut best_score = -1;

        for format in formats {
            let mime_type = format.get("mimeType").and_then(|m| m.as_str()).unwrap_or("");
            let bitrate = format.get("bitrate").and_then(|b| b.as_u64()).unwrap_or(0);
            let url = format.get("url").and_then(|u| u.as_str()).unwrap_or("");

            if url.is_empty() {
                continue;
            }

            // Score: prefer AAC > Opus, higher bitrate
            let mut score = bitrate as i32;
            if mime_type.contains("mp4a") || mime_type.contains("aac") {
                score += 10000;
            } else if mime_type.contains("opus") {
                score += 5000;
            }

            if score > best_score {
                best_score = score;
                best_format = Some((format, mime_type, bitrate, url));
            }
        }

        let (format, mime_type, bitrate, url) = best_format.ok_or_else(|| anyhow::anyhow!("No playable audio format found"))?;

        // Check for signature deciphering needed
        let signature = format.get("signature").and_then(|s| s.as_str());
        let final_url = if let Some(sig) = signature {
            format!("{}&sig={}", url, sig)
        } else {
            url.to_string()
        };

        Ok(StreamResponse {
            url: final_url,
            relay_url: None, // Would be set up by relay service
            mime_type: mime_type.to_string(),
            codec: None,
            bitrate_kbps: Some(bitrate as u32 / 1000),
            expires_at: None,
            client: "TVHTML5_SIMPLY_EMBEDDED_PLAYER".to_string(),
        })
    }

    // Public API methods

    pub async fn get_home(&self) -> Result<HomeResponse> {
        let json = self.browse("FEhome", serde_json::json!({})).await?;
        self.parse_home_response(&json)
    }

    pub async fn get_explore(&self) -> Result<HomeResponse> {
        let json = self.browse("FEexplore", serde_json::json!({})).await?;
        self.parse_home_response(&json)
    }

    pub async fn search(&self, query: &str, filter: &str, limit: usize) -> Result<SearchResponse> {
        let body = serde_json::json!({
            "query": query,
            "params": match filter {
                "songs" => "EgWKAQIIAWoKEAkQBRAHEA8QBQ==",
                "albums" => "EgWKAQIIAWoKEAkQBRAHEA8QCA==",
                "artists" => "EgWKAQIIAWoKEAkQBRAHEA8QCg==",
                "playlists" => "EgWKAQIIAWoKEAkQBRAHEA8QCw==",
                _ => "EgWKAQIIAWoKEAkQBRAHEA8QBQ==",
            }
        });

        let json = self.browse("FEsearch", body).await?;
        self.parse_search_response(&json, limit)
    }

    pub async fn get_album(&self, album_id: &str) -> Result<Album> {
        let json = self.browse(&format!("MPREb_{}", album_id), serde_json::json!({})).await?;
        self.parse_album_response(&json, album_id)
    }

    pub async fn get_artist(&self, artist_id: &str) -> Result<Artist> {
        let json = self.browse(&format!("UC{}", artist_id), serde_json::json!({})).await?;
        self.parse_artist_response(&json, artist_id)
    }

    pub async fn get_playlist(&self, playlist_id: &str) -> Result<Playlist> {
        let json = self.browse(&format!("VL{}", playlist_id), serde_json::json!({})).await?;
        self.parse_playlist_response(&json, playlist_id)
    }

    pub async fn get_stream_url(&self, video_id: &str) -> Result<StreamResponse> {
        let json = self.player(video_id).await?;
        self.parse_stream_data(&json)
    }

    pub async fn get_lyrics(&self, video_id: &str) -> Result<LyricsResponse> {
        // Lyrics endpoint
        let url = format!("{}/next?key={}&prettyPrint=false", self.base_url, self.api_key);

        let body = serde_json::json!({
            "context": self.client_context(),
            "videoId": video_id,
            "params": "8Q==" // Lyrics param
        });

        let response = self.http_client.post(&url).json(&body).send().await?;

        if !response.status().is_success() {
            return Ok(LyricsResponse { lines: None, source: None });
        }

        let json: serde_json::Value = response.json().await?;
        self.parse_lyrics_response(&json)
    }

    pub async fn get_up_next(&self, video_id: &str) -> Result<Vec<ShelfItem>> {
        let url = format!("{}/next?key={}&prettyPrint=false", self.base_url, self.api_key);

        let body = serde_json::json!({
            "context": self.client_context(),
            "videoId": video_id,
        });

        let response = self.http_client.post(&url).json(&body).send().await?;

        if !response.status().is_success() {
            return Ok(Vec::new());
        }

        let json: serde_json::Value = response.json().await?;
        self.parse_up_next_response(&json)
    }

    // Response parsing methods (simplified)
    fn parse_home_response(&self, json: &serde_json::Value) -> Result<HomeResponse> {
        let mut sections = Vec::new();

        if let Some(contents) = json
            .get("contents")
            .and_then(|c| c.get("singleColumnBrowseResultsRenderer"))
            .and_then(|s| s.get("tabs"))
            .and_then(|t| t.as_array())
        {
            for tab in contents {
                if let Some(tab_content) = tab
                    .get("tabRenderer")
                    .and_then(|t| t.get("content"))
                    .and_then(|c| c.get("sectionListRenderer"))
                    .and_then(|s| s.get("contents"))
                    .and_then(|c| c.as_array())
                {
                    for section in tab_content {
                        if let Some(items) = self.parse_shelf_section(section) {
                            sections.push(items);
                        }
                    }
                }
            }
        }

        Ok(HomeResponse { sections })
    }

    fn parse_shelf_section(&self, section: &serde_json::Value) -> Option<ShelfSection> {
        // Parse musicShelfRenderer, gridRenderer, etc.
        // Simplified for now
        None
    }

    fn parse_search_response(&self, json: &serde_json::Value, limit: usize) -> Result<SearchResponse> {
        let mut results = Vec::new();

        // Parse search results from response
        if let Some(contents) = json
            .get("contents")
            .and_then(|c| c.get("sectionListRenderer"))
            .and_then(|s| s.get("contents"))
            .and_then(|c| c.as_array())
        {
            for section in contents {
                if let Some(item_section) = section.get("itemSectionRenderer") {
                    if let Some(items) = item_section.get("contents").and_then(|c| c.as_array()) {
                        for item in items.iter().take(limit) {
                            if let Some(parsed) = self.parse_shelf_item(item) {
                                results.push(parsed);
                            }
                        }
                    }
                }
            }
        }

        Ok(SearchResponse { results })
    }

    fn parse_shelf_item(&self, item: &serde_json::Value) -> Option<ShelfItem> {
        // Parse MusicResponsiveListItemRenderer, MusicTwoRowItemRenderer, etc.
        // Simplified
        None
    }

    fn parse_album_response(&self, json: &serde_json::Value, album_id: &str) -> Result<Album> {
        // Parse album page
        Ok(Album {
            id: album_id.to_string(),
            name: "Unknown Album".to_string(),
            artist: "Unknown Artist".to_string(),
            year: None,
            thumbnail_url: String::new(),
            tracks: Vec::new(),
        })
    }

    fn parse_artist_response(&self, json: &serde_json::Value, artist_id: &str) -> Result<Artist> {
        Ok(Artist {
            id: artist_id.to_string(),
            name: "Unknown Artist".to_string(),
            thumbnail_url: None,
            top_songs: Vec::new(),
            albums: Vec::new(),
        })
    }

    fn parse_playlist_response(&self, json: &serde_json::Value, playlist_id: &str) -> Result<Playlist> {
        Ok(Playlist {
            id: playlist_id.to_string(),
            name: "Unknown Playlist".to_string(),
            description: None,
            thumbnail_url: None,
            tracks: Vec::new(),
            track_count: 0,
        })
    }

    fn parse_lyrics_response(&self, json: &serde_json::Value) -> Result<LyricsResponse> {
        // Parse lyrics from response
        Ok(LyricsResponse { lines: None, source: None })
    }

    fn parse_up_next_response(&self, json: &serde_json::Value) -> Result<Vec<ShelfItem>> {
        Ok(Vec::new())
    }
}

// Local music file structures
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalFolder {
    pub id: String,
    pub name: String,
    pub path: String,
    pub folders: Vec<LocalFolder>,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalScanResult {
    pub roots: Vec<LocalFolder>,
}