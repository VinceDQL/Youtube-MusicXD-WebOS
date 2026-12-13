// High-level UI rendering using the geometry and shader systems

use anyhow::Result;
use glow::{Context, HasContext};
use std::collections::HashMap;
use super::shaders::ShaderProgram;
use super::textures::TextureManager;
use super::geometry::{Quad, TextMesh, TextVertex, ortho_matrix, translate_matrix, scale_matrix};

pub struct UiRenderer {
    quad: Quad,
    text_mesh: TextMesh,
    mvp_matrix: [f32; 16],
    // Font atlas textures
    font_atlases: HashMap<String, FontAtlas>,
    // Text layout cache
    text_cache: HashMap<String, CachedText>,
}

struct FontAtlas {
    texture: glow::NativeTexture,
    glyphs: HashMap<char, GlyphInfo>,
    size: u32,
}

struct GlyphInfo {
    uv_min: [f32; 2],
    uv_max: [f32; 2],
    advance: f32,
    bearing: [f32; 2],
    size: [f32; 2],
}

struct CachedText {
    vertices: Vec<TextVertex>,
    width: f32,
    height: f32,
}

impl UiRenderer {
    pub fn new(gl: &Context, shader: &ShaderProgram) -> Result<Self> {
        let quad = Quad::new(gl).map_err(|e| anyhow::anyhow!("Quad creation failed: {}", e))?;
        let text_mesh = TextMesh::new(gl).map_err(|e| anyhow::anyhow!("TextMesh creation failed: {}", e))?;

        // Initialize default font (we'll use a simple approach for now)
        let mut renderer = Self {
            quad,
            text_mesh,
            mvp_matrix: [0.0; 16],
            font_atlases: HashMap::new(),
            text_cache: HashMap::new(),
        };

        // Create default font atlas
        renderer.create_default_font_atlas(gl, "manrope_medium", 28)?;
        renderer.create_default_font_atlas(gl, "manrope_bold", 30)?;
        renderer.create_default_font_atlas(gl, "icons", 48)?;

        Ok(renderer)
    }

    fn create_default_font_atlas(&mut self, gl: &Context, name: &str, size: u32) -> Result<()> {
        // Create a simple procedural font atlas
        // In production, this would use a real font rendering library like rusttype or ab_glyph
        let atlas_size = 1024;
        let mut data = vec![0u8; (atlas_size * atlas_size * 4) as usize];

        // For now, create a minimal texture
        let texture = unsafe {
            let tex = gl.create_texture().map_err(|e| anyhow::anyhow!(e))?;
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA as i32,
                atlas_size as i32,
                atlas_size as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                Some(&data),
            );
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            tex
        };

        self.font_atlases.insert(name.to_string(), FontAtlas {
            texture,
            glyphs: HashMap::new(),
            size,
        });

