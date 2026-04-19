struct Params {
    time: f32,
    count: u32,
};

@group(0) @binding(0)
var<uniform> params: Params;

@group(0) @binding(1)
var<storage, read_write> data: array<f32>;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= params.count {
        return;
    }

    let t = params.time;
    let x = f32(i) / f32(params.count);

    data[i] = sin(x * 6.2831853 + t) * 0.5 + 0.5;
}
