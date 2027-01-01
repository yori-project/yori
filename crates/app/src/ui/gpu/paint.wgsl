struct Stop {
    colour: vec4f,
    position: vec4f,
};
struct Layer {
    rect: vec4f,
    clip: vec4f,
    viewport: vec4f,
    geometry: vec4f,
    // border width, opacity, number of stops, kind
    params: vec4f,
    corners: vec4f,
    stops: array<Stop, 64>,
};

@group(0) @binding(0) var<uniform> layer: Layer;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var sampling: sampler;

@vertex fn vs(@builtin(vertex_index) id: u32) -> @builtin(position) vec4f {
    let corner = vec2f(f32(id & 1u), f32(id >> 1u));
    var p = layer.rect.xy + corner * layer.rect.zw;
    if layer.params.w == 6. {
        let extent = max(0., layer.geometry.z + layer.geometry.w);
        p += layer.geometry.xy + (corner * 2. - 1.) * extent;
    }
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

fn distance_to_box(p: vec2f, size: vec2f) -> f32 {
    let center = p - size * 0.5;
    let pair = select(layer.corners.xy, layer.corners.wz, center.y > 0.);
    let r = min(select(pair.x, pair.y, center.x > 0.), min(size.x, size.y) * 0.5);
    let d = abs(center) - size * 0.5 + r;
    return length(max(d, vec2f(0.))) + min(max(d.x, d.y), 0.) - r;
}

fn clipped(pixel: vec2f) -> bool {
    return any(pixel < layer.clip.xy) || any(pixel >= layer.clip.zw);
}

@fragment fn coverage(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    if clipped(pixel.xy) { discard; }
    let edge = distance_to_box(pixel.xy - layer.rect.xy, layer.rect.zw);
    return vec4f(clamp(0.5 - edge, 0., 1.));
}

@fragment fn fs(@builtin(position) pixel: vec4f) -> @location(0) vec4f {
    let p = pixel.xy - layer.rect.xy;
    let size = layer.rect.zw;
    let edge = distance_to_box(p, size);
    let kind = layer.params.w;
    var colour: vec4f;
    var mask = clamp(0.5 - edge, 0., 1.);
    if kind == 7. {
        colour = textureSampleLevel(picture, sampling, pixel.xy / layer.viewport.xy, 0.);
    } else if kind == 6. {
        let g = layer.geometry;
        let d = distance_to_box(p - g.xy, size) - g.w;
        let blur = max(0.5, g.z);
        // Cut out the original silhouette, even for a displaced shadow.
        mask = select(0., 1. - smoothstep(-blur, blur, d), edge > 0.);
        colour = layer.stops[0].colour;
    } else if kind >= 4. {
        colour = layer.stops[0].colour;
        if kind == 5. {
            mask = max(0., mask - clamp(0.5 - edge - layer.params.x, 0., 1.));
        }
    } else if kind >= 2. {
        let uv = (p - layer.geometry.xy) / layer.geometry.zw;
        colour = textureSample(picture, sampling, uv);
        if layer.params.w == 2. && (any(uv < vec2f(0.)) || any(uv > vec2f(1.))) { discard; }
    } else {
        colour = gradient(p, size);
        let noise = fract(52.982 * fract(dot(pixel.xy, vec2f(0.06711, 0.00584)))) - 0.5;
        colour = vec4f(clamp(colour.rgb + noise / 255., vec3f(0.), vec3f(colour.a)), colour.a);
    }
    if clipped(pixel.xy) { discard; }
    return colour * layer.params.y * mask;
}
