//! GLSL from the same shading text that Metal and the software host compile: `shade.inc` and `effects.inc` keep to
//! what C and Metal share, so a few words changed make them GLSL. `vert.glsl` and `frag.glsl` are the counterpart
//! of `metal.inc`.

fn is_word(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_alphanumeric() || c == '_')
}

/// Puts `to` for each `from` that stands as a word of its own.
fn swap(text: &str, from: &str, to: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(k) = rest.find(from) {
        let end = k + from.len();
        let before = rest[..k].chars().last().or(out.chars().last());
        let whole = !is_word(before) && !is_word(rest[end..].chars().next());
        out += &rest[..k];
        out += if whole { to } else { from };
        rest = &rest[end..];
    }
    out + rest
}

/// The text between the brackets of SHADE_SRC, without comments, which may hold any word.
fn inside(file: &str) -> String {
    let from = file.find("\nSHADE_SRC(").unwrap() + 11;
    let body = &file[from..file.rfind(')').unwrap()];
    body.lines().map(|l| l.split("//").next().unwrap()).collect::<Vec<_>>().join("\n")
}

pub fn translate(file: &str) -> String {
    let mut s = inside(file);
    // `typedef struct { .. } Name;` is `struct Name { .. };`, and Globals the uniform block that G reads.
    while let Some(k) = s.find("typedef struct {") {
        let shut = k + s[k..].find('}').unwrap();
        let end = shut + s[shut..].find(';').unwrap();
        let name = s[shut + 1..end].trim().to_string();
        let fields = s[k + 16..shut].to_string();
        let new = if name == "Globals" {
            format!("layout(std140) uniform Globals {{{fields}}} G;")
        } else {
            format!("struct {name} {{{fields}}};")
        };
        s.replace_range(k..=end, &new);
    }
    // `TABLE type NAME[n] = { .. };` is `const type NAME[n] = type[n]( .. );`.
    while let Some(k) = s.find("TABLE ") {
        let open = k + s[k..].find('{').unwrap();
        let shut = open + s[open..].find('}').unwrap();
        let kind = s[k + 6..].split(' ').next().unwrap().to_string();
        let count = &s[k + s[k..].find('[').unwrap()..=k + s[k..].find(']').unwrap()];
        let new = format!("const {}{kind}{count}({})", &s[k + 6..open], &s[open + 1..shut]);
        s.replace_range(k..=shut, &new);
    }
    // `(int)(x)` is `int(x)`, and `(float)k` is `float(k)`.
    s = s.replace("(int)(", "int(");
    while let Some(k) = s.find("(float)") {
        let name: String = s[k + 7..].chars().take_while(|&c| is_word(Some(c))).collect();
        s.replace_range(k..k + 7 + name.len(), &format!("float({name})"));
    }
    for (from, to) in [
        ("V2", "vec2"), ("V3", "vec3"), ("V4", "vec4"), ("F2", "vec2"), ("F4", "vec4"),
        ("float2", "vec2"), ("float3", "vec3"), ("float4", "vec4"),
        ("fabs", "abs"), ("atan2", "atan"), ("in", "inward"), ("FN", ""),
    ] {
        s = swap(&s, from, to);
    }
    s
}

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
        let shade = translate(include_str!("../../game/native/shade.inc"));
        let effects = translate(include_str!("../../game/native/effects.inc"));
        Self { shared: format!("{READERS}{shade}{effects}") }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_that_only_c_or_metal_knows_is_left() {
        let s = Sources::new().shared;
        for bad in ["typedef", "(float)", "(int)", "TABLE", "SHADE_SRC", "fabs", "float3"] {
            assert!(!s.contains(bad), "{bad}");
        }
        assert!(s.contains("layout(std140) uniform Globals {") && s.contains("} G;"));
        assert!(s.contains("const vec4 LOOKS[16] = vec4[16]("));
    }

    #[test]
    fn only_whole_words_are_swapped() {
        assert_eq!(swap("in + line(in) + in_", "in", "inward"), "inward + line(inward) + in_");
    }
}
