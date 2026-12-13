// GPU Renderer using OpenGL ES 2
// Handles all drawing operations for the TV UI

use anyhow::Result;
use glow::{Context, HasContext, NativeTexture};
use tracing::{info, warn};

pub mod shaders;
pub mod textures;
pub mod geometry;
pub mod ui_renderer;

pub use shaders::ShaderProgram;
pub use textures::TextureManager;
pub use ui_renderer::UiRenderer;

pub struct Renderer {
    pub gl: Context,
    pub shader: ShaderProgram,
    texture_manager: TextureManager,
    ui_renderer: UiRenderer,
    screen_width: u32,
    screen_height: u32,
    // Framebuffer for offscreen rendering (blur, effects)
    offscreen_fbo: Option<glow::NativeFramebuffer>,
    offscreen_texture: Option<NativeTexture>,
}

impl Renderer {
    pub fn new(gl: Context, window: &sdl2::video::Window) -> Result<Self> {
        info!("OpenGL ES 2 renderer initialized");

        // Create shader program
        let shader = ShaderProgram::new(&gl)?;

        // Create texture manager
        let texture_manager = TextureManager::new()?;

        // Create UI renderer
        let ui_renderer = UiRenderer::new(&gl, &shader)?;

        // Get window size
        let (w, h) = window.drawable_size();

        // Create offscreen framebuffer for effects
        let (offscreen_fbo, offscreen_texture) = Self::create_offscreen_fbo(&gl, w, h)?;

        Ok(Self {
            gl,
            shader,
            texture_manager,
            ui_renderer,
            screen_width: w,
            screen_height: h,
            offscreen_fbo,
            offscreen_texture,
        })
    }

