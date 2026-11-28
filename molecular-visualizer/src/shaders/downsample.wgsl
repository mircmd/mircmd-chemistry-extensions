// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

@group(0) @binding(0)
var src_texture: texture_2d<f32>;

@group(0) @binding(1)
var src_sampler: sampler;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    let uv = vec2<f32>(f32(vertex_index / 2u), f32(vertex_index % 2u)) * 2.0;
    var output: VertexOutput;
    output.position = vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
    output.uv = uv;
    return output;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let src_size = vec2<f32>(textureDimensions(src_texture));
    let origin = floor(in.position.xy) * 2.0 + vec2<f32>(0.5);
    let c00 = textureSampleLevel(src_texture, src_sampler, origin / src_size, 0.0);
    let c10 = textureSampleLevel(src_texture, src_sampler, (origin + vec2<f32>(1.0, 0.0)) / src_size, 0.0);
    let c01 = textureSampleLevel(src_texture, src_sampler, (origin + vec2<f32>(0.0, 1.0)) / src_size, 0.0);
    let c11 = textureSampleLevel(src_texture, src_sampler, (origin + vec2<f32>(1.0, 1.0)) / src_size, 0.0);
    return (c00 + c10 + c01 + c11) * 0.25;
}
