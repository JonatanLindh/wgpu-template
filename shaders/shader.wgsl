struct Uniforms {
    resolution: vec2f,
    mouse: vec2f,
    time: f32,
    frame: u32,
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

{% if compute %}
@group(1) @binding(0)
var<storage, read> wave_data: array<f32>;
{% endif %}

struct VertexOutput {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOutput {
    // Fullscreen triangle (oversized, clipped to screen)
    var pos = array<vec2f, 3>(
        vec2f(-1.0, -1.0),
        vec2f( 3.0, -1.0),
        vec2f(-1.0,  3.0),
    );

    var out: VertexOutput;
    out.position = vec4f(pos[idx], 0.0, 1.0);
    out.uv = pos[idx] * 0.5 + 0.5;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4f {
    let aspect = u.resolution.x / u.resolution.y;
    var uv = in.uv - 0.5;
    uv.x *= aspect;

    let t = u.time;

    let r = length(uv);
    let a = atan2(uv.y, uv.x);

    {% if compute %}
    // Sample compute wave data based on radial distance
    let wave_count = 1024u;
    let wave_idx = u32(fract(r * 4.0) * f32(wave_count)) % wave_count;
    let wave = wave_data[wave_idx];

    let rings = sin(r * 20.0 - t * 3.0 + wave * 6.28) * 0.5 + 0.5;
    let spiral = sin(a * 5.0 + r * 10.0 - t * 2.0) * 0.5 + 0.5;

    let col = vec3f(
        rings * (sin(t * 0.7) * 0.5 + 0.5) + wave * 0.25,
        spiral * (cos(t * 1.1) * 0.5 + 0.5) * (0.8 + wave * 0.4),
        (rings + spiral) * 0.4 * (sin(t * 0.3 + 2.0) * 0.5 + 0.5) + wave * 0.15,
    );
    {% else %}
    let rings = sin(r * 20.0 - t * 3.0) * 0.5 + 0.5;
    let spiral = sin(a * 5.0 + r * 10.0 - t * 2.0) * 0.5 + 0.5;

    let col = vec3f(
        rings * (sin(t * 0.7) * 0.5 + 0.5),
        spiral * (cos(t * 1.1) * 0.5 + 0.5),
        (rings + spiral) * 0.4 * (sin(t * 0.3 + 2.0) * 0.5 + 0.5),
    );
    {% endif %}

    let vignette = 1.0 - smoothstep(0.3, 0.8, r);

    return vec4f(col * vignette, 1.0);
}
