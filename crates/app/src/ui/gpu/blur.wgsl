@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var sampling: sampler;

struct Vertex {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) radius: f32,
};

@vertex fn vs(@builtin(vertex_index) id: u32, @builtin(instance_index) step: u32) -> Vertex {
    let uv = vec2f(f32((id << 1u) & 2u), f32(id & 2u));
    return Vertex(vec4f(uv * vec2f(2., -2.) + vec2f(-1., 1.), 0., 1.), uv, f32(step) / 256.);
}

@fragment fn fs(in: Vertex) -> @location(0) vec4f {
    if in.radius == 0. { return textureLoad(source, vec2i(in.position.xy), 0); }
    let d = in.radius / vec2f(textureDimensions(source));
    let a = vec2f(d.x, -d.y);
    let c = textureSampleLevel(source, sampling, in.uv, 0.);
    return c * 0.5 + 0.125 * (
        textureSampleLevel(source, sampling, in.uv + d, 0.) +
        textureSampleLevel(source, sampling, in.uv - d, 0.) +
        textureSampleLevel(source, sampling, in.uv + a, 0.) +
        textureSampleLevel(source, sampling, in.uv - a, 0.));
}
