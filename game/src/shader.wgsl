struct Vertex {
    @location(0) position: vec2f,
    @location(1) uv: vec2f,
    // rgb tint, then opacity
    @location(2) color: vec4f,
    // 1 for normal blending, 0 for additive, -1 for additive in white
    @location(3) cover: f32,
}

struct Varying {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
    @location(2) cover: f32,
}

@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var image_sampler: sampler;

@vertex
fn vertex(v: Vertex) -> Varying {
    return Varying(vec4f(v.position, 0.0, 1.0), v.uv, v.color, v.cover);
}

@fragment
fn fragment(v: Varying) -> @location(0) vec4f {
    // Textures are uploaded with premultiplied alpha.
    let texel = textureSample(image, image_sampler, v.uv);
    // Light (no cover) counts its transparency twice, as in the original.
    let light = mix(texel.a, 1.0, step(0.5, v.cover));
    let brightest = vec3f(max(texel.r, max(texel.g, texel.b)));
    let paint = mix(texel.rgb, brightest, step(v.cover, -0.5));
    return vec4f(paint * light * v.color.rgb * v.color.a, texel.a * v.color.a * max(v.cover, 0.0));
}
