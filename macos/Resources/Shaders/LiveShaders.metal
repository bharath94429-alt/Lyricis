#include <metal_stdlib>
using namespace metal;

struct LiveUniforms {
    float2 resolution;
    float time;
    float speed;
    float reaction;
    float bass;
    float mid;
    float treble;
    float beatStrength;
    int sceneKind;
    int glowStyle;
    int glowMotion;
    int syncToMusic;
    int glowMultiColor;
    float glowThickness;
    float glowBrightness;
    float glowSoftReach;
    float glowInset;
    float glowCornerRadius;
    float glowCoreSharpness;
    float glowMasterAlpha;
    float notchWidth;
    float notchHeight;
    float4 primaryColor;
    float4 secondaryColor;
    float4 accentColor;
    float4 quaternaryColor;
};

struct VertexOut {
    float4 position [[position]];
    float2 uv;
};

vertex VertexOut needle_fullscreen_vertex(uint vid [[vertex_id]]) {
    float2 pos[4] = {
        float2(-1.0, -1.0),
        float2( 1.0, -1.0),
        float2(-1.0,  1.0),
        float2( 1.0,  1.0)
    };
    float2 uvs[4] = {
        float2(0.0, 0.0),
        float2(1.0, 0.0),
        float2(0.0, 1.0),
        float2(1.0, 1.0)
    };
    VertexOut out;
    out.position = float4(pos[vid], 0.0, 1.0);
    out.uv = uvs[vid];
    return out;
}

static float hash21(float2 p) {
    p = fract(p * float2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

static float noise2d(float2 p) {
    float2 i = floor(p);
    float2 f = fract(p);
    float2 u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash21(i + float2(0.0, 0.0)), hash21(i + float2(1.0, 0.0)), u.x),
        mix(hash21(i + float2(0.0, 1.0)), hash21(i + float2(1.0, 1.0)), u.x),
        u.y
    );
}

static float fbm(float2 p) {
    float v = 0.0;
    float a = 0.5;
    float2 shift = float2(100.0);
    for (int i = 0; i < 4; ++i) {
        v += a * noise2d(p);
        p = p * 2.02 + shift;
        a *= 0.5;
    }
    return v;
}

