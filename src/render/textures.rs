// Texture management for OpenGL ES 2

use anyhow::Result;
use glow::{Context, HasContext, NativeTexture};
use image::{DynamicImage, GenericImageView, ImageFormat};
use std::collections::HashMap;
use std::sync::Arc;
use tracing::{debug, warn};

pub struct TextureManager {
    gl: Context,
    textures: HashMap<String, TextureEntry>,
    default_texture: Option<NativeTexture>,
}

struct TextureEntry {
    texture: NativeTexture,
    width: u32,
    height: u32,
    // Reference count for caching
    ref_count: usize,
}

impl TextureManager {
    pub fn new(gl: &Context) -> Result<Self> {
        Ok(Self {
            gl: gl.clone(),
            textures: HashMap::new(),
            default_texture: None,
        })
    }

    pub fn get_or_load(&mut self, url: &str) -> Result<NativeTexture> {
        if let Some(entry) = self.textures.get_mut(url) {
            entry.ref_count += 1;
            return Ok(entry.texture);
        }

        // Check if it's a local file or remote URL
        let texture = if url.starts_with("http") {
            self.load_from_url(url)?
        } else {
            self.load_from_file(url)?
        };

        let entry = TextureEntry {
            texture,
            width: 0, // Will be set after load
            height: 0,
            ref_count: 1,
        };

        self.textures.insert(url.to_string(), entry);
        Ok(texture)
    }

    fn load_from_url(&mut self, url: &str) -> Result<NativeTexture> {
        // In a real implementation, this would use an async HTTP client
        // For now, return a placeholder texture
        warn!("Remote texture loading not yet implemented: {}", url);
        self.create_placeholder_texture(300, 300, [0.3, 0.3, 0.4, 1.0])
    }

    fn load_from_file(&mut self, path: &str) -> Result<NativeTexture> {
        let img = image::open(path)?;
        self.upload_image(&img)
    }

    pub fn upload_image(&mut self, img: &DynamicImage) -> Result<NativeTexture> {
        let (width, height) = img.dimensions();
        let rgba = img.to_rgba8();

        let texture = self.create_texture_from_data(width, height, &rgba)?;
        Ok(texture)
    }

    fn create_texture_from_data(&self, width: u32, height: u32, data: &[u8]) -> Result<NativeTexture> {
        unsafe {
            let texture = self.gl.create_texture()?;
            self.gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            self.gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA as i32,
                width as i32,
                height as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                Some(data),
            );
            self.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            self.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            self.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            self.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            self.gl.generate_mipmap(glow::TEXTURE_2D);
            Ok(texture)
        }
    }

    fn create_placeholder_texture(&self, width: u32, height: u32, color: [f32; 4]) -> Result<NativeTexture> {
        let mut data = Vec::with_capacity((width * height * 4) as usize);
        let r = (color[0] * 255.0) as u8;
        let g = (color[1] * 255.0) as u8;
        let b = (color[2] * 255.0) as u8;
        let a = (color[3] * 255.0) as u8;

        for _ in 0..(width * height) {
            data.push(r);
            data.push(g);
            data.push(b);
            data.push(a);
        }

        self.create_texture_from_data(width, height, &data)
    }

    pub fn get_default(&mut self) -> Result<NativeTexture> {
        if let Some(tex) = self.default_texture {
            return Ok(tex);
        }

        let tex = self.create_placeholder_texture(64, 64, [0.5, 0.5, 0.5, 1.0])?;
        self.default_texture = Some(tex);
        Ok(tex)
    }

    pub fn release(&mut self, url: &str) {
        if let Some(entry) = self.textures.get_mut(url) {
            entry.ref_count = entry.ref_count.saturating_sub(1);
            if entry.ref_count == 0 {
                unsafe {
                    self.gl.delete_texture(entry.texture);
                }
                self.textures.remove(url);
            }
        }
    }

    pub fn clear_unused(&mut self) {
        self.textures.retain(|_, entry| {
            if entry.ref_count == 0 {
                unsafe {
                    self.gl.delete_texture(entry.texture);
                }
                false
            } else {
                true
            }
        });
    }
}

impl Drop for TextureManager {
    fn drop(&mut self) {
        unsafe {
            for entry in self.textures.values() {
                self.gl.delete_texture(entry.texture);
            }
            if let Some(tex) = self.default_texture {
                self.gl.delete_texture(tex);
            }
        }
    }
}