//! The shaders' text. What they share with Metal and the software host is translated by `tools/glsl.blood` as the page is
//! built. `vert.glsl` and `frag.glsl` are the counterpart of `metal.inc`.

const HEAD: &str = "#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
precision highp sampler3D;
precision highp sampler2DShadow;
";

const READERS: &str = "
#define TEX sampler2D
#define DEPTH sampler2D
#define SHADOWS sampler2DShadow
#define CELLS sampler3D
#define WORLD int world
#define AIR world
const int world = 0;
uniform sampler2D grain;
float grain_at(vec2 p, int w) { return textureLod(grain, (p + 0.5) / 256.0, 0.0).x; }
vec4 tex(sampler2D t, vec2 uv) { return textureLod(t, uv, 0.0); }
vec4 cell_at(sampler3D t, vec3 at) { return textureLod(t, at, 0.0); }
float depth_at(sampler2D t, vec2 uv) { return textureLod(t, uv, 0.0).x; }
float shadow_tap(sampler2DShadow t, vec2 uv, float z) { return textureLod(t, vec3(uv, z), 0.0); }
float ramp(float a, float b, float x) {
    float t = clamp((x - a) / (b - a), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}
#define smoothstep ramp
";

pub struct Sources {
    shared: String,
}

impl Sources {
    pub fn new() -> Self {
        Self { shared: format!("{READERS}{}", include_str!("../../build/play/shared.glsl")) }
    }
    /// A whole shader. `what` are the names that choose its parts.
    fn whole(&self, what: &str, text: &str) -> String {
        let chosen: String = what.split_whitespace().map(|w| format!("#define {w}\n")).collect();
        format!("{HEAD}{chosen}{}{text}", self.shared)
    }
    pub fn vertex(&self, what: &str) -> String {
        self.whole(what, include_str!("vert.glsl"))
    }
    pub fn fragment(&self, what: &str) -> String {
        self.whole(what, include_str!("frag.glsl"))
    }
}
