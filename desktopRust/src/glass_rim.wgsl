/*
 * SimpMusic - https://github.com/maxrave-dev/SimpMusic
 * Copyright (C) 2023-present maxrave-dev and contributors
 *
 * Licensed under the GNU General Public License v3.0 with additional terms
 * under section 7 (see the LICENSE file). In short:
 * - Do not use this code in closed-source or non-GPL software. Any software
 *   that includes it and is distributed must be released, with its full
 *   source code, under the GPL v3.
 * - Keep this notice intact and show "Based on SimpMusic by maxrave-dev"
 *   in the app's About or Credits screen.
 * - Give modified versions a different name, application ID and icon, and do
 *   not use the SimpMusic name or logo.
 * - Do not use this code to train, fine-tune or evaluate AI models.
 *
 * Violations will be reported, including DMCA takedown notices to the
 * hosting service or app store.
 */

// Enhanced Liquid Glass rim shader (parity with composeApp LiquidGlassContainer.kt):
// - Fresnel grazing intensity boost (LiquidGlassKit)
// - Directional 45 deg top-left specular glare streak + softer opposite reflection
// - Subtle chromatic RGB dispersion / prism fringing along curved edges (AndroidLiquidGlassView / liquidGL)
//
// params[0].x = bevel width (px)
// params[0].y = specular/rim strength
// params[0].z = chromatic dispersion strength (0..1)
// params[0].w = Fresnel grazing boost (0..1)
fn shade(input: ShaderInput) -> vec4<f32> {
    let width = ceil(input.params[0].x * input.scale_factor) / input.scale_factor;
    let strength = input.params[0].y;
    let dispersion = input.params[0].z;
    let fresnel_amt = input.params[0].w;

    let half_size = input.size / 2.0;
    let from_center = input.position - half_size;
    var radius = select(input.corner_radii.z, input.corner_radii.y, from_center.y < 0.0);
    if (from_center.x < 0.0) {
        radius = select(input.corner_radii.w, input.corner_radii.x, from_center.y < 0.0);
    }
    let corner = abs(from_center) - half_size + min(radius * 1.5, min(half_size.x, half_size.y));
    var outward = max(corner, vec2<f32>(0.0));
    if (corner.x < 0.0 && corner.y < 0.0) {
        outward = select(vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), corner.x > corner.y);
    }
    let facing = sign(from_center) * outward / max(length(outward), 0.0001);

    // Directional 45-degree key light (top-left primary, softer bottom-right bounce).
    let light_dir = vec2<f32>(-0.70710678, -0.70710678);
    let align = dot(facing, light_dir);
    let key_lit = pow(max(align, 0.0), 1.6);
    let bounce_lit = pow(max(-align, 0.0), 2.0) * 0.55;
    let specular = key_lit + bounce_lit;

    // Fresnel grazing falloff: intensifies sharply right at the curved rim.
    let edge_t = clamp(-input.distance / max(2.0 * width, 0.001), 0.0, 1.0);
    let fresnel = pow(1.0 - edge_t, 2.2);
    let rim_band = 1.0 - smoothstep(0.0, 2.0 * width, -input.distance);

    // Subtle RGB phase shift across the bevel for prism-like chromatic dispersion.
    let shift = dispersion * max(width * 0.85, 0.5);
    let r_band = 1.0 - smoothstep(0.0, 2.0 * width, max(0.0, -input.distance - shift));
    let g_band = rim_band;
    let b_band = 1.0 - smoothstep(0.0, 2.0 * width, -input.distance + shift);

    let white_mix = 1.0 - clamp(dispersion * 0.7, 0.0, 0.7);
    let rgb = mix(
        vec3<f32>(r_band, g_band, b_band),
        vec3<f32>(rim_band),
        white_mix,
    );

    let intensity = mix(specular, specular * 0.55 + fresnel * 0.95, fresnel_amt);
    let alpha = clamp(0.58 * intensity * rim_band * strength, 0.0, 0.95);
    return vec4<f32>(rgb, alpha);
}
