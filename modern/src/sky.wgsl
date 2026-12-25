// Procedural deep-space backdrop along the scene's own view rays. The costly gas is
// baked once into a cube map; the sharp galaxy and cluster are evaluated per pixel.
struct Sky {
    center: vec4<f32>,
    right: vec4<f32>,
    down: vec4<f32>,
};
@group(0) @binding(0) var<uniform> sky: Sky;
@group(0) @binding(1) var gas_map: texture_cube<f32>;
@group(0) @binding(2) var gas_sampler: sampler;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) ray: vec3<f32>,
};

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> VertexOut {
    let p = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u)) * 2.0 - 1.0;
    var out: VertexOut;
    out.position = vec4<f32>(p, 0.0, 1.0);
    out.ray = sky.center.xyz + sky.right.xyz * p.x - sky.down.xyz * p.y;
    return out;
}

fn hash(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let e = vec2<f32>(0.0, 1.0);
    return mix(
        mix(mix(hash(i), hash(i + e.yxx), u.x), mix(hash(i + e.xyx), hash(i + e.yyx), u.x), u.y),
        mix(mix(hash(i + e.xxy), hash(i + e.yxy), u.x), mix(hash(i + e.xyy), hash(i + e.yyy), u.x), u.y),
        u.z,
    );
}

fn fbm(start: vec3<f32>) -> f32 {
    // Rotating each octave hides the noise lattice.
    let turn = mat3x3<f32>(0.0, 0.8, 0.6, -0.8, 0.36, -0.48, -0.6, -0.48, 0.64);
    var p = start;
    var sum = 0.0;
    var amplitude = 0.5;
    for (var i = 0; i < 5; i++) {
        sum += amplitude * noise(p);
        p = turn * p * 2.03 + 17.0;
        amplitude *= 0.5;
    }
    return sum / 0.96875;
}

fn nebula(dir: vec3<f32>, at: vec3<f32>, radius: f32, seed: f32, rim: vec3<f32>, heart: vec3<f32>) -> vec3<f32> {
    let distance = length(dir - at) / radius;
    if (distance > 1.5) {
        return vec3<f32>(0.0);
    }
    let p = dir * (1.6 / radius) + seed;
    let warp = vec3<f32>(fbm(p), fbm(p + 5.2), fbm(p + 9.7)) - 0.5;
    let cloud = fbm(p * 1.4 + warp * 2.6);
    let body = smoothstep(1.0, 0.0, distance + (0.5 - cloud) * 1.7);
    let ridge = 1.0 - abs(2.0 * fbm(p * 2.6 + warp * 4.0) - 1.0);
    let filaments = pow(ridge, 3.0);
    let dust = smoothstep(0.48, 0.68, fbm(p * 2.1 - warp * 3.0 + 40.0));
    let gas = body * body * (0.4 + 0.65 * filaments) * (1.0 - 0.75 * dust);
    let color = mix(rim, heart, clamp(body * 0.7 + filaments * 0.4 - 0.2, 0.0, 1.0));
    return color * gas * smoothstep(1.5, 1.0, distance);
}

fn galaxy(dir: vec3<f32>, at: vec3<f32>, radius: f32) -> vec3<f32> {
    if (length(dir - at) > radius * 1.2) {
        return vec3<f32>(0.0);
    }
    let t1 = normalize(cross(vec3<f32>(0.35, 1.0, 0.1), at));
    let t2 = cross(at, t1);
    let flat_uv = vec2<f32>(dot(dir, t1), dot(dir, t2)) / radius;
    let uv = vec2<f32>(flat_uv.x, flat_uv.y / 0.48);
    let r = length(uv) + 0.0001;
    let clumps = fbm(vec3<f32>(uv * 7.0, 3.0));
    let phase = 2.0 * atan2(uv.y, uv.x) - 5.2 * log(r) + (clumps - 0.5) * 1.6;
    let arm = pow(0.5 + 0.5 * cos(phase), 2.0);
    let lane = pow(0.5 + 0.5 * cos(phase + 1.3), 6.0) * smoothstep(0.08, 0.25, r);
    let disc = exp(-3.4 * r) * smoothstep(1.0, 0.55, r);
    let bulge = exp(-dot(flat_uv, flat_uv) * 130.0) + 0.45 * exp(-length(flat_uv) * 13.0);
    let tint = mix(vec3<f32>(1.0, 0.82, 0.60), vec3<f32>(0.50, 0.68, 1.0), smoothstep(0.08, 0.5, r));
    let knots = smoothstep(0.62, 0.8, clumps) * arm * vec3<f32>(1.0, 0.45, 0.65);
    let stars = tint * (0.16 + 1.25 * arm * (0.45 + clumps)) + knots * 0.6;
    return stars * disc * (1.0 - 0.6 * lane) * 0.85 + vec3<f32>(1.0, 0.86, 0.66) * bulge * 0.75;
}

