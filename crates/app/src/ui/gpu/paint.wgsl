struct Stop {
    colour: vec4f,
    position: vec4f,
};
struct Layer {
    rect: vec4f,
    clip: vec4f,
    viewport: vec4f,
    geometry: vec4f,
    // corner radius, opacity, number of stops, kind
    params: vec4f,
    stops: array<Stop, 64>,
};

@group(0) @binding(0) var<uniform> layer: Layer;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var sampling: sampler;

@vertex fn vs(@builtin(vertex_index) id: u32) -> @builtin(position) vec4f {
    let corner = vec2f(f32(id & 1u), f32(id >> 1u));
    let p = layer.rect.xy + corner * layer.rect.zw;
    return vec4f(p / layer.viewport.xy * vec2f(2., -2.) + vec2f(-1., 1.), 0., 1.);
}

fn gradient(p: vec2f, size: vec2f) -> vec4f {
    let g = layer.geometry;
    var t = 0.5 + dot(p - size * 0.5, g.xy) / dot(size, abs(g.xy));
    if layer.params.w == 1. {
        let origin = g.xy * size;
        t = distance(p, origin) / (g.z * length(max(origin, size - origin)));
    }
    var lo = 0u;
    var hi = u32(layer.params.z);
    // Upper bound. At a repeated position the last stop wins.
    for (var i = 0; i < 7 && lo < hi; i++) {
        let mid = (lo + hi) / 2u;
        if t < layer.stops[mid].position.x { hi = mid; } else { lo = mid + 1u; }
    }
    if lo == 0u { return layer.stops[0].colour; }
    let a = layer.stops[lo - 1u];
    if lo == u32(layer.params.z) { return a.colour; }
    let b = layer.stops[lo];
    return mix(a.colour, b.colour, (t - a.position.x) / (b.position.x - a.position.x));
}

@fragment fn fs(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let p = pixel.xy - layer.rect.xy;
    let size = layer.rect.zw;
    let r = min(layer.params.x, min(size.x, size.y) * 0.5);
    let d = abs(p - size * 0.5) - size * 0.5 + r;
    let edge = length(max(d, vec2f(0.))) + min(max(d.x, d.y), 0.) - r;
    var colour: vec4f;
    if layer.params.w >= 2. {
        let uv = (p - layer.geometry.xy) / layer.geometry.zw;
        colour = textureSample(picture, sampling, uv);
        if layer.params.w == 2. && (any(uv < vec2f(0.)) || any(uv > vec2f(1.))) { discard; }
    } else {
        colour = gradient(p, size);
        let noise = fract(52.982 * fract(dot(pixel.xy, vec2f(0.06711, 0.00584)))) - 0.5;
        colour = vec4f(clamp(colour.rgb + noise / 255., vec3f(0.), vec3f(colour.a)), colour.a);
    }
    if any(pixel.xy < layer.clip.xy) || any(pixel.xy >= layer.clip.zw) { discard; }
    return colour * layer.params.y * clamp(0.5 - edge, 0., 1.);
}
