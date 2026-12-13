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

use crate::api::YoutubeMusicClient;
use crate::auth::AuthManager;
use crate::player::Player;
use crate::render::Renderer;
use crate::ui::{FocusManager, FocusKey, NavAction};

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
        self.current_screen
    }

    pub fn navigate_to(&mut self, screen: ScreenType, player: &Player, client: &YoutubeMusicClient, auth: &AuthManager) {
        if self.current_screen != screen {
            let prev_type = self.current_screen;
            if let Some(mut current) = self.screens.remove(&prev_type) {
                current.exit();
                self.screens.insert(prev_type, current);
            }

            if !matches!(screen, ScreenType::NowPlayingFullscreen | ScreenType::Pair) {
                self.nav_stack.push(self.current_screen);
            }

            self.current_screen = screen;
            let current_type = self.current_screen;
            if let Some(mut new_screen) = self.screens.remove(&current_type) {
                new_screen.enter(self, player, client, auth);
                self.screens.insert(current_type, new_screen);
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
        let current = self.current_screen;
        if let Some(mut screen) = self.screens.remove(&current) {
            screen.update(dt, player, client, auth)?;
            self.screens.insert(current, screen);
        }
        Ok(())
    }

    pub fn render(&mut self, renderer: &mut Renderer, player: &Player) -> anyhow::Result<()> {
        let current = self.current_screen;
        if let Some(mut screen) = self.screens.remove(&current) {
            screen.render(renderer, player)?;
            self.screens.insert(current, screen);
        }
        Ok(())
    }

    pub fn handle_input(&mut self, action: NavAction, player: &mut Player, client: &YoutubeMusicClient, auth: &AuthManager) -> bool {
        let current = self.current_screen;
        match self.screens.remove(&current) {
            Some(mut screen) => {
                let handled = screen.handle_input(action, self, player, client, auth);
                self.screens.insert(current, screen);
                handled
            }
            None => false,
        }
    }

    pub fn focus_manager(&self) -> std::sync::Arc<parking_lot::RwLock<FocusManager>> {
        self.focus_manager.clone()
    }
}