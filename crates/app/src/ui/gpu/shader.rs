//! The one WGSL shader of the instanced pipeline: rounded rectangles with
//! borders, glyph coverage, lines, colour glyphs and triangles, each told
//! by its instance's kind. Its own module as the GPU's side of drawing.

pub(super) const SHADER: &str = r#"
struct Globals { viewport: vec2<f32>, pad: vec2<f32> };
@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var atlas_sampler: sampler;
@group(0) @binding(3) var smooth_sampler: sampler;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) fill: vec4<f32>,
    @location(3) border: vec4<f32>,
    @location(4) extra: vec4<f32>,
    @location(5) params: vec4<f32>,
    @location(6) pixel: vec2<f32>,
    @location(7) clip: vec4<f32>,
};

@vertex
fn vs(@builtin(vertex_index) index: u32,
      @location(0) rect: vec4<f32>,
      @location(1) fill: vec4<f32>,
      @location(2) border: vec4<f32>,
      @location(3) extra: vec4<f32>,
      @location(4) params: vec4<f32>,
      @location(5) clip: vec4<f32>) -> Out {
    let corner = vec2<f32>(f32(index & 1u), f32((index >> 1u) & 1u));
    let p = rect.xy + corner * rect.zw;
    var out: Out;
    out.position = vec4<f32>(p.x / globals.viewport.x * 2.0 - 1.0, 1.0 - p.y / globals.viewport.y * 2.0, 0.0, 1.0);
    out.local = corner * rect.zw;
    out.size = rect.zw;
    out.fill = fill;
    out.border = border;
    out.extra = extra;
    out.params = params;
    out.pixel = p;
    out.clip = clip;
    return out;
}

fn rounded(local: vec2<f32>, size: vec2<f32>, radius: f32) -> f32 {
    let half = size * 0.5;
    let q = abs(local - half) - half + vec2<f32>(radius, radius);
    return length(max(q, vec2<f32>(0.0, 0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

// Every colour leaves premultiplied.
@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    if (in.pixel.x < in.clip.x || in.pixel.y < in.clip.y || in.pixel.x >= in.clip.z || in.pixel.y >= in.clip.w) {
        discard;
    }
    let kind = in.params.z;
    if (kind < 0.5) {
        let d = rounded(in.local, in.size, in.params.x);
        let outer = clamp(0.5 - d, 0.0, 1.0);
        let width = in.params.y;
        var inner = outer;
        if (width > 0.0) {
            inner = clamp(0.5 - (d + width), 0.0, 1.0);
        }
        let fill = vec4<f32>(in.fill.rgb * in.fill.a, in.fill.a) * inner;
        let border = vec4<f32>(in.border.rgb * in.border.a, in.border.a) * (outer - inner);
        return fill + border;
    } else if (kind < 1.5) {
        // A glyph's coverage, in the text's colour.
        let uv = mix(in.extra.xy, in.extra.zw, in.local / in.size);
        let coverage = textureSample(atlas, atlas_sampler, uv).a;
        let a = in.fill.a * coverage;
        return vec4<f32>(in.fill.rgb * a, a);
    } else if (kind < 2.5) {
        let pa = in.pixel - in.extra.xy;
        let ba = in.extra.zw - in.extra.xy;
        let h = clamp(dot(pa, ba) / max(dot(ba, ba), 0.0001), 0.0, 1.0);
        let d = length(pa - ba * h) - in.params.w * 0.5;
        let a = in.fill.a * clamp(0.5 - d, 0.0, 1.0);
        return vec4<f32>(in.fill.rgb * a, a);
    } else if (kind < 3.5) {
        // A colour glyph (emoji), SVG mark, or uploaded browser surface texture.
        let uv = mix(in.extra.xy, in.extra.zw, in.local / in.size);
        var c = textureSample(atlas, atlas_sampler, uv);
        if (in.params.w > 0.5) {
            // Scaled up: blended, but never with its neighbours in the atlas.
            let half = 0.5 / vec2<f32>(textureDimensions(atlas));
            c = textureSampleLevel(atlas, smooth_sampler, clamp(uv, in.extra.xy + half, in.extra.zw - half), 0.0);
        }
        var mask = 1.0;
        if (in.params.x > 0.0) {
            mask = clamp(0.5 - rounded(in.local, in.size, in.params.x), 0.0, 1.0);
        }
        let a = c.a * in.fill.a * mask;
        return vec4<f32>(c.rgb * a, a);
    } else {
        // A triangle: the corners are extra.xy, extra.zw and params.xy.
        let p0 = in.extra.xy;
        let p1 = in.extra.zw;
        let p2 = in.params.xy;
        let area = (p1.x - p0.x) * (p2.y - p0.y) - (p1.y - p0.y) * (p2.x - p0.x);
        let s = sign(area);
        let d0 = edge(p0, p1, in.pixel) * s;
        let d1 = edge(p1, p2, in.pixel) * s;
        let d2 = edge(p2, p0, in.pixel) * s;
        let a = in.fill.a * clamp(0.5 + min(d0, min(d1, d2)), 0.0, 1.0);
        return vec4<f32>(in.fill.rgb * a, a);
    }
}

// How far `p` is inside the edge from `a` to `b`, in pixels (signed).
fn edge(a: vec2<f32>, b: vec2<f32>, p: vec2<f32>) -> f32 {
    let ab = b - a;
    let n = vec2<f32>(-ab.y, ab.x) / max(length(ab), 0.0001);
    return dot(p - a, n);
}
"#;
