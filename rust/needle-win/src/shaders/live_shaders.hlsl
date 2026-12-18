cbuffer LiveUniforms : register(b0) {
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
    float maxGlowDist;

    float4 primaryColor;
    float4 secondaryColor;
    float4 accentColor;
    float4 quaternaryColor;
};

struct VertexOut {
    float4 position : SV_Position;
    float2 uv : TEXCOORD0;
};

VertexOut vs_fullscreen(uint vid : SV_VertexID) {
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
    VertexOut o;
    o.position = float4(pos[vid], 0.0, 1.0);
    o.uv = uvs[vid];
    return o;
}

float hash21(float2 p) {
    p = frac(p * float2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return frac(p.x * p.y);
}

float noise2d(float2 p) {
    float2 i = floor(p);
    float2 f = frac(p);
    float2 u = f * f * (3.0 - 2.0 * f);
    return lerp(
        lerp(hash21(i + float2(0.0, 0.0)), hash21(i + float2(1.0, 0.0)), u.x),
        lerp(hash21(i + float2(0.0, 1.0)), hash21(i + float2(1.0, 1.0)), u.x),
        u.y
    );
}

float fbm(float2 p) {
    float v = 0.0;
    float a = 0.5;
    float2 shift = float2(100.0, 100.0);
    [unroll]
    for (int i = 0; i < 4; ++i) {
        v += a * noise2d(p);
        p = p * 2.02 + shift;
        a *= 0.5;
    }
    return v;
}

float sdRoundBox(float2 p, float2 b, float r) {
    float2 q = abs(p) - b + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

float3 hsv2rgb(float3 c) {
    float4 K = float4(1.0, 2.0 / 3.0, 1.0 / 3.0, 3.0);
    float3 p = abs(frac(c.xxx + K.xyz) * 6.0 - K.www);
    return c.z * lerp(K.xxx, clamp(p - K.xxx, 0.0, 1.0), c.y);
}

float4 ps_live_scene(VertexOut inp) : SV_Target {
    float aspect = max(resolution.x / max(resolution.y, 1.0), 0.1);
    float2 uv = inp.uv;
    float2 p = (uv - 0.5) * float2(aspect, 1.0);
    float syncBoost = (syncToMusic != 0) ? (1.0 + beatStrength * 0.22 * reaction) : 1.0;
    float t = time * max(speed, 0.2) * syncBoost;
    float energy = (syncToMusic != 0) ? clamp((bass * 0.6 + mid * 0.4) * reaction, 0.0, 1.5) : 0.30;

    float3 c1 = primaryColor.rgb;
    float3 c2 = secondaryColor.rgb;
    float3 c3 = accentColor.rgb;
    float3 c4 = quaternaryColor.rgb;
    float3 col = float3(0.04, 0.05, 0.08);

    if (sceneKind == 0) {
        float curtain = fbm(float2(p.x * 2.2 + t * 0.12, p.y * 1.1 - t * 0.08));
        float wave = exp(-abs(p.y * 2.3 - sin(p.x * 2.5 + t * 0.4) * 0.35 - (curtain - 0.5) * 0.8) * 3.5);
        col = lerp(float3(0.03, 0.04, 0.08), c1, wave * (0.75 + energy * 0.35));
        col += c3 * pow(curtain, 2.0) * 0.40 + c4 * (1.0 - wave) * curtain * 0.24;
    } else if (sceneKind == 1 || sceneKind == 2) {
        float q = fbm(p * 1.8 + float2(t * 0.15, -t * 0.1));
        float r = fbm(p * 2.1 + q + float2(-t * 0.12, t * 0.18));
        float band = 0.5 + 0.5 * sin((p.x + p.y * 0.8 + r * 2.4) * 3.5 + t * 0.5);
        col = lerp(c1 * 0.35, c2, band);
        col = lerp(col, c3, smoothstep(0.55, 0.95, r) * (0.5 + energy * 0.3));
    } else if (sceneKind == 4) {
        float ang = atan2(p.y, p.x);
        float rad = length(p);
        float seg = abs(fmod(abs(ang) * 6.0 / 3.14159265, 2.0) - 1.0);
        float2 kp = float2(cos(seg * 1.57), sin(seg * 1.57)) * rad;
        float pat = fbm(kp * 4.0 - t * 0.25);
        col = lerp(c1, c2, pat) + c3 * smoothstep(0.65, 0.9, pat) * (0.6 + energy * 0.4);
    } else if (sceneKind == 8 || sceneKind == 9) {
        float mist = fbm(p * 2.5 + float2(0.0, t * 0.06));
        col = lerp(float3(0.05, 0.07, 0.12), c1 * 0.55, mist);
        float drift = (sceneKind == 9) ? 0.35 : 1.4;
        [unroll]
        for (int layer = 0; layer < 3; ++layer) {
            float sc = 8.0 + float(layer) * 5.0;
            float2 gp = uv * float2(aspect * sc, sc) + float2(sin(t * 0.3 + float(layer)) * 0.4, t * drift * (1.0 + float(layer) * 0.35));
            float2 id = floor(gp);
            float2 f = frac(gp) - 0.5;
            float rnd = hash21(id + float(layer) * 19.0);
            float radius = (sceneKind == 9) ? 0.18 : 0.08;
            float drop = smoothstep(radius, 0.0, length(f * float2(1.0, sceneKind == 8 ? 0.28 : 1.0)));
            col += c3 * drop * step(0.72, rnd) * 0.55;
        }
    } else {
        float n1 = fbm(p * 2.0 + float2(t * 0.1, t * 0.07));
        float n2 = fbm(p * 3.2 - float2(t * 0.08, -t * 0.11) + n1);
        col = lerp(c1 * 0.45, c2 * 0.85, n1);
        col = lerp(col, c4, smoothstep(0.4, 0.88, n2) * (0.55 + energy * 0.35));
    }

    float vig = 1.0 - smoothstep(0.35, 1.05, length(p * float2(0.75, 1.0)));
    col *= lerp(0.68, 1.0, vig);
    return float4(clamp(col, 0.0, 1.0), 1.0);
}

float4 ps_glow_rim(VertexOut inp) : SV_Target {
    if (glowMasterAlpha <= 0.002) {
        return float4(0.0, 0.0, 0.0, 0.0);
    }

    float2 uv = inp.uv;
    float2 px = uv * resolution;
    float2 center = resolution * 0.5;
    float2 p = px - center;

    float inset = max(glowInset, 0.0);
    float2 halfBox = max(center - float2(inset, inset), float2(40.0, 40.0));
    float cornerR = clamp(glowCornerRadius, 2.0, min(halfBox.x, halfBox.y));
    float dOuter = sdRoundBox(p, halfBox, cornerR);

    float signedDist = dOuter;
    if (notchWidth > 20.0 && notchHeight > 10.0) {
        float halfScreenH = resolution.y * 0.5;
        float notchH = clamp(notchHeight - 2.5, 10.0, halfScreenH * 0.45);
        float notchHalfW = max(notchWidth * 0.5 - 5.5, 10.0);
        float topOverhang = 12.0;
        float notchHalfH = (notchH + topOverhang) * 0.5;
        float2 notchCenter = float2(0.0, halfScreenH + topOverhang * 0.5 - notchH * 0.5);
        float dNotch = sdRoundBox(p - notchCenter, float2(notchHalfW, notchHalfH), min(8.5, notchHalfW * 0.35));
        float k = 5.5;
        float h = clamp(0.5 - 0.5 * (dOuter + dNotch) / k, 0.0, 1.0);
        signedDist = lerp(dOuter, -dNotch, h) + k * h * (1.0 - h);
    }

    float distRing = max(-signedDist, 0.0);
    float inwardMask = smoothstep(-2.0, 2.0, -signedDist) + exp(-distRing / 5.0);

    float t = time * max(speed, 0.2);
    float isSynced = (syncToMusic != 0 && glowMotion == 6) ? 1.0 : ((syncToMusic != 0) ? 0.55 : 0.0);
    float reactiveEnergy = clamp((bass * 0.60 + mid * 0.28 + treble * 0.12) * reaction * isSynced, 0.0, 1.4);

    float heartbeat = (glowMotion == 5)
        ? pow(0.5 + 0.5 * sin(t * 2.4), 4.0) * 0.35 + beatStrength * 0.45 * isSynced
        : beatStrength * isSynced;

    float pulse = 1.0 + heartbeat * 0.55;
    float thickness = max(glowThickness, 6.0) * (1.0 + heartbeat * 0.28);
    float reachSpan = thickness * lerp(1.2, 4.2, clamp(glowSoftReach, 0.15, 1.0));

    float coreWidth = max(2.2, thickness * (0.34 - glowCoreSharpness * 0.22));
    float core = exp(-pow(distRing / coreWidth, 2.0));
    float wideBloom = exp(-distRing / reachSpan);
    float softVeil = exp(-distRing / (reachSpan * 1.75)) * 0.42;

    float falloff = core * (0.45 + 0.70 * glowCoreSharpness) + wideBloom * 0.85 + softVeil;

    float2 centered = uv - 0.5;
    float ang = atan2(centered.y, centered.x);

    float phase;
    if (glowMotion == 1) {
        phase = ang;
    } else if (glowMotion == 2) {
        phase = ang - t * 1.15;
    } else if (glowMotion == 3) {
        phase = (uv.x + uv.y) * 3.14159 - t * 1.35;
    } else if (glowMotion == 4) {
        phase = t * 0.55 + ang * 0.5;
    } else if (glowMotion == 0) {
        phase = ang + sin(t * 0.35) * 0.7 - t * 0.26;
    } else {
        phase = ang * 0.8 + t * 0.55 + beatStrength * 0.8 * isSynced;
    }

    float3 col;
    if (glowMultiColor != 0) {
        float u4 = frac(phase / 6.2831853) * 4.0;
        float f4 = smoothstep(0.0, 1.0, frac(u4));
        int segIdx = int(floor(u4)) & 3;
        float3 cA = (segIdx == 0) ? primaryColor.rgb : (segIdx == 1) ? secondaryColor.rgb : (segIdx == 2) ? accentColor.rgb : quaternaryColor.rgb;
        float3 cB = (segIdx == 0) ? secondaryColor.rgb : (segIdx == 1) ? accentColor.rgb : (segIdx == 2) ? quaternaryColor.rgb : primaryColor.rgb;
        col = lerp(cA, cB, f4);
    } else {
        float blend = 0.5 + 0.5 * sin(phase);
        col = lerp(primaryColor.rgb, secondaryColor.rgb, blend);
    }

    if (glowStyle == 1) {
        falloff = wideBloom * 0.95 + softVeil * 0.75 + core * 0.22;
    } else if (glowStyle == 2) {
        falloff = wideBloom * 1.05 + softVeil * 0.85 + core * 0.35;
    } else if (glowStyle == 3) {
        float seg = 0.58 + 0.42 * sin(ang * 28.0 + t * 2.2);
        falloff *= lerp(0.65, 1.15, seg) * (0.85 + reactiveEnergy * 0.65);
    } else if (glowStyle == 4) {
        float corner = pow(clamp(length(centered) * 1.414, 0.0, 1.0), 1.75);
        falloff *= lerp(0.45, 1.45, corner);
    } else if (glowStyle == 5) {
        float hue = frac(ang / 6.2831853 + t * 0.08);
        col = lerp(col, hsv2rgb(float3(hue, 0.88, 1.0)), 0.78);
    } else if (glowStyle == 6) {
        falloff = (wideBloom * 0.9 + softVeil * 0.8 + core * 0.25) * (0.86 + 0.14 * sin(t * 0.85));
    }

    if (glowMotion == 2) {
        float orbitSpot = pow(0.5 + 0.5 * cos(ang - t * 1.25), 2.5);
        falloff *= lerp(0.58, 1.38, orbitSpot);
    } else if (glowMotion == 4) {
        falloff *= (0.74 + 0.26 * sin(t * 1.15));
    }

    if (maxGlowDist > 1.0) {
        float edgeDist = min(min(px.x, resolution.x - px.x), min(px.y, (resolution.y - px.y) * 0.72));
        falloff *= smoothstep(maxGlowDist, maxGlowDist * 0.42, edgeDist);
    }

    float baseLevel = (isSynced > 0.0) ? (0.48 + reactiveEnergy * 0.65) : 0.80;
    float alpha = clamp(falloff * inwardMask * glowBrightness * pulse * baseLevel * glowMasterAlpha, 0.0, 0.94);
    float3 finalRgb = lerp(col, float3(1.0, 1.0, 1.0), core * 0.28 * glowCoreSharpness);
    return float4(finalRgb * alpha, alpha);
}

// Apple macOS HUD frosted vibrancy tint matching SettingsWindowView.swift
// Uses edge-to-edge fill so DWM DWMWCP_ROUND handles rounded window clipping + shadow without corner artifacts.
float4 ps_panel_glass(VertexOut input) : SV_TARGET {
    float2 uv = float2(input.uv.x, 1.0 - input.uv.y);
    float2 res = max(resolution, float2(1.0, 1.0));
    float2 px = uv * res;
    float t = time * 0.25;

    float sidebarW = max(glowThickness, 210.0);

    float3 c1 = primaryColor.rgb;
    float3 c2 = secondaryColor.rgb;

    // Exact macOS SettingsWindowView gradient: (0.14, 0.10, 0.16)@0.66 -> (0.08, 0.07, 0.10)@0.78
    float gradT = clamp(uv.x * 0.45 + uv.y * 0.55, 0.0, 1.0);
    float3 base = lerp(float3(0.14, 0.10, 0.16), float3(0.08, 0.07, 0.10), gradT);
    float baseAlpha = lerp(0.68, 0.78, gradT);

    // Subtle top-trailing accent RadialGradient(opacity: 0.20) matching SettingsWindowView.swift
    float aspect = res.x / res.y;
    float2 glowCenter = float2(0.84 + 0.03 * sin(t), 0.14 + 0.02 * cos(t * 0.8));
    float2 dTopRight = (uv - glowCenter) * float2(aspect, 1.0);
    float radMask = exp(-dot(dTopRight, dTopRight) * 2.1);

    float2 glowWarm = float2(0.55 + 0.03 * cos(t * 0.7), 0.70);
    float2 dWarm = (uv - glowWarm) * float2(aspect, 1.0);
    float warmMask = exp(-dot(dWarm, dWarm) * 2.6);

    float3 col = base + c1 * (radMask * 0.21) + c2 * (warmMask * 0.10);

    // Darker left sidebar pane matching Color.black.opacity(0.22)
    float sidebarMask = 1.0 - smoothstep(sidebarW - 0.75, sidebarW + 0.75, px.x);
    col = lerp(col, col * 0.68, sidebarMask);
    float alpha = lerp(baseAlpha, clamp(baseAlpha + 0.08, 0.0, 0.88), sidebarMask);

    // Crisp 1px vertical sidebar divider matching Divider().overlay(Color.white.opacity(0.08))
    float divLine = 1.0 - smoothstep(0.0, 1.0, abs(px.x - sidebarW));
    col += float3(1.0, 1.0, 1.0) * (divLine * 0.075);

    // Subtle fine glass dither to prevent gradient banding
    float grain = (hash21(px) - 0.5) * 0.006;
    col = clamp(col + grain, 0.0, 1.0);

    return float4(col * alpha, alpha);
}
