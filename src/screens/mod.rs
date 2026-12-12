// Screen module - exports all screen implementations

pub mod home;
pub mod explore;
pub mod search;
pub mod library;
pub mod now_playing;
pub mod settings;
pub mod pair;
pub mod local_music;
pub mod detail;

pub use home::HomeScreen;
pub use explore::ExploreScreen;
pub use search::SearchScreen;
pub use library::LibraryScreen;
pub use now_playing::{NowPlayingScreen, NowPlayingFullscreenScreen, NowPlayingTab, FullscreenMode};
pub use settings::SettingsScreen;
pub use pair::PairScreen;
pub use local_music::LocalMusicScreen;
pub use detail::DetailScreen;

use crate::api::{YoutubeMusicClient, ShelfSection};
use crate::auth::AuthManager;
use crate::player::Player;
use crate::render::Renderer;
use crate::ui::{FocusManager, FocusKey, Direction, NavAction, Component, Container, Button, Rect};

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
    Detail,
}

pub trait Screen: Send + Sync {
    fn screen_type(&self) -> ScreenType;
    fn enter(&mut self, sm: &mut ScreenManager, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager);
    fn exit(&mut self);
    fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> anyhow::Result<()>;
    fn render(&mut self, renderer: &mut Renderer, player: &Player) -> anyhow::Result<()>;
    fn handle_input(&mut self, action: NavAction, sm: &mut ScreenManager, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool;
    fn focus_key(&self) -> Option<FocusKey> { None }
}

pub struct ScreenManager {
    current_screen: ScreenType,
    screens: std::collections::HashMap<ScreenType, Box<dyn Screen>>,
    focus_manager: std::sync::Arc<parking_lot::RwLock<FocusManager>>,
    nav_stack: Vec<ScreenType>,
}

impl ScreenManager {
    pub fn new() -> anyhow::Result<Self> {
        let focus_manager = std::sync::Arc::new(parking_lot::RwLock::new(FocusManager::new()));
        let mut screens: std::collections::HashMap<ScreenType, Box<dyn Screen>> = std::collections::HashMap::new();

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
        self.current_screen.clone()
    }

    pub fn navigate_to(&mut self, screen: ScreenType, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {
        if std::mem::discriminant(&self.current_screen) != std::mem::discriminant(&screen) {
            if let Some(current) = self.screens.get_mut(&self.current_screen) {
                current.exit();
            }

            if !matches!(screen, ScreenType::NowPlayingFullscreen | ScreenType::Pair) {
                self.nav_stack.push(self.current_screen.clone());
            }

            self.current_screen = screen;
            if let Some(new_screen) = self.screens.get_mut(&self.current_screen) {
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
        matches!(self.current_screen, ScreenType::NowPlayingFullscreen)
    }

    pub fn exit_fullscreen_now_playing(&mut self, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {
        if matches!(self.current_screen, ScreenType::NowPlayingFullscreen) {
            if let Some(prev) = self.nav_stack.pop() {
                self.navigate_to(prev, player, client, auth);
            }
        }
    }

    pub fn update(&mut self, dt: f32, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> anyhow::Result<()> {
        if let Some(screen) = self.screens.get_mut(&self.current_screen) {
            screen.update(dt, player, client, auth)?;
        }
        Ok(())
    }

    pub fn render(&mut self, renderer: &mut Renderer, player: &Player) -> anyhow::Result<()> {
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

    pub fn focus_manager(&self) -> std::sync::Arc<parking_lot::RwLock<FocusManager>> {
        self.focus_manager.clone()
    }
}

// Implement Clone for ScreenType
impl Clone for ScreenType {
    fn clone(&self) -> Self {
        match self {
            ScreenType::Home => ScreenType::Home,
            ScreenType::Explore => ScreenType::Explore,
            ScreenType::Search => ScreenType::Search,
            ScreenType::Library => ScreenType::Library,
            ScreenType::NowPlaying => ScreenType::NowPlaying,
            ScreenType::NowPlayingFullscreen => ScreenType::NowPlayingFullscreen,
            ScreenType::Settings => ScreenType::Settings,
            ScreenType::Pair => ScreenType::Pair,
            ScreenType::LocalMusic => ScreenType::LocalMusic,
            ScreenType::Detail => ScreenType::Detail,
        }
    }
}

impl PartialEq for ScreenType {
    fn eq(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

impl Eq for ScreenType {}

impl std::hash::Hash for ScreenType {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
    }
}