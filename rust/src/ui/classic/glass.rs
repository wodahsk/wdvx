use crate::preferences::Appearance;
use eframe::{
    egui::{self, Color32, Rect, Ui},
    egui_glow::CallbackFn,
    glow::{self, HasContext},
};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct Glass(Arc<Mutex<Option<Option<Gpu>>>>);

struct Gpu {
    program: glow::Program,
    texture: glow::Texture,
    vao: glow::VertexArray,
    uniforms: [Option<glow::UniformLocation>; 6],
    size: [i32; 2],
}

impl Glass {
    pub fn draw(&self, ui: &Ui, area: Rect, appearance: &Appearance, tint: Color32, radius: f32) {
        if !appearance.glass_enabled {
            return;
        }
        let parameters = [
            appearance.glass_blur_radius,
            appearance.glass_lens_amount,
            appearance.glass_opacity,
            appearance.glass_saturation,
            f32::from(appearance.glass_chromatic_aberration),
            f32::from(appearance.glass_depth_effect),
        ];
        let resources = self.0.clone();
        ui.painter().add(egui::PaintCallback {
            rect: area,
            callback: Arc::new(CallbackFn::new(move |info, painter| {
                let gl = painter.gl();
                let view = info.viewport_in_pixels();
                if view.width_px < 2 || view.height_px < 2 {
                    return;
                }
                // This callback runs on the active OpenGL context, between egui paint jobs.
                let mut resources = resources.lock().unwrap();
                let Some(gpu) = resources.get_or_insert_with(|| Gpu::create(gl).ok()) else {
                    return;
                };
                let [width, height] = [view.width_px, view.height_px];
                let scale = info.pixels_per_point;
                unsafe {
                    gl.active_texture(glow::TEXTURE0);
                    gl.bind_texture(glow::TEXTURE_2D, Some(gpu.texture));
                    if gpu.size != [width, height] {
                        gl.copy_tex_image_2d(
                            glow::TEXTURE_2D,
                            0,
                            glow::RGBA,
                            view.left_px,
                            view.from_bottom_px,
                            width,
                            height,
                            0,
                        );
                        gpu.size = [width, height];
                    } else {
                        gl.copy_tex_sub_image_2d(
                            glow::TEXTURE_2D,
                            0,
                            0,
                            0,
                            view.left_px,
                            view.from_bottom_px,
                            width,
                            height,
                        );
                    }
                    gl.use_program(Some(gpu.program));
                    gl.bind_vertex_array(Some(gpu.vao));
                    gl.uniform_1_i32(gpu.uniforms[0].as_ref(), 0);
                    gl.uniform_2_f32(gpu.uniforms[1].as_ref(), width as f32, height as f32);
                    gl.uniform_3_f32(
                        gpu.uniforms[2].as_ref(),
                        f32::from(tint.r()) / 255.0,
                        f32::from(tint.g()) / 255.0,
                        f32::from(tint.b()) / 255.0,
                    );
                    gl.uniform_4_f32(
                        gpu.uniforms[3].as_ref(),
                        parameters[0] * scale,
                        parameters[1] * scale,
                        parameters[2],
                        parameters[3],
                    );
                    gl.uniform_2_f32(gpu.uniforms[4].as_ref(), parameters[4], parameters[5]);
                    gl.uniform_1_f32(gpu.uniforms[5].as_ref(), radius * scale);
                    gl.draw_arrays(glow::TRIANGLES, 0, 3);
                }
            })),
        });
    }

    pub fn close(&self, gl: &glow::Context) {
        if let Some(Some(gpu)) = self.0.lock().unwrap().take() {
            unsafe {
                gl.delete_program(gpu.program);
                gl.delete_texture(gpu.texture);
                gl.delete_vertex_array(gpu.vao);
            }
        }
    }
}

