// Geometry buffers for UI rendering

use glow::{Context, HasContext, NativeBuffer, NativeVertexArray};
use std::mem;

pub struct Quad {
    vao: NativeVertexArray,
    vbo: NativeBuffer,
    ebo: NativeBuffer,
    vertex_count: i32,
}

impl Quad {
    pub fn new(gl: &Context) -> Result<Self, String> {
        unsafe {
            // Full-screen quad vertices: position (x, y), tex_coord (u, v)
            let vertices: [f32; 16] = [
                // x, y, u, v
                -1.0, -1.0, 0.0, 0.0, // bottom-left
                1.0, -1.0, 1.0, 0.0,  // bottom-right
                1.0, 1.0, 1.0, 1.0,   // top-right
                -1.0, 1.0, 0.0, 1.0,  // top-left
            ];

            let indices: [u16; 6] = [0, 1, 2, 2, 3, 0];

            let vao = gl.create_vertex_array().map_err(|e| e.to_string())?;
            gl.bind_vertex_array(Some(vao));

            let vbo = gl.create_buffer().map_err(|e| e.to_string())?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                bytemuck::cast_slice(&vertices),
                glow::STATIC_DRAW,
            );

            let ebo = gl.create_buffer().map_err(|e| e.to_string())?;
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
            gl.buffer_data_u8_slice(
                glow::ELEMENT_ARRAY_BUFFER,
                bytemuck::cast_slice(&indices),
                glow::STATIC_DRAW,
            );

            // Position attribute (location 0)
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 4 * mem::size_of::<f32>() as i32, 0);

            // TexCoord attribute (location 1)
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 4 * mem::size_of::<f32>() as i32, 2 * mem::size_of::<f32>() as i32);

            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, None);

            Ok(Self {
                vao,
                vbo,
                ebo,
                vertex_count: 6,
            })
        }
    }

    pub fn draw(&self, gl: &Context) {
        unsafe {
            gl.bind_vertex_array(Some(self.vao));
            gl.draw_elements(glow::TRIANGLES, self.vertex_count, glow::UNSIGNED_SHORT, 0);
            gl.bind_vertex_array(None);
        }
    }

    pub fn vao(&self) -> NativeVertexArray {
        self.vao
    }
}

impl Drop for Quad {
    fn drop(&mut self) {
        // Note: We can't safely drop here without the GL context
        // The renderer will handle cleanup
    }
}

pub struct RoundedRect {
    vao: NativeVertexArray,
    vbo: NativeBuffer,
    ebo: NativeBuffer,
    vertex_count: i32,
    radius: f32,
}

impl RoundedRect {
    pub fn new(gl: &Context, radius: f32) -> Result<Self, String> {
        // Generate vertices for a rounded rectangle
        // We'll use a simple quad and handle rounding in the shader
        let vertices: [f32; 16] = [
            -1.0, -1.0, 0.0, 0.0,
            1.0, -1.0, 1.0, 0.0,
            1.0, 1.0, 1.0, 1.0,
            -1.0, 1.0, 0.0, 1.0,
        ];

        let indices: [u16; 6] = [0, 1, 2, 2, 3, 0];

        unsafe {
            let vao = gl.create_vertex_array().map_err(|e| e.to_string())?;
            gl.bind_vertex_array(Some(vao));

            let vbo = gl.create_buffer().map_err(|e| e.to_string())?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.buffer_data_u8_slice(
                glow::ARRAY_BUFFER,
                bytemuck::cast_slice(&vertices),
                glow::STATIC_DRAW,
            );

            let ebo = gl.create_buffer().map_err(|e| e.to_string())?;
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
            gl.buffer_data_u8_slice(
                glow::ELEMENT_ARRAY_BUFFER,
                bytemuck::cast_slice(&indices),
                glow::STATIC_DRAW,
            );

            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 4 * mem::size_of::<f32>() as i32, 0);

            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 4 * mem::size_of::<f32>() as i32, 2 * mem::size_of::<f32>() as i32);

            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, None);

            Ok(Self {
                vao,
                vbo,
                ebo,
                vertex_count: 6,
                radius,
            })
        }
    }

    pub fn draw(&self, gl: &Context, shader: &crate::render::shaders::ShaderProgram, x: f32, y: f32, w: f32, h: f32) {
        // Set resolution uniform for SDF rounding
        shader.set_resolution(gl, w, h);
        shader.set_border_radius(gl, self.radius);

        unsafe {
            gl.bind_vertex_array(Some(self.vao));
            gl.draw_elements(glow::TRIANGLES, self.vertex_count, glow::UNSIGNED_SHORT, 0);
            gl.bind_vertex_array(None);
        }
    }
}

// Text rendering geometry
pub struct TextMesh {
    vao: NativeVertexArray,
    vbo: NativeBuffer,
    vertex_count: i32,
}

impl TextMesh {
    pub fn new(gl: &Context) -> Result<Self, String> {
        unsafe {
            let vao = gl.create_vertex_array().map_err(|e| e.to_string())?;
            gl.bind_vertex_array(Some(vao));

            let vbo = gl.create_buffer().map_err(|e| e.to_string())?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            // Dynamic buffer for text vertices
            gl.buffer_data_size(glow::ARRAY_BUFFER, (4096 * mem::size_of::<TextVertex>()) as i32, glow::DYNAMIC_DRAW);

            // Position
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, mem::size_of::<TextVertex>() as i32, 0);

            // TexCoord
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, mem::size_of::<TextVertex>() as i32, 2 * mem::size_of::<f32>() as i32);

            // Color
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 4, glow::FLOAT, false, mem::size_of::<TextVertex>() as i32, 4 * mem::size_of::<f32>() as i32);

            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);

            Ok(Self {
                vao,
                vbo,
                vertex_count: 0,
            })
        }
    }

    pub fn update(&mut self, gl: &Context, vertices: &[TextVertex]) {
        self.vertex_count = vertices.len() as i32;
        unsafe {
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
            gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, bytemuck::cast_slice(vertices));
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
        }
    }

    pub fn draw(&self, gl: &Context) {
        if self.vertex_count == 0 {
            return;
        }
        unsafe {
            gl.bind_vertex_array(Some(self.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, self.vertex_count);
            gl.bind_vertex_array(None);
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct TextVertex {
    pub position: [f32; 2],
    pub tex_coord: [f32; 2],
    pub color: [f32; 4],
}

unsafe impl bytemuck::Pod for TextVertex {}
unsafe impl bytemuck::Zeroable for TextVertex {}

impl Default for TextVertex {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0],
            tex_coord: [0.0, 0.0],
            color: [1.0, 1.0, 1.0, 1.0],
        }
    }
}

// Helper for matrix math
pub fn ortho_matrix(width: f32, height: f32) -> [f32; 16] {
    [
        2.0 / width, 0.0, 0.0, 0.0,
        0.0, -2.0 / height, 0.0, 0.0,
        0.0, 0.0, -1.0, 0.0,
        -1.0, 1.0, 0.0, 1.0,
    ]
}

pub fn translate_matrix(mat: &mut [f32; 16], x: f32, y: f32) {
    mat[12] += mat[0] * x + mat[4] * y;
    mat[13] += mat[1] * x + mat[5] * y;
    mat[14] += mat[2] * x + mat[6] * y;
    mat[15] += mat[3] * x + mat[7] * y;
}

pub fn scale_matrix(mat: &mut [f32; 16], x: f32, y: f32) {
    mat[0] *= x;
    mat[1] *= x;
    mat[2] *= x;
    mat[3] *= x;
    mat[4] *= y;
    mat[5] *= y;
    mat[6] *= y;
    mat[7] *= y;
}