    fn create_offscreen_fbo(gl: &Context, width: u32, height: u32) -> Result<(Option<glow::NativeFramebuffer>, Option<NativeTexture>)> {
        unsafe {
            let fbo = gl.create_framebuffer().map_err(|e| anyhow::anyhow!(e))?;
            let texture = gl.create_texture().map_err(|e| anyhow::anyhow!(e))?;

            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA as i32,
                width as i32,
                height as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                None,
            );
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);

            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(texture),
                0,
            );

            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            if status != glow::FRAMEBUFFER_COMPLETE {
                warn!("Offscreen framebuffer incomplete: {:x}", status);
                gl.delete_framebuffer(fbo);
                gl.delete_texture(texture);
                return Ok((None, None));
            }

            gl.bind_framebuffer(glow::FRAMEBUFFER, None);

            Ok((Some(fbo), Some(texture)))
        }
    }

    pub fn begin_frame(&mut self) {
        unsafe {
            self.gl.viewport(0, 0, self.screen_width as i32, self.screen_height as i32);
            self.gl.clear_color(0.04, 0.04, 0.06, 1.0);
            self.gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            self.gl.enable(glow::BLEND);
            self.gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        }
    }

    pub fn end_frame(&mut self) {
        // Flush any pending draw calls
    }

    pub fn render_background(&mut self, color: [f32; 4]) {
        unsafe {
            self.gl.clear_color(color[0], color[1], color[2], color[3]);
            self.gl.clear(glow::COLOR_BUFFER_BIT);
        }
    }

    pub fn render_image(
        &mut self,
        texture_id: NativeTexture,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        color: [f32; 4],
    ) {
        self.ui_renderer.draw_image(&self.gl, &self.shader, texture_id, x, y, width, height, color);
    }

    pub fn render_rect(&mut self, x: f32, y: f32, width: f32, height: f32, color: [f32; 4], border_radius: f32) {
        self.ui_renderer.draw_rect(&self.gl, &self.shader, x, y, width, height, color, border_radius);
    }

    pub fn render_text(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        font_size: f32,
        color: [f32; 4],
        font_id: &str,
    ) {
        self.ui_renderer.draw_text(&self.gl, &self.shader, text, x, y, font_size, color, font_id);
    }

    pub fn render_mini_player(&mut self, player: &crate::player::Player) -> Result<()> {
        if let Some(track) = player.current_track() {
            let thumbnail = self.texture_manager.get_or_load(&self.gl, &track.thumbnail_url)?;

            // Mini player at bottom
            let mini_height = 130.0;
            let y = self.screen_height as f32 - mini_height;

            // Background
            self.render_rect(0.0, y, self.screen_width as f32, mini_height, [0.08, 0.08, 0.1, 0.95], 0.0);

            // Thumbnail
            let thumb_size = 90.0;
            self.render_image(thumbnail, 40.0, y + 20.0, thumb_size, thumb_size, [1.0, 1.0, 1.0, 1.0]);

            // Track info
            self.render_text(&track.name, 150.0, y + 30.0, 28.0, [1.0, 1.0, 1.0, 1.0], "manrope_bold");
            self.render_text(&track.artist, 150.0, y + 65.0, 22.0, [0.66, 0.67, 0.74, 1.0], "manrope_medium");

            // Progress bar
            let progress = player.progress();
            let bar_width = self.screen_width as f32 - 400.0;
            self.render_rect(150.0, y + 100.0, bar_width, 6.0, [0.3, 0.3, 0.4, 1.0], 3.0);
            self.render_rect(150.0, y + 100.0, bar_width * progress, 6.0, [1.0, 0.0, 0.2, 1.0], 3.0);

            // Play/pause button
            let play_icon = if player.is_playing() { "⏸" } else { "▶" };
            self.render_text(play_icon, self.screen_width as f32 - 80.0, y + 35.0, 44.0, [1.0, 1.0, 1.0, 1.0], "icons");
        }
        Ok(())
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.screen_width = width;
        self.screen_height = height;
        unsafe {
            self.gl.viewport(0, 0, width as i32, height as i32);
        }

        // Recreate offscreen FBO
        if let (Some(fbo), Some(tex)) = (self.offscreen_fbo, self.offscreen_texture) {
            unsafe {
                self.gl.delete_framebuffer(fbo);
                self.gl.delete_texture(tex);
            }
        }
        let (fbo, tex) = Self::create_offscreen_fbo(&self.gl, width, height).unwrap_or((None, None));
        self.offscreen_fbo = fbo;
        self.offscreen_texture = tex;
    }

    // Access to UI renderer for complex drawing
    pub fn ui_renderer(&mut self) -> &mut UiRenderer {
        &mut self.ui_renderer
    }

    pub fn texture_manager(&mut self) -> &mut TextureManager {
        &mut self.texture_manager
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            if let Some(fbo) = self.offscreen_fbo {
                self.gl.delete_framebuffer(fbo);
            }
            if let Some(tex) = self.offscreen_texture {
                self.gl.delete_texture(tex);
            }
        }
    }
}
impl Renderer {
    pub fn load_texture(&mut self, url: &str) -> anyhow::Result<glow::NativeTexture> {
        self.texture_manager.get_or_load(&self.gl, url)
    }

    pub fn draw_rect(&mut self, x: f32, y: f32, width: f32, height: f32, color: [f32; 4], border_radius: f32) {
        self.ui_renderer.draw_rect(&self.gl, &self.shader, x, y, width, height, color, border_radius);
    }

    pub fn draw_image(&mut self, texture: glow::NativeTexture, x: f32, y: f32, width: f32, height: f32, color: [f32; 4]) {
        self.ui_renderer.draw_image(&self.gl, &self.shader, texture, x, y, width, height, color);
    }

    pub fn draw_text(&mut self, text: &str, x: f32, y: f32, font_size: f32, color: [f32; 4], font_id: &str) {
        self.ui_renderer.draw_text(&self.gl, &self.shader, text, x, y, font_size, color, font_id);
    }

    pub fn draw_rounded_image(&mut self, texture: glow::NativeTexture, x: f32, y: f32, width: f32, height: f32, border_radius: f32) {
        self.ui_renderer.draw_rounded_image(&self.gl, &self.shader, texture, x, y, width, height, border_radius);
    }

    pub fn draw_progress_bar(&mut self, x: f32, y: f32, width: f32, height: f32, progress: f32, bg_color: [f32; 4], fg_color: [f32; 4]) {
        self.ui_renderer.draw_progress_bar(&self.gl, &self.shader, x, y, width, height, progress, bg_color, fg_color);
    }
}