fn cluster(dir: vec3<f32>, at: vec3<f32>, radius: f32, pixel: f32) -> vec3<f32> {
    let distance = length(dir - at) / radius;
    if (distance > 1.3) {
        return vec3<f32>(0.0);
    }
    let t1 = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), at));
    let t2 = cross(at, t1);
    let uv = vec2<f32>(dot(dir, t1), dot(dir, t2)) / radius;
    let size = max(pixel / radius, 0.008);
    var light = vec3<f32>(0.55, 0.62, 0.8) * 0.16 * exp(-distance * distance * 7.0);
    for (var i = 0; i < 56; i++) {
        let seed = vec3<f32>(f32(i) * 3.7, 11.0, 5.0);
        let angle = 6.2831853 * hash(seed);
        let spread = pow(hash(seed + 19.0), 1.6) * 0.95;
        let offset = uv - spread * vec2<f32>(cos(angle), sin(angle));
        let shade = hash(seed + 47.0);
        let color = mix(vec3<f32>(1.0, 0.80, 0.60), vec3<f32>(0.70, 0.84, 1.0), shade);
        light += color * (0.25 + 0.6 * shade * shade) * exp(-dot(offset, offset) / (size * size));
    }
    return light;
}

@fragment
fn bake_gas(in: VertexOut) -> @location(0) vec4<f32> {
    let dir = normalize(in.ray);

    // A faint galactic band with dust, so the bright objects do not float in a void.
    let latitude = dot(dir, vec3<f32>(0.4319, 0.8315, -0.3492));
    let haze = fbm(dir * 5.0 + 60.0);
    let band = exp(-latitude * latitude * 16.0) * smoothstep(0.30, 0.75, haze);
    var color = vec3<f32>(0.10, 0.11, 0.17) * band;

    color += nebula(dir, normalize(vec3<f32>(-0.65, 0.45, 0.61)), 0.42, 3.0,
        vec3<f32>(0.42, 0.10, 0.34), vec3<f32>(0.95, 0.42, 0.46)) * 0.62;
    color += nebula(dir, normalize(vec3<f32>(-0.50, -0.40, 0.77)), 0.34, 21.0,
        vec3<f32>(0.06, 0.24, 0.42), vec3<f32>(0.32, 0.78, 0.72)) * 0.55;
    color += nebula(dir, normalize(vec3<f32>(0.55, -0.20, -0.81)), 0.50, 47.0,
        vec3<f32>(0.14, 0.12, 0.42), vec3<f32>(0.66, 0.46, 0.85)) * 0.55;
    return vec4<f32>(color, 1.0);
}

@fragment
fn fragment(in: VertexOut) -> @location(0) vec4<f32> {
    let dir = normalize(in.ray);
    let pixel = length(fwidth(dir)) * 0.6;
    var color = textureSample(gas_map, gas_sampler, dir).rgb;
    color += galaxy(dir, normalize(vec3<f32>(0.42, 0.38, 0.82)), 0.26);
    color += cluster(dir, normalize(vec3<f32>(-0.35, -0.68, 0.64)), 0.10, pixel);

    // Half a step of noise hides banding in the dark 8-bit gradients.
    let dither = (hash(vec3<f32>(in.position.xy, 1.0)) - 0.5) / 255.0;
    return vec4<f32>(1.0 - exp(-color * 1.15) + dither, 1.0);
}