        Ok(())
    }

    pub fn begin_frame(&mut self, width: u32, height: u32) {
        self.mvp_matrix = ortho_matrix(width as f32, height as f32);
    }

    pub fn draw_rect(
        &mut self,
        gl: &Context,
        shader: &ShaderProgram,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        color: [f32; 4],
        border_radius: f32,
    ) {
        shader.use_program(gl);
        shader.set_mvp(gl, &self.mvp_matrix);

        // Create model matrix for this rect
        let mut model = self.mvp_matrix;
        translate_matrix(&mut model, x + width * 0.5, y + height * 0.5);
        scale_matrix(&mut model, width * 0.5, height * 0.5);
        shader.set_mvp(gl, &model);

        shader.set_color(gl, color);
        shader.set_use_texture(gl, false);
        shader.set_border_radius(gl, border_radius);
        shader.set_resolution(gl, width, height);

        self.quad.draw(gl);
    }

    pub fn draw_image(
        &mut self,
        gl: &Context,
        shader: &ShaderProgram,
        texture: glow::NativeTexture,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        color: [f32; 4],
    ) {
        shader.use_program(gl);
        shader.set_mvp(gl, &self.mvp_matrix);

        let mut model = self.mvp_matrix;
        translate_matrix(&mut model, x + width * 0.5, y + height * 0.5);
        scale_matrix(&mut model, width * 0.5, height * 0.5);
        shader.set_mvp(gl, &model);

        shader.set_color(gl, color);
        shader.set_use_texture(gl, true);
        shader.set_texture(gl, 0);
        shader.set_border_radius(gl, 0.0);

        unsafe {
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        }

        self.quad.draw(gl);
    }

    pub fn draw_text(
        &mut self,
        gl: &Context,
        shader: &ShaderProgram,
        text: &str,
        x: f32,
        y: f32,
        font_size: f32,
        color: [f32; 4],
        font_id: &str,
    ) {
        // Check cache first
        let cache_key = format!("{}:{}:{}", font_id, font_size, text);
        if !self.text_cache.contains_key(&cache_key) {
            // Build text vertices (simplified - real implementation would use font atlas)
            let vertices = self.build_text_vertices(text, x, y, font_size, color, font_id);

            if !vertices.is_empty() {
                let width = vertices.iter().map(|v| v.position[0]).fold(0.0, f32::max) - x;
                let height = font_size * 1.2;

                self.text_mesh.update(gl, &vertices);
                let cached = CachedText { vertices, width, height };
                self.text_cache.insert(cache_key.clone(), cached);
            }
        }

        if let Some(cached) = self.text_cache.get(&cache_key) {
            let cached = CachedText { vertices: cached.vertices.clone(), width: cached.width, height: cached.height };
            self.draw_cached_text(gl, shader, &cached, x, y, color);
        }
    }

    fn build_text_vertices(
        &self,
        text: &str,
        x: f32,
        y: f32,
        font_size: f32,
        color: [f32; 4],
        font_id: &str,
    ) -> Vec<TextVertex> {
        // Simplified text rendering - in production use ab_glyph or rusttype
        // This creates placeholder quads for each character
        let mut vertices = Vec::new();
        let char_width = font_size * 0.6;
        let char_height = font_size * 1.0;

        for (i, ch) in text.chars().enumerate() {
            if ch == ' ' {
                continue;
            }

            let cx = x + i as f32 * char_width;
            let cy = y;

            // Create quad for character (6 vertices = 2 triangles)
            let char_vertices = [
                TextVertex { position: [cx, cy], tex_coord: [0.0, 1.0], color },
                TextVertex { position: [cx + char_width, cy], tex_coord: [1.0, 1.0], color },
                TextVertex { position: [cx, cy + char_height], tex_coord: [0.0, 0.0], color },
                TextVertex { position: [cx + char_width, cy], tex_coord: [1.0, 1.0], color },
                TextVertex { position: [cx + char_width, cy + char_height], tex_coord: [1.0, 0.0], color },
                TextVertex { position: [cx, cy + char_height], tex_coord: [0.0, 0.0], color },
            ];

            vertices.extend_from_slice(&char_vertices);
        }

        vertices
    }

    fn draw_cached_text(
        &mut self,
        gl: &Context,
        shader: &ShaderProgram,
        cached: &CachedText,
        x: f32,
        y: f32,
        color: [f32; 4],
    ) {
        shader.use_program(gl);
        shader.set_mvp(gl, &self.mvp_matrix);
        shader.set_use_texture(gl, true);
        shader.set_texture(gl, 0);
        shader.set_border_radius(gl, 0.0);

        // Use default font atlas texture
        if let Some(atlas) = self.font_atlases.get("manrope_medium") {
            unsafe {
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(atlas.texture));
            }
        }

        self.text_mesh.draw(gl);
    }

    // Draw a rounded rectangle with image fill (for album art)
    pub fn draw_rounded_image(
        &mut self,
        gl: &Context,
        shader: &ShaderProgram,
        texture: glow::NativeTexture,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        border_radius: f32,
    ) {
        shader.use_program(gl);
        shader.set_mvp(gl, &self.mvp_matrix);

        let mut model = self.mvp_matrix;
        translate_matrix(&mut model, x + width * 0.5, y + height * 0.5);
        scale_matrix(&mut model, width * 0.5, height * 0.5);
        shader.set_mvp(gl, &model);

        shader.set_color(gl, [1.0, 1.0, 1.0, 1.0]);
        shader.set_use_texture(gl, true);
        shader.set_texture(gl, 0);
        shader.set_border_radius(gl, border_radius);
        shader.set_resolution(gl, width, height);

        unsafe {
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        }

        self.quad.draw(gl);
    }

    // Draw a progress bar
    pub fn draw_progress_bar(
        &mut self,
        gl: &Context,
        shader: &ShaderProgram,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        progress: f32, // 0.0 to 1.0
        bg_color: [f32; 4],
        fg_color: [f32; 4],
    ) {
        // Background
        self.draw_rect(gl, shader, x, y, width, height, bg_color, height * 0.5);
        // Foreground (progress)
        if progress > 0.0 {
            self.draw_rect(gl, shader, x, y, width * progress, height, fg_color, height * 0.5);
        }
    }

    // Draw a button with focus state
    pub fn draw_button(
        &mut self,
        gl: &Context,
        shader: &ShaderProgram,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        label: &str,
        focused: bool,
        active: bool,
        font_id: &str,
    ) {
        let bg_color = if focused {
            [1.0, 1.0, 1.0, 1.0] // White when focused
        } else if active {
            [1.0, 0.0, 0.2, 1.0] // Red accent when active
        } else {
            [0.15, 0.15, 0.2, 1.0] // Dark background
        };

        let text_color = if focused {
            [0.04, 0.04, 0.06, 1.0] // Dark text on white
        } else {
            [1.0, 1.0, 1.0, 1.0]
        };

        self.draw_rect(gl, shader, x, y, width, height, bg_color, height * 0.5);

        let text_x = x + (width - label.len() as f32 * 0.6 * 28.0) * 0.5;
        let text_y = y + (height - 28.0) * 0.5;
        self.draw_text(gl, shader, label, text_x, text_y, 28.0, text_color, font_id);
    }

    // Draw a card (album/playlist item)
    pub fn draw_card(
        &mut self,
        gl: &Context,
        shader: &ShaderProgram,
        texture_mgr: &mut TextureManager,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        title: &str,
        subtitle: &str,
        image_url: &str,
        focused: bool,
        playing: bool,
        is_artist: bool,
    ) -> Result<()> {
        let art_size = if is_artist { height } else { width };
        let art_radius = if is_artist { art_size * 0.5 } else { 24.0 };

        // Load artwork
        let texture = texture_mgr.get_or_load(gl, image_url)?;

        // Draw artwork
        self.draw_rounded_image(gl, shader, texture, x, y, art_size, art_size, art_radius);

        // Focus ring
        if focused {
            self.draw_rect(gl, shader, x - 4.0, y - 4.0, art_size + 8.0, art_size + 8.0, [1.0, 1.0, 1.0, 1.0], art_radius + 4.0);
            // Redraw artwork on top
            self.draw_rounded_image(gl, shader, texture, x, y, art_size, art_size, art_radius);
        }

        // Playing indicator
        if playing {
            self.draw_text(gl, shader, "♪", x + 8.0, y + 8.0, 24.0, [1.0, 0.3, 0.4, 1.0], "manrope_bold");
        }

        // Title
        let text_y = y + art_size + 16.0;
        self.draw_text(gl, shader, title, x, text_y, 26.0, [1.0, 1.0, 1.0, 1.0], "manrope_bold");
        // Subtitle
        self.draw_text(gl, shader, subtitle, x, text_y + 30.0, 22.0, [0.66, 0.67, 0.74, 1.0], "manrope_medium");

        Ok(())
    }

    // Draw a track row (for queue, playlists)
    pub fn draw_track_row(
        &mut self,
        gl: &Context,
        shader: &ShaderProgram,
        texture_mgr: &mut TextureManager,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        index: usize,
        title: &str,
        artist: &str,
        duration: &str,
        image_url: &str,
        focused: bool,
        playing: bool,
    ) -> Result<()> {
        let row_bg = if focused {
            [0.3, 0.3, 0.4, 1.0]
        } else if playing {
            [0.2, 0.15, 0.2, 1.0]
        } else {
            [0.12, 0.12, 0.15, 1.0]
        };

        self.draw_rect(gl, shader, x, y, width, height, row_bg, 12.0);

        // Thumbnail
        let thumb_size = 84.0;
        let texture = texture_mgr.get_or_load(gl, image_url)?;
        self.draw_rounded_image(gl, shader, texture, x + 16.0, y + (height - thumb_size) * 0.5, thumb_size, thumb_size, 14.0);

        // Index or playing indicator
        let index_text = if playing { "♪" } else { &format!("{}", index + 1) };
        let index_color = if playing { [1.0, 0.3, 0.4, 1.0] } else { [0.66, 0.67, 0.74, 1.0] };
        self.draw_text(gl, shader, index_text, x + 120.0, y + (height - 28.0) * 0.5, 28.0, index_color, "manrope_bold");

        // Title and artist
        let meta_x = x + 170.0;
        self.draw_text(gl, shader, title, meta_x, y + 12.0, 26.0, [1.0, 1.0, 1.0, 1.0], "manrope_bold");
        self.draw_text(gl, shader, artist, meta_x, y + 44.0, 22.0, [0.66, 0.67, 0.74, 1.0], "manrope_medium");

        // Duration
        self.draw_text(gl, shader, duration, x + width - 100.0, y + (height - 24.0) * 0.5, 24.0, [0.66, 0.67, 0.74, 1.0], "manrope_medium");

        Ok(())
    }
}