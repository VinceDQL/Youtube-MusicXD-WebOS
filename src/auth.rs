// Authentication module for YouTube Music XD
// Implements device code OAuth flow (like YouTube on TV) and QR code sign-in

use anyhow::Result;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tracing::{debug, error, info, warn};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthTokens {
    pub access_token: String,
    pub refresh_token: String,
    #[serde(default, skip)]
    pub expires_at: Option<Instant>,
    pub client_id: String,
    pub client_secret: String,
    pub scope: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceCodeResponse {
    pub device_code: String,
    pub user_code: String,
    pub verification_url: String,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_in: u64,
    pub token_type: String,
    pub scope: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthState {
    Idle,
    Starting,
    Waiting { expires_at: Instant },
    Done,
    Error,
    Expired,
}

#[derive(Clone)]
pub struct AuthManager {
    http_client: Client,
    state: Arc<RwLock<AuthState>>,
    device_code_data: Arc<RwLock<Option<DeviceCodeResponse>>>,
    tokens: Arc<RwLock<Option<AuthTokens>>>,
    // YouTube TV OAuth endpoints
    device_code_url: String,
    token_url: String,
    client_id: String,
    client_secret: String,
    // Polling
    poll_handle: Arc<RwLock<Option<tokio::task::JoinHandle<()>>>>,
}

impl AuthManager {
    pub fn new() -> Result<Self> {
        let http_client = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()?;

        // YouTube TV client credentials (public, from youtube.com/tv)
        // These are the same ones used by the official YouTube TV app
        let client_id = "861556708454-d6dlm3lh05idd8npek18k6be8ba3oc68.apps.googleusercontent.com".to_string();
        let client_secret = "SboVhoG9s0rNafixCSGGKXAT".to_string();

        Ok(Self {
            http_client,
            state: Arc::new(RwLock::new(AuthState::Idle)),
            device_code_data: Arc::new(RwLock::new(None)),
            tokens: Arc::new(RwLock::new(None)),
            device_code_url: "https://oauth2.googleapis.com/device/code".to_string(),
            token_url: "https://oauth2.googleapis.com/token".to_string(),
            client_id,
            client_secret,
            poll_handle: Arc::new(RwLock::new(None)),
        })
    }

    pub async fn start_sign_in(&self) -> Result<DeviceCodeResponse> {
        info!("Starting device code OAuth flow");

        // Update state
        *self.state.write().await = AuthState::Starting;

        // Request device code
        let params = [
            ("client_id", self.client_id.as_str()),
            ("scope", "https://www.googleapis.com/auth/youtube https://www.googleapis.com/auth/youtubemusic"),
        ];

        let response = self
            .http_client
            .post(&self.device_code_url)
            .form(&params)
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let text = response.text().await?;
            error!("Device code request failed: {} - {}", status, text);
            *self.state.write().await = AuthState::Error;
            return Err(anyhow::anyhow!("Device code request failed: {}", status));
        }

        let device_code: DeviceCodeResponse = response.json().await?;

        // Store device code data
        let expires_at = Instant::now() + Duration::from_secs(device_code.expires_in);
        *self.device_code_data.write().await = Some(device_code.clone());
        *self.state.write().await = AuthState::Waiting { expires_at };

        // Start polling for token
        self.start_polling(device_code.device_code.clone(), device_code.interval).await;

        info!("Device code obtained, user code: {}", device_code.user_code);
        Ok(device_code)
    }

    async fn start_polling(&self, device_code: String, interval: u64) {
        let state = self.state.clone();
        let tokens = self.tokens.clone();
        let device_code_data = self.device_code_data.clone();
        let http_client = self.http_client.clone();
        let token_url = self.token_url.clone();
        let client_id = self.client_id.clone();
        let client_secret = self.client_secret.clone();
        let poll_handle = self.poll_handle.clone();

        let handle = tokio::spawn(async move {
            let mut interval_duration = Duration::from_secs(interval.max(5));
            let mut consecutive_errors = 0;

            loop {
                // Check if we should stop
                let current_state = state.read().await;
                if matches!(*current_state, AuthState::Idle | AuthState::Done | AuthState::Error | AuthState::Expired) {
                    break;
                }
                drop(current_state);

                tokio::time::sleep(interval_duration).await;

                // Poll for token
                let params = [
                    ("client_id", client_id.as_str()),
                    ("client_secret", client_secret.as_str()),
                    ("device_code", device_code.as_str()),
                    ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ];

                let response = http_client.post(&token_url).form(&params).send().await;

                match response {
                    Ok(resp) if resp.status().is_success() => {
                        // Success - got tokens
                        if let Ok(token_resp) = resp.json::<TokenResponse>().await {
                            let expires_at = Instant::now() + Duration::from_secs(token_resp.expires_in);
                            let auth_tokens = AuthTokens {
                                access_token: token_resp.access_token,
                                refresh_token: token_resp.refresh_token.unwrap_or_default(),
                                expires_at: Some(expires_at),
                                client_id: client_id.clone(),
                                client_secret: client_secret.clone(),
                                scope: token_resp.scope,
                            };

                            *tokens.write().await = Some(auth_tokens);
                            *state.write().await = AuthState::Done;
                            *device_code_data.write().await = None;
                            info!("Device code sign-in successful");
                            break;
                        }
                    }
                    Ok(resp) => {
                        let status = resp.status();
                        if status.as_u16() == 400 {
                            // Check error type
                            if let Ok(err_json) = resp.json::<serde_json::Value>().await {
                                let error = err_json.get("error").and_then(|e| e.as_str()).unwrap_or("");
                                match error {
                                    "authorization_pending" => {
                                        // User hasn't authorized yet, continue polling
                                        consecutive_errors = 0;
                                        continue;
                                    }
                                    "slow_down" => {
                                        // Increase polling interval
                                        interval_duration += Duration::from_secs(5);
                                        continue;
                                    }
                                    "expired_token" => {
                                        *state.write().await = AuthState::Expired;
                                        *device_code_data.write().await = None;
                                        warn!("Device code expired");
                                        break;
                                    }
                                    "access_denied" => {
                                        *state.write().await = AuthState::Error;
                                        *device_code_data.write().await = None;
                                        warn!("User denied access");
                                        break;
                                    }
                                    _ => {
                                        error!("Token request error: {}", error);
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        consecutive_errors += 1;
                        error!("Polling error: {}", e);
                        if consecutive_errors > 5 {
                            *state.write().await = AuthState::Error;
                            break;
                        }
                    }
                }
            }
        });

        *self.poll_handle.write().await = Some(handle);
    }

    pub async fn check_status(&self) -> AuthState {
        let state = *self.state.read().await;

        // Check for expiration
        if let AuthState::Waiting { expires_at } = state {
            if Instant::now() >= expires_at {
                *self.state.write().await = AuthState::Expired;
                *self.device_code_data.write().await = None;
                return AuthState::Expired;
            }
        }

        state
    }

    pub async fn cancel(&self) -> Result<()> {
        info!("Cancelling device code flow");

        // Stop polling
        if let Some(handle) = self.poll_handle.write().await.take() {
            handle.abort();
        }

        *self.state.write().await = AuthState::Idle;
        *self.device_code_data.write().await = None;

        Ok(())
    }

    pub async fn sign_out(&self) -> Result<()> {
        info!("Signing out");

        // Revoke tokens if we have them
        if let Some(tokens) = self.tokens.read().await.as_ref() {
            // Call Google's revoke endpoint
            let revoke_url = format!(
                "https://oauth2.googleapis.com/revoke?token={}",
                tokens.access_token
            );
            let _ = self.http_client.post(&revoke_url).send().await;
        }

        // Stop polling
        if let Some(handle) = self.poll_handle.write().await.take() {
            handle.abort();
        }

        *self.state.write().await = AuthState::Idle;
        *self.device_code_data.write().await = None;
        *self.tokens.write().await = None;

        Ok(())
    }

    pub async fn get_device_code_data(&self) -> Option<DeviceCodeResponse> {
        self.device_code_data.read().await.clone()
    }

    pub async fn get_tokens(&self) -> Option<AuthTokens> {
        let tokens = self.tokens.read().await.clone();

        // Check if access token is expired and refresh if needed
        if let Some(ref t) = tokens {
            if let Some(exp) = t.expires_at {
                if Instant::now() >= exp - Duration::from_secs(60) {
                // Try to refresh
                if let Ok(new_tokens) = self.refresh_tokens(t).await {
                    return Some(new_tokens);
                }
                }
            }
        }

        tokens
    }

    async fn refresh_tokens(&self, tokens: &AuthTokens) -> Result<AuthTokens> {
        debug!("Refreshing access token");

        let params = [
            ("client_id", self.client_id.as_str()),
            ("client_secret", self.client_secret.as_str()),
            ("refresh_token", tokens.refresh_token.as_str()),
            ("grant_type", "refresh_token"),
        ];

        let response = self.http_client.post(&self.token_url).form(&params).send().await?;

        if !response.status().is_success() {
            return Err(anyhow::anyhow!("Token refresh failed"));
        }

        let token_resp: TokenResponse = response.json().await?;
        let expires_at = Instant::now() + Duration::from_secs(token_resp.expires_in);

        let new_tokens = AuthTokens {
            access_token: token_resp.access_token,
            refresh_token: token_resp.refresh_token.unwrap_or_else(|| tokens.refresh_token.clone()),
            expires_at: Some(expires_at),
            client_id: tokens.client_id.clone(),
            client_secret: tokens.client_secret.clone(),
            scope: token_resp.scope,
        };

        *self.tokens.write().await = Some(new_tokens.clone());
        Ok(new_tokens)
    }

    pub async fn load_saved_tokens(&self) -> Result<()> {
        // Load tokens from secure storage (would use platform keychain)
        // For now, placeholder
        info!("Loading saved tokens from storage");
        Ok(())
    }

    pub async fn save_tokens(&self, tokens: &AuthTokens) -> Result<()> {
        // Save tokens to secure storage
        // For now, placeholder
        info!("Saving tokens to storage");
        Ok(())
    }

    // Generate QR code for device code
    pub fn generate_qr_code(&self, verification_url: &str) -> Result<Vec<u8>> {
        use qrcode::QrCode;
        use image::Luma;

        let code = QrCode::new(verification_url.as_bytes())?;
        let image = code.render::<Luma<u8>>()
            .min_dimensions(320, 320)
            .dark_color(Luma([0u8]))
            .light_color(Luma([255u8]))
            .build();

        // Convert to PNG bytes
        let mut png_data = Vec::new();
        image.write_to(&mut std::io::Cursor::new(&mut png_data), image::ImageFormat::Png)?;

        Ok(png_data)
    }
}

impl Default for AuthManager {
    fn default() -> Self {
        Self::new().unwrap()
    }
}