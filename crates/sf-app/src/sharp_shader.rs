use crate::gfx::SharedState;
use crate::graphics::IS_WEB;
use crate::platform::IS_MOBILE;
use crate::time_shader::shader_source;
use raylib::prelude::*;

const VERTEX: &str = "in vec3 vertexPosition;
in vec2 vertexTexCoord;
in vec4 vertexColor;
out vec2 fragTexCoord;
out vec4 fragColor;
uniform mat4 mvp;
void main() {
    fragTexCoord = vertexTexCoord;
    fragColor = vertexColor;
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}
";
const FRAGMENT: &str = "in vec2 fragTexCoord;
in vec4 fragColor;
out vec4 finalColor;
uniform sampler2D texture0;
uniform vec4 colDiffuse;
void main() {
    finalColor = texture(texture0, fragTexCoord) * colDiffuse * fragColor;
}
";

pub struct SharpShader(Option<Shader>);

impl SharpShader {
    pub fn load(rl: &mut RaylibHandle, thread: &RaylibThread) -> SharpShader {
        if !(IS_WEB || IS_MOBILE) {
            return SharpShader(None);
        }
        let shader = rl.load_shader_from_memory(
            thread,
            Some(&shader_source(VERTEX, true)),
            Some(&shader_source(FRAGMENT, true)),
        );
        if !shader.is_shader_valid() {
            log::warn!("shader net indisponible, shader par défaut");
            return SharpShader(None);
        }
        SharpShader(Some(shader))
    }

    pub fn apply(&mut self) {
        if let Some(shader) = &mut self.0 {
            std::mem::forget(SharedState.begin_shader_mode(shader));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sources_keep_the_names_raylib_binds() {
        for name in ["vertexPosition", "vertexTexCoord", "vertexColor", "mvp"] {
            assert!(VERTEX.contains(name), "{name}");
        }
        for name in ["fragTexCoord", "fragColor", "texture0", "colDiffuse"] {
            assert!(FRAGMENT.contains(name), "{name}");
        }
        for source in [VERTEX, FRAGMENT] {
            let embedded = shader_source(source, true);
            assert!(embedded.starts_with("#version 300 es\nprecision highp float;\n"));
            assert!(!embedded.contains("mediump"));
        }
    }
}
