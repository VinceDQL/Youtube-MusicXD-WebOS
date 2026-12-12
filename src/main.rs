// YouTube Music XD - Native webOS TV app
// Full rewrite in Rust with ByTune-style UI, targeting webOS TV
// Uses SDL2 + OpenGL ES 2 for GPU rendering, StarfishMediaAPIs for hardware decoding

use anyhow::Result;
use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::video::GLProfile;
use std::time::{Duration, Instant};
use tracing::{error, info, warn};

mod api;
mod auth;
mod local;
mod player;
mod render;
mod screens;
mod ui;
mod utils;

use api::YoutubeMusicClient;
use auth::AuthManager;
use player::Player;
use render::Renderer;
use screens::{ScreenType, ScreenManager};
use ui::InputHandler;

const TARGET_FPS: u32 = 60;
const FRAME_TIME: Duration = Duration::from_micros(1_000_000 / TARGET_FPS as u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppState {
    Running,
    Exiting,
    Suspended,
}

struct App {
    sdl: sdl2::Sdl,
    video: sdl2::VideoSubsystem,
    window: sdl2::video::Window,
    gl_context: sdl2::video::GLContext,
    event_pump: sdl2::EventPump,
    renderer: Renderer,
    screen_manager: ScreenManager,
    player: Player,
    auth: AuthManager,
    yt_client: YoutubeMusicClient,
    input: InputHandler,
    state: AppState,
    last_frame: Instant,
    frame_count: u64,
}

impl App {
    fn new() -> Result<Self> {
        // Initialize SDL2
        let sdl = sdl2::init()?;
        let video = sdl.video()?;
        let event_pump = sdl.event_pump()?;

        // Set OpenGL ES 2 attributes for webOS TV
        video.gl_attr().set_context_profile(GLProfile::GLES);
        video.gl_attr().set_context_version(2, 0);
        video.gl_attr().set_double_buffer(true);
        video.gl_attr().set_depth_size(24);
        video.gl_attr().set_stencil_size(8);

        // Create fullscreen window for TV
        let window = video
            .window("YouTube Music XD", 1920, 1080)
            .fullscreen()
            .opengl()
            .position_centered()
            .build()?;

        // Create OpenGL context
        let gl_context = window.gl_create_context()?;
        video.gl_make_current(&window, &gl_context)?;

        // Load GL functions using glow
        let gl = unsafe {
            glow::Context::from_loader_function(|name| {
                video.gl_get_proc_address(name) as *const _
            })
        };

        info!("OpenGL version: {}", unsafe {
            std::ffi::CStr::from_ptr(gl.get_string(glow::VERSION) as *const i8)
                .to_string_lossy()
        });
        info!("GLSL version: {}", unsafe {
            std::ffi::CStr::from_ptr(gl.get_string(glow::SHADING_LANGUAGE_VERSION) as *const i8)
                .to_string_lossy()
        });

        // Initialize components
        let renderer = Renderer::new(&window)?;
        let screen_manager = ScreenManager::new()?;
        let player = Player::new()?;
        let auth = AuthManager::new()?;
        let yt_client = YoutubeMusicClient::new()?;
        let input = InputHandler::new();

        Ok(Self {
            sdl,
            video,
            window,
            gl_context,
            event_pump,
            renderer,
            screen_manager,
            player,
            auth,
            yt_client,
            input,
            state: AppState::Running,
            last_frame: Instant::now(),
            frame_count: 0,
        })
    }

    fn run(&mut self) -> Result<()> {
        info!("Starting YouTube Music XD main loop");

        while self.state == AppState::Running {
            let frame_start = Instant::now();

            // Handle events
            self.handle_events()?;

            // Update
            self.update(frame_start - self.last_frame)?;

            // Render
            self.render()?;

            // Frame timing
            self.last_frame = frame_start;
            self.frame_count += 1;

            // Cap frame rate
            let elapsed = frame_start.elapsed();
            if elapsed < FRAME_TIME {
                std::thread::sleep(FRAME_TIME - elapsed);
            }
        }

        info!("Shutting down gracefully");
        Ok(())
    }

    fn handle_events(&mut self) -> Result<()> {
        for event in self.event_pump.poll_iter() {
            match event {
                Event::Quit { .. } => {
                    self.state = AppState::Exiting;
                }
                Event::KeyDown { keycode: Some(keycode), .. } => {
                    self.handle_key_down(keycode);
                }
                Event::KeyUp { keycode: Some(keycode), .. } => {
                    self.handle_key_up(keycode);
                }
                Event::ControllerAxisMotion { axis, value, .. } => {
                    self.input.handle_axis(axis, value);
                }
                Event::ControllerButtonDown { button, .. } => {
                    self.input.handle_button_down(button);
                }
                Event::ControllerButtonUp { button, .. } => {
                    self.input.handle_button_up(button);
                }
                Event::Window { win_event, .. } => {
                    match win_event {
                        sdl2::event::WindowEvent::Minimized => {
                            self.state = AppState::Suspended;
                        }
                        sdl2::event::WindowEvent::Restored => {
                            self.state = AppState::Running;
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn handle_key_down(&mut self, keycode: Keycode) {
        self.input.handle_key_down(keycode);

        // Global shortcuts
        match keycode {
            Keycode::Escape => {
                if self.screen_manager.is_fullscreen_now_playing() {
                    self.screen_manager.exit_fullscreen_now_playing();
                } else {
                    self.state = AppState::Exiting;
                }
            }
            Keycode::Space => {
                self.player.toggle_play_pause();
            }
            Keycode::Right => {
                self.player.seek(10.0);
            }
            Keycode::Left => {
                self.player.seek(-10.0);
            }
            Keycode::Up => {
                self.player.volume_up();
            }
            Keycode::Down => {
                self.player.volume_down();
            }
            Keycode::M => {
                self.player.toggle_mute();
            }
            Keycode::S => {
                self.player.toggle_shuffle();
            }
            Keycode::R => {
                self.player.cycle_repeat();
            }
            Keycode::L => {
                self.screen_manager.toggle_lyrics();
            }
            Keycode::Q => {
                self.screen_manager.toggle_queue();
            }
            Keycode::N => {
                self.screen_manager.toggle_fullscreen_now_playing();
            }
            _ => {}
        }
    }

    fn handle_key_up(&mut self, keycode: Keycode) {
        self.input.handle_key_up(keycode);
    }

    fn update(&mut self, dt: Duration) -> Result<()> {
        let dt_secs = dt.as_secs_f32();

        // Update player
        self.player.update(dt_secs)?;

        // Update screen manager
        self.screen_manager.update(dt_secs, &mut self.player, &self.yt_client, &self.auth)?;

        // Update input
        self.input.update(dt_secs);

        Ok(())
    }

    fn render(&mut self) -> Result<()> {
        // Clear screen
        unsafe {
            gl::ClearColor(0.04, 0.04, 0.06, 1.0); // #0b0b0f
            gl::Clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
        }

        // Render current screen
        self.screen_manager.render(&mut self.renderer, &self.player)?;

        // Render mini player if not on now playing screen
        if !self.screen_manager.is_now_playing_screen() && self.player.has_current_track() {
            self.renderer.render_mini_player(&self.player)?;
        }

        // Swap buffers
        self.window.gl_swap_window();

        Ok(())
    }
}

fn main() -> Result<()> {
    // Initialize logging
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    info!("YouTube Music XD starting...");

    // Set up panic hook for better error reporting
    std::panic::set_hook(Box::new(|panic_info| {
        error!("Panic: {:?}", panic_info);
    }));

    // Create and run app
    let mut app = App::new()?;
    app.run()?;

    info!("YouTube Music XD exited cleanly");
    Ok(())
}