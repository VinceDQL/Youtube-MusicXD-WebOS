// OpenGL ES 2 Shaders for UI rendering

use anyhow::Result;
use glow::{Context, HasContext, NativeProgram, NativeShader};

pub struct ShaderProgram {
    gl: Context,
    program: NativeProgram,
    // Uniform locations
    u_mvp: Option<glow::NativeUniformLocation>,
    u_color: Option<glow::NativeUniformLocation>,
    u_texture: Option<glow::NativeUniformLocation>,
    u_use_texture: Option<glow::NativeUniformLocation>,
    u_border_radius: Option<glow::NativeUniformLocation>,
    u_resolution: Option<glow::NativeUniformLocation>,
    // Attribute locations
    a_position: u32,
    a_tex_coord: u32,
}

impl ShaderProgram {
    pub fn new(gl: &Context) -> Result<Self> {
        unsafe {
            // Vertex shader for UI elements
            let vertex_shader = Self::compile_shader(
                gl,
                glow::VERTEX_SHADER,
                r#"
                attribute vec2 a_position;
                attribute vec2 a_tex_coord;
                varying vec2 v_tex_coord;
                uniform mat4 u_mvp;
                void main() {
                    v_tex_coord = a_tex_coord;
                    gl_Position = u_mvp * vec4(a_position, 0.0, 1.0);
                }
                "#,
            )?;

            // Fragment shader with rounded rect support
            let fragment_shader = Self::compile_shader(
                gl,
                glow::FRAGMENT_SHADER,
                r#"
                precision mediump float;
                varying vec2 v_tex_coord;
                uniform vec4 u_color;
                uniform sampler2D u_texture;
                uniform bool u_use_texture;
                uniform float u_border_radius;
                uniform vec2 u_resolution;

                float rounded_rect_sdf(vec2 pos, vec2 size, float radius) {
                    vec2 half_size = size * 0.5;
                    vec2 d = abs(pos) - half_size + vec2(radius);
                    float outside = length(max(d, 0.0)) - radius;
                    float inside = max(d.x, d.y);
                    return min(outside, inside);
                }

                void main() {
                    vec2 center = u_resolution * 0.5;
                    vec2 pos = (gl_FragCoord.xy - center);
                    float dist = rounded_rect_sdf(pos, u_resolution, u_border_radius);

                    vec4 color = u_color;
                    if (u_use_texture) {
                        color *= texture2D(u_texture, v_tex_coord);
                    }

                    // Anti-aliased edge
                    float aa = fwidth(dist);
                    float alpha = smoothstep(aa, -aa, dist);
                    color.a *= alpha;

                    gl_FragColor = color;
                }
                "#,
            )?;

            let program = gl.create_program()?;
            gl.attach_shader(program, vertex_shader);
            gl.attach_shader(program, fragment_shader);
            gl.link_program(program);

            if !gl.get_program_link_status(program) {
                let err = gl.get_program_info_log(program);
                gl.delete_program(program);
                return Err(anyhow::anyhow!("Shader link failed: {}", err));
            }

            // Get uniform locations
            let u_mvp = gl.get_uniform_location(program, "u_mvp");
            let u_color = gl.get_uniform_location(program, "u_color");
            let u_texture = gl.get_uniform_location(program, "u_texture");
            let u_use_texture = gl.get_uniform_location(program, "u_use_texture");
            let u_border_radius = gl.get_uniform_location(program, "u_border_radius");
            let u_resolution = gl.get_uniform_location(program, "u_resolution");

            // Get attribute locations
            let a_position = gl.get_attrib_location(program, "a_position") as u32;
            let a_tex_coord = gl.get_attrib_location(program, "a_tex_coord") as u32;

            // Clean up shaders
            gl.detach_shader(program, vertex_shader);
            gl.detach_shader(program, fragment_shader);
            gl.delete_shader(vertex_shader);
            gl.delete_shader(fragment_shader);

            Ok(Self {
                gl: gl.clone(),
                program,
                u_mvp,
                u_color,
                u_texture,
                u_use_texture,
                u_border_radius,
                u_resolution,
                a_position,
                a_tex_coord,
            })
        }
    }

    fn compile_shader(gl: &Context, shader_type: u32, source: &str) -> Result<NativeShader> {
        unsafe {
            let shader = gl.create_shader(shader_type)?;
            gl.shader_source(shader, source);
            gl.compile_shader(shader);

            if !gl.get_shader_compile_status(shader) {
                let err = gl.get_shader_info_log(shader);
                gl.delete_shader(shader);
                return Err(anyhow::anyhow!("Shader compile failed: {}", err));
            }
            Ok(shader)
        }
    }

    pub fn use_program(&self) {
        unsafe {
            self.gl.use_program(Some(self.program));
        }
    }

    pub fn set_mvp(&self, matrix: &[f32; 16]) {
        unsafe {
            self.gl.uniform_matrix_4_f32_slice(self.u_mvp.as_ref(), false, matrix);
        }
    }

    pub fn set_color(&self, color: [f32; 4]) {
        unsafe {
            self.gl.uniform_4_f32(self.u_color.as_ref(), color[0], color[1], color[2], color[3]);
        }
    }

    pub fn set_texture(&self, texture_unit: i32) {
        unsafe {
            self.gl.uniform_1_i32(self.u_texture.as_ref(), texture_unit);
        }
    }

    pub fn set_use_texture(&self, use_tex: bool) {
        unsafe {
            self.gl.uniform_1_i32(self.u_use_texture.as_ref(), use_tex as i32);
        }
    }

    pub fn set_border_radius(&self, radius: f32) {
        unsafe {
            self.gl.uniform_1_f32(self.u_border_radius.as_ref(), radius);
        }
    }

    pub fn set_resolution(&self, width: f32, height: f32) {
        unsafe {
            self.gl.uniform_2_f32(self.u_resolution.as_ref(), width, height);
        }
    }

    pub fn enable_attributes(&self) {
        unsafe {
            self.gl.enable_vertex_attrib_array(self.a_position);
            self.gl.enable_vertex_attrib_array(self.a_tex_coord);
        }
    }

    pub fn disable_attributes(&self) {
        unsafe {
            self.gl.disable_vertex_attrib_array(self.a_position);
            self.gl.disable_vertex_attrib_array(self.a_tex_coord);
        }
    }

    pub fn vertex_attrib_pointer_position(&self, buffer: glow::NativeBuffer, stride: i32, offset: i32) {
        unsafe {
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            self.gl.vertex_attrib_pointer_f32(self.a_position, 2, glow::FLOAT, false, stride, offset);
        }
    }

    pub fn vertex_attrib_pointer_tex_coord(&self, buffer: glow::NativeBuffer, stride: i32, offset: i32) {
        unsafe {
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            self.gl.vertex_attrib_pointer_f32(self.a_tex_coord, 2, glow::FLOAT, false, stride, offset);
        }
    }

    pub fn program_id(&self) -> NativeProgram {
        self.program
    }
}

impl Drop for ShaderProgram {
    fn drop(&mut self) {
        unsafe {
            self.gl.delete_program(self.program);
        }
    }
}