static float sdRoundBox(float2 p, float2 b, float r) {
    float2 q = abs(p) - b + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

static float3 hsv2rgb(float3 c) {
    float4 K = float4(1.0, 2.0 / 3.0, 1.0 / 3.0, 3.0);
    float3 p = abs(fract(c.xxx + K.xyz) * 6.0 - K.www);
    return c.z * mix(K.xxx, clamp(p - K.xxx, 0.0, 1.0), c.y);
}

fragment float4 needle_live_scene_fragment(VertexOut in [[stage_in]], constant LiveUniforms &u [[buffer(0)]]) {
    float aspect = max(u.resolution.x / max(u.resolution.y, 1.0), 0.1);
    float2 uv = in.uv;
    float2 p = (uv - 0.5) * float2(aspect, 1.0);
    float syncBoost = (u.syncToMusic != 0) ? (1.0 + u.beatStrength * 0.22 * u.reaction) : 1.0;
    float t = u.time * max(u.speed, 0.2) * syncBoost;
    float energy = (u.syncToMusic != 0) ? clamp((u.bass * 0.6 + u.mid * 0.4) * u.reaction, 0.0, 1.5) : 0.30;

    float3 c1 = u.primaryColor.rgb;
    float3 c2 = u.secondaryColor.rgb;
    float3 c3 = u.accentColor.rgb;
    float3 c4 = u.quaternaryColor.rgb;
    float3 col = float3(0.04, 0.05, 0.08);

    if (u.sceneKind == 0) {
        float curtain = fbm(float2(p.x * 2.2 + t * 0.12, p.y * 1.1 - t * 0.08));
        float wave = exp(-abs(p.y * 2.3 - sin(p.x * 2.5 + t * 0.4) * 0.35 - (curtain - 0.5) * 0.8) * 3.5);
        col = mix(float3(0.03, 0.04, 0.08), c1, wave * (0.75 + energy * 0.35));
        col += c3 * pow(curtain, 2.0) * 0.40 + c4 * (1.0 - wave) * curtain * 0.24;
    } else if (u.sceneKind == 1 || u.sceneKind == 2) {
        float q = fbm(p * 1.8 + float2(t * 0.15, -t * 0.1));
        float r = fbm(p * 2.1 + q + float2(-t * 0.12, t * 0.18));
        float band = 0.5 + 0.5 * sin((p.x + p.y * 0.8 + r * 2.4) * 3.5 + t * 0.5);
        col = mix(c1 * 0.35, c2, band);
        col = mix(col, c3, smoothstep(0.55, 0.95, r) * (0.5 + energy * 0.3));
    } else if (u.sceneKind == 4) {
        float ang = atan2(p.y, p.x);
        float rad = length(p);
        float seg = abs(fmod(ang * 6.0 / 3.14159265, 2.0) - 1.0);
        float2 kp = float2(cos(seg * 1.57), sin(seg * 1.57)) * rad;
        float pat = fbm(kp * 4.0 - t * 0.25);
        col = mix(c1, c2, pat) + c3 * smoothstep(0.65, 0.9, pat) * (0.6 + energy * 0.4);
    } else if (u.sceneKind == 8 || u.sceneKind == 9) {
        float mist = fbm(p * 2.5 + float2(0.0, t * 0.06));
        col = mix(float3(0.05, 0.07, 0.12), c1 * 0.55, mist);
        float drift = (u.sceneKind == 9) ? 0.35 : 1.4;
        for (int layer = 0; layer < 3; ++layer) {
            float scale = 8.0 + float(layer) * 5.0;
            float2 gp = uv * float2(aspect * scale, scale) + float2(sin(t * 0.3 + float(layer)) * 0.4, t * drift * (1.0 + float(layer) * 0.35));
            float2 id = floor(gp);
            float2 f = fract(gp) - 0.5;
            float rnd = hash21(id + float(layer) * 19.0);
            float radius = (u.sceneKind == 9) ? 0.18 : 0.08;
            float drop = smoothstep(radius, 0.0, length(f * float2(1.0, u.sceneKind == 8 ? 0.28 : 1.0)));
            col += c3 * drop * step(0.72, rnd) * 0.55;
        }
    } else {
        float n1 = fbm(p * 2.0 + float2(t * 0.1, t * 0.07));
        float n2 = fbm(p * 3.2 - float2(t * 0.08, -t * 0.11) + n1);
        col = mix(c1 * 0.45, c2 * 0.85, n1);
        col = mix(col, c4, smoothstep(0.4, 0.88, n2) * (0.55 + energy * 0.35));
    }

    float vig = 1.0 - smoothstep(0.35, 1.05, length(p * float2(0.75, 1.0)));
    col *= mix(0.68, 1.0, vig);
    return float4(clamp(col, 0.0, 1.0), 1.0);
}

fragment float4 needle_glow_rim_fragment(VertexOut in [[stage_in]], constant LiveUniforms &u [[buffer(0)]]) {
    if (u.glowMasterAlpha <= 0.002) {
        return float4(0.0);
    }

    float2 uv = in.uv;
    float2 px = uv * u.resolution;
    float2 center = u.resolution * 0.5;
    float2 p = px - center;

    float inset = max(u.glowInset, 0.0);
    float2 halfBox = max(center - float2(inset), float2(40.0));
    float cornerR = clamp(u.glowCornerRadius, 2.0, min(halfBox.x, halfBox.y));
    float dOuter = sdRoundBox(p, halfBox, cornerR);

    float signedDist = dOuter;
    if (u.notchWidth > 20.0 && u.notchHeight > 10.0) {
        // Trim AppKit safe-area/auxiliary padding (~5pt sides, ~2.5pt vertical) so rim hugs the physical notch glass flush.
        float halfScreenH = u.resolution.y * 0.5;
        float notchH = clamp(u.notchHeight - 2.5, 10.0, halfScreenH * 0.45);
        float notchHalfW = max(u.notchWidth * 0.5 - 5.5, 10.0);
        float topOverhang = 12.0;
        float notchHalfH = (notchH + topOverhang) * 0.5;
        float2 notchCenter = float2(0.0, halfScreenH + topOverhang * 0.5 - notchH * 0.5);
        float dNotch = sdRoundBox(p - notchCenter, float2(notchHalfW, notchHalfH), min(8.5, notchHalfW * 0.35));
        float k = 5.5;
        float h = clamp(0.5 - 0.5 * (dOuter + dNotch) / k, 0.0, 1.0);
        signedDist = mix(dOuter, -dNotch, h) + k * h * (1.0 - h);
    }

    float distRing = abs(signedDist);
    float inwardMask = smoothstep(-2.0, 2.0, -signedDist) + exp(-distRing / 5.0);

    float t = u.time * max(u.speed, 0.2);
    float isSynced = (u.syncToMusic != 0 && u.glowMotion == 6) ? 1.0 : ((u.syncToMusic != 0) ? 0.55 : 0.0);
    float reactiveEnergy = clamp((u.bass * 0.60 + u.mid * 0.28 + u.treble * 0.12) * u.reaction * isSynced, 0.0, 1.4);

    float heartbeat = (u.glowMotion == 5)
        ? pow(0.5 + 0.5 * sin(t * 2.4), 4.0) * 0.35 + u.beatStrength * 0.45 * isSynced
        : u.beatStrength * isSynced;

    float pulse = 1.0 + heartbeat * 0.55;
    float thickness = max(u.glowThickness, 6.0) * (1.0 + heartbeat * 0.28);
    float reachSpan = thickness * mix(1.2, 4.2, clamp(u.glowSoftReach, 0.15, 1.0));

    float coreWidth = max(2.2, thickness * (0.34 - u.glowCoreSharpness * 0.22));
    float core = exp(-pow(distRing / coreWidth, 2.0));
    float wideBloom = exp(-distRing / reachSpan);
    float softVeil = exp(-distRing / (reachSpan * 1.75)) * 0.42;

    float falloff = core * (0.45 + 0.70 * u.glowCoreSharpness) + wideBloom * 0.85 + softVeil;

    float2 centered = uv - 0.5;
    float ang = atan2(centered.y, centered.x);

    float phase;
    if (u.glowMotion == 1) {
        phase = ang;
    } else if (u.glowMotion == 2) {
        phase = ang - t * 1.15;
    } else if (u.glowMotion == 3) {
        phase = (uv.x + uv.y) * 3.14159 - t * 1.35;
    } else if (u.glowMotion == 4) {
        phase = t * 0.55 + ang * 0.5;
    } else if (u.glowMotion == 0) {
        phase = ang + sin(t * 0.35) * 0.7 - t * 0.26;
    } else {
        phase = ang * 0.8 + t * 0.55 + u.beatStrength * 0.8 * isSynced;
    }

    float3 col;
    if (u.glowMultiColor != 0) {
        // Rich 4-stop smooth perimeter blend (`primary -> secondary -> accent -> quaternary -> primary`)
        float u4 = fract(phase / 6.2831853) * 4.0;
        float f4 = smoothstep(0.0, 1.0, fract(u4));
        int segIdx = int(floor(u4)) & 3;
        float3 cA = (segIdx == 0) ? u.primaryColor.rgb : (segIdx == 1) ? u.secondaryColor.rgb : (segIdx == 2) ? u.accentColor.rgb : u.quaternaryColor.rgb;
        float3 cB = (segIdx == 0) ? u.secondaryColor.rgb : (segIdx == 1) ? u.accentColor.rgb : (segIdx == 2) ? u.quaternaryColor.rgb : u.primaryColor.rgb;
        col = mix(cA, cB, f4);
    } else {
        float blend = 0.5 + 0.5 * sin(phase);
        col = mix(u.primaryColor.rgb, u.secondaryColor.rgb, blend);
    }

    if (u.glowStyle == 1) {
        falloff = wideBloom * 0.95 + softVeil * 0.75 + core * 0.22;
    } else if (u.glowStyle == 2) {
        falloff = wideBloom * 1.05 + softVeil * 0.85 + core * 0.35;
    } else if (u.glowStyle == 3) {
        float seg = 0.58 + 0.42 * sin(ang * 28.0 + t * 2.2);
        falloff *= mix(0.65, 1.15, seg) * (0.85 + reactiveEnergy * 0.65);
    } else if (u.glowStyle == 4) {
        float corner = pow(clamp(length(centered) * 1.414, 0.0, 1.0), 1.75);
        falloff *= mix(0.45, 1.45, corner);
    } else if (u.glowStyle == 5) {
        float hue = fract(ang / 6.2831853 + t * 0.08);
        col = mix(col, hsv2rgb(float3(hue, 0.88, 1.0)), 0.78);
    } else if (u.glowStyle == 6) {
        falloff = (wideBloom * 0.9 + softVeil * 0.8 + core * 0.25) * (0.86 + 0.14 * sin(t * 0.85));
    }

    if (u.glowMotion == 2) {
        float orbitSpot = pow(0.5 + 0.5 * cos(ang - t * 1.25), 2.5);
        falloff *= mix(0.58, 1.38, orbitSpot);
    } else if (u.glowMotion == 4) {
        falloff *= (0.74 + 0.26 * sin(t * 1.15));
    }

    float baseLevel = (isSynced > 0.0) ? (0.48 + reactiveEnergy * 0.65) : 0.80;
    float alpha = clamp(falloff * inwardMask * u.glowBrightness * pulse * baseLevel * u.glowMasterAlpha, 0.0, 0.94);
    float3 finalRgb = mix(col, float3(1.0), core * 0.28 * u.glowCoreSharpness);
    return float4(finalRgb * alpha, alpha);
}
