// OpenGL ES Lite. Keep the pixel-art transition at texel boundaries, but
// compile a single gradient lookup instead of the RGSS grid and LOD branches.
// Gradients are from the unwrapped UV, so the mip stays stable across tile
// seams. The Lite sampler is isotropic even with anisotropy in options.txt.
fn sprite_at(tiled: vec2<f32>, layer: u32, du: vec2<f32>, dv: vec2<f32>) -> vec4<f32> {
    let edge = globals.filtering.y;
    let texel = tile_uv(tiled) * edge;
    let boundary = round(texel);
    let inverse_width = inverseSqrt(max(du * du + dv * dv, vec2(1e-24))) / edge;
    let delta = clamp((texel - boundary) * inverse_width, vec2(-0.5), vec2(0.5));
    return sprite_grad((boundary + delta) / edge, layer, du, dv);
}
