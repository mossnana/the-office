struct Globals {
    view: mat4x4<f32>,
    light: mat4x4<f32>,
    sun: vec4<f32>,
}

@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var shadow_map: texture_depth_2d;
@group(1) @binding(1) var shadow_sampler: sampler_comparison;

struct Input {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) color: vec4<f32>,
    @location(3) m0: vec4<f32>,
    @location(4) m1: vec4<f32>,
    @location(5) m2: vec4<f32>,
    @location(6) m3: vec4<f32>,
}

struct Varying {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) glow: f32,
}

@vertex
fn vertex(in: Input) -> Varying {
    let model = mat4x4<f32>(in.m0, in.m1, in.m2, in.m3);
    let world = model * vec4<f32>(in.pos, 1.0);
    var out: Varying;
    out.clip = globals.view * world;
    out.world = world.xyz;
    out.normal = (model * vec4<f32>(in.normal.xyz, 0.0)).xyz;
    out.color = in.color;
    out.glow = in.normal.w;
    return out;
}

@vertex
fn shadow_vertex(in: Input) -> @builtin(position) vec4<f32> {
    let model = mat4x4<f32>(in.m0, in.m1, in.m2, in.m3);
    return globals.light * model * vec4<f32>(in.pos, 1.0);
}

fn lit_amount(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    let projected = globals.light * vec4<f32>(world + normal * 0.03, 1.0);
    let uv = projected.xy * vec2<f32>(0.5, -0.5) + 0.5;
    let texel = 1.0 / 2048.0;
    var total = 0.0;
    for (var x = -1; x <= 1; x++) {
        for (var y = -1; y <= 1; y++) {
            let offset = vec2<f32>(f32(x), f32(y)) * texel * 1.4;
            total += textureSampleCompareLevel(shadow_map, shadow_sampler, uv + offset, projected.z - 0.0012);
        }
    }
    return total / 9.0;
}

@fragment
fn fragment(in: Varying) -> @location(0) vec4<f32> {
    let normal = normalize(in.normal);
    let albedo = pow(in.color.rgb, vec3<f32>(2.2));
    let night = globals.sun.w;
    let facing = dot(normal, globals.sun.xyz);
    let sun = smoothstep(-0.1, 1.0, facing) * lit_amount(in.world, normal);
    let day_sky = mix(vec3<f32>(0.40, 0.34, 0.31), vec3<f32>(0.56, 0.61, 0.70), normal.y * 0.5 + 0.5);
    let night_sky = mix(vec3<f32>(0.13, 0.14, 0.22), vec3<f32>(0.20, 0.24, 0.36), normal.y * 0.5 + 0.5);
    let sky = mix(day_sky, night_sky, night);
    let sun_color = mix(vec3<f32>(1.0, 0.88, 0.70) * 0.92, vec3<f32>(0.92, 0.58, 0.34) * 0.38, night);
    let grounded = mix(0.72, 1.0, smoothstep(0.0, 0.45, in.world.y + max(normal.y, 0.0)));
    let light = sky * grounded + sun_color * sun;
    let glow_boost = mix(1.25, 1.45, night);
    let color = mix(albedo * light, albedo * glow_boost, in.glow);
    return vec4<f32>(pow(min(color, vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2)), in.color.a);
}
