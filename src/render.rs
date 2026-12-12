// Render module exports

pub mod shaders;
pub mod textures;
pub mod geometry;
pub mod ui_renderer;

pub use shaders::ShaderProgram;
pub use textures::TextureManager;
pub use geometry::{Quad, RoundedRect, TextMesh, TextVertex, ortho_matrix, translate_matrix, scale_matrix};
pub use ui_renderer::UiRenderer;

pub use self::mod_impl::Renderer;

mod mod_impl {
    pub use super::shaders::ShaderProgram;
    pub use super::textures::TextureManager;
    pub use super::geometry::{Quad, TextMesh};
    pub use super::ui_renderer::UiRenderer;

    pub struct Renderer {
        pub gl: glow::Context,
        pub shader: ShaderProgram,
        pub texture_manager: TextureManager,
        pub ui_renderer: UiRenderer,
        pub screen_width: u32,
        pub screen_height: u32,
        pub offscreen_fbo: Option<glow::NativeFramebuffer>,
        pub offscreen_texture: Option<glow::NativeTexture>,
    }

    impl Renderer {
        pub fn new(window: &sdl2::video::Window) -> anyhow::Result<Self> {
            let gl = unsafe {
                glow::Context::from_loader_function(|s| {
                    sdl2::video::GLContext::from_raw(s as *mut _) as *const _
                })
            };

            let shader = ShaderProgram::new(&gl)?;
            let texture_manager = TextureManager::new(&gl)?;
            let ui_renderer = UiRenderer::new(&gl, &shader)?;

            let (w, h) = window.drawable_size();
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

        fn create_offscreen_fbo(gl: &glow::Context, width: u32, height: u32) -> anyhow::Result<(Option<glow::NativeFramebuffer>, Option<glow::NativeTexture>)> {
            unsafe {
                let fbo = gl.create_framebuffer()?;
                let texture = gl.create_texture()?;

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

        pub fn end_frame(&mut self) {}

        pub fn render_mini_player(&mut self, player: &crate::player::Player) -> anyhow::Result<()> {
            if let Some(track) = player.current_track() {
                let thumbnail = self.texture_manager.get_or_load(&track.thumbnail_url)?;

                let mini_height = 130.0;
                let y = self.screen_height as f32 - mini_height;

                self.ui_renderer.draw_rect(&self.gl, &self.shader, 0.0, y, self.screen_width as f32, mini_height, [0.08, 0.08, 0.1, 0.95], 0.0);

                let thumb_size = 90.0;
                self.ui_renderer.draw_rounded_image(&self.gl, &self.shader, thumbnail, 40.0, y + 20.0, thumb_size, thumb_size, 14.0);

                self.ui_renderer.draw_text(&self.gl, &self.shader, &track.name, 150.0, y + 30.0, 28.0, [1.0, 1.0, 1.0, 1.0], "manrope_bold");
                self.ui_renderer.draw_text(&self.gl, &self.shader, &track.artist, 150.0, y + 65.0, 22.0, [0.66, 0.67, 0.74, 1.0], "manrope_medium");

                let progress = player.progress();
                let bar_width = self.screen_width as f32 - 400.0;
                self.ui_renderer.draw_progress_bar(&self.gl, &self.shader, 150.0, y + 100.0, bar_width, 6.0, progress, [0.3, 0.3, 0.4, 1.0], [1.0, 0.0, 0.2, 1.0]);

                let play_icon = if player.is_playing() { "⏸" } else { "▶" };
                self.ui_renderer.draw_text(&self.gl, &self.shader, play_icon, self.screen_width as f32 - 80.0, y + 35.0, 44.0, [1.0, 1.0, 1.0, 1.0], "icons");
            }
            Ok(())
        }

        pub fn resize(&mut self, width: u32, height: u32) {
            self.screen_width = width;
            self.screen_height = height;
            unsafe {
                self.gl.viewport(0, 0, width as i32, height as i32);
            }
        }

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
}