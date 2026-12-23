shader_type spatial;
render_mode diffuse_toon, specular_toon;

// Mobile-friendly stylized painterly/cel shader designed for Godot 4.7 GL Compatibility (GLES3).
// Each of the 6 worlds overrides albedo/rim/tint uniforms at runtime from its palette config.

uniform vec4 albedo_color : source_color = vec4(0.76, 0.58, 0.42, 1.0);
uniform vec4 rim_color : source_color = vec4(0.98, 0.90, 0.72, 1.0);
uniform float rim_strength : hint_range(0.0, 1.5) = 0.35;
uniform float roughness_val : hint_range(0.1, 1.0) = 0.85;

void fragment() {
    float ndotv = clamp(dot(normalize(NORMAL), normalize(VIEW)), 0.0, 1.0);
    float rim = pow(1.0 - ndotv, 3.0) * rim_strength;
    ALBEDO = albedo_color.rgb + rim_color.rgb * rim;
    ROUGHNESS = roughness_val;
}