impl Gpu {
    fn create(gl: &glow::Context) -> Result<Self, String> {
        if gl.version().major < 3 {
            return Err("Glass requires OpenGL 3".into());
        }
        let version = if gl.version().is_embedded {
            "#version 300 es\nprecision highp float;\n"
        } else {
            "#version 130\n"
        };
        unsafe {
            let vertex = compile(gl, glow::VERTEX_SHADER, &format!("{version}{VERTEX}"))?;
            let fragment = match compile(gl, glow::FRAGMENT_SHADER, &format!("{version}{FRAGMENT}"))
            {
                Ok(id) => id,
                Err(error) => {
                    gl.delete_shader(vertex);
                    return Err(error);
                }
            };
            let program = gl.create_program()?;
            gl.attach_shader(program, vertex);
            gl.attach_shader(program, fragment);
            gl.link_program(program);
            gl.delete_shader(vertex);
            gl.delete_shader(fragment);
            if !gl.get_program_link_status(program) {
                let error = gl.get_program_info_log(program);
                gl.delete_program(program);
                return Err(error);
            }
            let uniforms = ["backdrop", "size_px", "tint", "design", "effects", "radius"]
                .map(|name| gl.get_uniform_location(program, name));
            let texture = gl.create_texture()?;
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            for (parameter, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, parameter, value as i32);
            }
            Ok(Self {
                program,
                texture,
                vao: gl.create_vertex_array()?,
                uniforms,
                size: [0, 0],
            })
        }
    }
}

fn compile(gl: &glow::Context, kind: u32, source: &str) -> Result<glow::Shader, String> {
    unsafe {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(shader, source);
        gl.compile_shader(shader);
        if gl.get_shader_compile_status(shader) {
            return Ok(shader);
        }
        let error = gl.get_shader_info_log(shader);
        gl.delete_shader(shader);
        Err(error)
    }
}

const VERTEX: &str = r#"
out vec2 uv;
void main() {
  uv = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0);
}
"#;

const FRAGMENT: &str = r#"
uniform sampler2D backdrop;
uniform vec2 size_px;
uniform vec3 tint;
uniform vec4 design;
uniform vec2 effects;
uniform float radius;
in vec2 uv;
out vec4 pixel;
void main() {
  vec2 offset = abs((uv - .5) * size_px) - (size_px * .5 - radius);
  float sdf = length(max(offset, vec2(0.0))) + min(max(offset.x, offset.y), 0.0) - radius;
  if (sdf > .5) discard;
  vec2 unit = 1.0 / size_px;
  vec2 lens = (uv - .5) * smoothstep(-radius, 0.0, sdf) * design.y * unit;
  vec2 p = clamp(uv - lens, vec2(.0), vec2(1.0));
  vec2 blur = unit * design.x * .45;
  vec3 color = texture(backdrop, p).rgb * .28;
  color += texture(backdrop, p + vec2(blur.x,0.0)).rgb * .12;
  color += texture(backdrop, p - vec2(blur.x,0.0)).rgb * .12;
  color += texture(backdrop, p + vec2(0.0,blur.y)).rgb * .12;
  color += texture(backdrop, p - vec2(0.0,blur.y)).rgb * .12;
  color += texture(backdrop, p + blur).rgb * .06 + texture(backdrop, p - blur).rgb * .06;
  color += texture(backdrop, p + vec2(blur.x,-blur.y)).rgb * .06 + texture(backdrop, p + vec2(-blur.x,blur.y)).rgb * .06;
  if (effects.x > .5) {
    float stroke = smoothstep(-5.0, 0.0, sdf) * .16;
    color.r = mix(color.r, texture(backdrop,p + lens*.35).r, stroke);
    color.b = mix(color.b, texture(backdrop,p - lens*.35).b, stroke);
  }
  float gray = dot(color, vec3(.2126,.7152,.0722));
  color = mix(mix(vec3(gray), color, design.w), tint, design.z);
  float light = 0.0;
  if (radius > 0.0) {
    float bright = step(.5, gray);
    color -= (1.0 - smoothstep(.32, .99, uv.y)) * mix(.028, .13, bright);
    light = smoothstep(-3.0, .0, sdf) * (.05 + .08 * effects.y) * (uv.y * 2.0 - 1.0);
  }
  float alpha = 1.0 - smoothstep(-.5,.5,sdf);
  pixel = vec4(clamp(color + light,0.0,1.0) * alpha, alpha);
}
"#;
