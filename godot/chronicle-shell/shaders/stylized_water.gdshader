shader_type spatial;
render_mode blend_mix, depth_draw_opaque, cull_back;

// Lightweight stylized water/sea shader for Android GLES3 (works for Aegean sea,
// Solarpunk turquoise tides, Arctic icy harbor, and the Shifting Pale mineral sea).

uniform vec4 shallow_color : source_color = vec4(0.16, 0.62, 0.68, 0.92);
uniform vec4 deep_color : source_color = vec4(0.06, 0.24, 0.38, 0.98);
uniform float wave_speed : hint_range(0.0, 3.0) = 0.7;
uniform float wave_height : hint_range(0.0, 0.5) = 0.08;

void vertex() {
    float wave = sin(VERTEX.x * 0.7 + TIME * wave_speed) * cos(VERTEX.z * 0.7 + TIME * wave_speed * 0.8);
    VERTEX.y += wave * wave_height;
}

void fragment() {
    float fresnel = pow(1.0 - clamp(dot(normalize(NORMAL), normalize(VIEW)), 0.0, 1.0), 2.5);
    ALBEDO = mix(deep_color.rgb, shallow_color.rgb, clamp(fresnel + 0.35, 0.0, 1.0));
    ROUGHNESS = 0.2;
    ALPHA = mix(deep_color.a, shallow_color.a, fresnel);
}
