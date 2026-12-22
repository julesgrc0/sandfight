in vec2 fragTexCoord;
in vec4 fragColor;
uniform sampler2D texture0;
uniform vec3 tint;
uniform float amount;
uniform float seconds;
uniform vec2 size;
out vec4 finalColor;

void main() {
    float row = floor(fragTexCoord.y * size.y);
    float band = floor(row / 8.0);
    float shift = floor(sin(band * 0.9 + seconds * 3.0) + 0.5) / size.x;
    vec2 at = vec2(clamp(fragTexCoord.x + shift * amount, 0.0, 1.0), fragTexCoord.y);
    vec3 base = texture(texture0, at).rgb;
    float light = dot(base, vec3(0.299, 0.587, 0.114));
    vec3 mixed = mix(base, tint * (0.35 + light), 0.35 * amount);
    float line = mod(row, 4.0) < 1.0 ? 1.0 - 0.12 * amount : 1.0;
    finalColor = vec4(mixed * line, 1.0);
}
