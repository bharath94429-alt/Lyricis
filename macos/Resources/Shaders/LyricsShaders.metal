#include <metal_stdlib>
using namespace metal;

struct LyricsUniforms {
    float2 resolution;
    float time;
    float progress;
    float bass;
    float beatStrength;
    float particleDensity;
    float scatterAmount;
    float rushFactor;
    float starStreaks;
    float warpTravel;
    float starFlowSpeed;
    float4 primaryColor;
    float4 secondaryColor;
    float4 accentColor;
    float4 quaternaryColor;
};

struct LyricsVertexOut {
    float4 position [[position]];
    float2 uv;
};

static float lhash21(float2 p) {
    p = fract(p * float2(234.34, 435.345));
    p += dot(p, p + 34.23);
    return fract(p.x * p.y);
}

vertex LyricsVertexOut needle_lyrics_vertex(uint vid [[vertex_id]]) {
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
    LyricsVertexOut out;
    out.position = float4(pos[vid], 0.0, 1.0);
    out.uv = uvs[vid];
    return out;
}

fragment float4 needle_lyrics_backdrop_fragment(
    LyricsVertexOut in [[stage_in]],
    constant LyricsUniforms &u [[buffer(0)]]
) {
    float aspect = max(u.resolution.x / max(u.resolution.y, 1.0), 0.25);
    float2 uv = in.uv;
    float t = u.time * 0.24;

    // Lush 4-stop shifting emotional Aura glow
    float2 orb1 = float2(0.26 + 0.18 * cos(t), 0.34 + 0.18 * sin(t * 1.15));
    float2 orb2 = float2(0.74 + 0.16 * sin(t * 0.85), 0.64 + 0.17 * cos(t * 0.95));
    float2 orb3 = float2(0.50 + 0.22 * sin(t * 0.55 + 1.4), 0.48 + 0.15 * cos(t * 0.65));
    float2 orb4 = float2(0.35 + 0.20 * sin(t * 0.42 + 2.8), 0.72 + 0.14 * cos(t * 0.52));

    float d1 = exp(-length((uv - orb1) * float2(aspect, 1.0)) * 2.0);
    float d2 = exp(-length((uv - orb2) * float2(aspect, 1.0)) * 2.1);
    float d3 = exp(-length((uv - orb3) * float2(aspect, 1.0)) * 2.45);
    float d4 = exp(-length((uv - orb4) * float2(aspect, 1.0)) * 2.65);

    float3 base = mix(float3(0.04, 0.03, 0.05), u.primaryColor.rgb * 0.15, 0.6);
    float3 col = base
        + u.primaryColor.rgb * d1 * 0.54
        + u.secondaryColor.rgb * d2 * 0.46
        + u.accentColor.rgb * d3 * 0.34
        + u.quaternaryColor.rgb * d4 * 0.28;

    float2 centered = (uv - 0.5) * float2(aspect, 1.0);
    float rad = length(centered);
    float ang = atan2(centered.y, centered.x);

    // Smooth continuously flowing stars across the screen (speed controlled by `u.starFlowSpeed`),
    // plus extra subtle warp tail stretch during lyric camera transitions.
    float rush = clamp(u.rushFactor, 0.0, 1.0);
    float streakScale = clamp(u.starStreaks, 0.0, 1.5);
    float flowSpeed = clamp(u.starFlowSpeed, 0.0, 3.0);
    float density = clamp(u.particleDensity, 0.0, 1.0);

    if ((density > 0.05 || streakScale > 0.05) && u.resolution.y > 40.0) {
        float travel = u.warpTravel;
        float3 sCol = mix(float3(1.0, 0.97, 0.89), u.quaternaryColor.rgb, 0.24);
        float flowNorm = clamp(flowSpeed * 0.45, 0.0, 1.2);
        float streakLen = streakScale * (0.045 * flowNorm + 0.36 * rush);

        for (int layer = 0; layer < 3; ++layer) {
            float lPhase = fract(float(layer) / 3.0 + travel * 0.34);
            float zoom = mix(1.52, 0.42, lPhase);
            float alphaEnv = smoothstep(0.0, 0.22, lPhase) * (1.0 - smoothstep(0.72, 1.0, lPhase));
            if (alphaEnv <= 0.01) { continue; }

            float cellFreq = 20.0 + float(layer) * 4.5;
            float2 layerOff = float2(float(layer) * 37.3 + 11.7, float(layer) * 23.9 + 5.1);
            float2 gp = centered * cellFreq * zoom + layerOff;
            float2 cell = floor(gp);
            float2 f = fract(gp) - 0.5;
            float rnd = lhash21(cell + layerOff);

            if (rnd > 0.930) {
                float2 jitter = (float2(lhash21(cell + 17.3), lhash21(cell + 53.9)) - 0.5) * 0.68;
                float2 starCentered = ((cell + 0.5 + jitter) - layerOff) / (cellFreq * zoom);
                float cLen = length(starCentered);
                float2 dir = cLen > 0.02 ? (starCentered / cLen) : float2(0.0, 1.0);
                float2 perpDir = float2(-dir.y, dir.x);

                float2 delta = f - jitter;
                float along = dot(delta, dir);
                float perp = dot(delta, perpDir);
                float tail = streakLen * (0.55 + 0.65 * fract(rnd * 97.3)) * (0.40 + cLen * 1.15);
                float alongErr = along - clamp(along, -tail, 0.0);

                float d2 = alongErr * alongErr + perp * perp * (1.1 + max(rush, flowNorm * 0.35) * 3.4);
                float star = exp(-d2 * 300.0) * alphaEnv;
                float sizeBoost = 0.64 + 0.42 * fract(rnd * 41.1);
                float centerSafe = mix(1.0, smoothstep(0.09, 0.34, rad), max(rush, flowNorm * 0.25) * 0.72);
                float moveBoost = (0.52 + 0.48 * max(rush, flowNorm * 0.45)) * centerSafe;
                col += sCol * star * sizeBoost * moveBoost;
            }
        }
    }

    return float4(clamp(col, 0.0, 1.0), 0.96);
}

// MARK: - 3D Fly-Through Word & Bokeh Renderer (Directional Shutter Motion Blur + Emoji Preservation)

struct FlyWordUniforms {
    float2 center;
    float2 halfSize;
    float2 glyphHalfSize;
    float2 viewport;
    float4 uvBounds;
    float2 velScreen;
    float2 _pad0;
    float4 heroColor;
    float4 mutedColor;
    float4 bloomColor;
    float angleRad;
    float blurRadius;
    float velScale;
    float alpha;
    float heroMix;
    float glowHalo;
    float isBokeh;
    float texPerPt;
    float sweepProgress;
    float sweepIntensity;
    float _padSweep0;
    float _padSweep1;
};

struct FlyWordVertexOut {
    float4 position [[position]];
    float2 uv;
    float2 localPos;
};

static float fly_ign_noise(float2 p) {
    return fract(52.9829189 * fract(dot(p, float2(0.06711056, 0.00583715))));
}

vertex FlyWordVertexOut needle_fly_word_vertex(
    uint vid [[vertex_id]],
    constant FlyWordUniforms &u [[buffer(0)]]
) {
    float2 corner = float2(float(vid & 1u), float((vid >> 1u) & 1u));
    float2 local = (corner * 2.0 - 1.0) * u.halfSize;
    float ca = cos(u.angleRad);
    float sa = sin(u.angleRad);
    float2 p = u.center + float2(ca * local.x - sa * local.y, sa * local.x + ca * local.y);

    FlyWordVertexOut out;
    out.position = float4(
        p.x / max(u.viewport.x, 1.0) * 2.0 - 1.0,
        1.0 - p.y / max(u.viewport.y, 1.0) * 2.0,
        0.0,
        1.0
    );
    out.uv = mix(u.uvBounds.xy, u.uvBounds.zw, corner);
    out.localPos = local;
    return out;
}

fragment float4 needle_fly_word_fragment(
    FlyWordVertexOut in [[stage_in]],
    constant FlyWordUniforms &u [[buffer(0)]],
    texture2d<float> glyphTex [[texture(0)]],
    sampler linearSamp [[sampler(0)]]
) {
    // Glowing 3D bokeh dust particle orb path
    if (u.isBokeh > 0.5) {
        float2 q = (in.uv - 0.5) * 2.0;
        float r2 = dot(q, q);
        float light = exp(-r2 * 4.2) * saturate(1.0 - r2);
        float grain = (fly_ign_noise(in.position.xy) - 0.5) * (1.5 / 255.0);
        float a = saturate(light * u.alpha + grain * smoothstep(0.0, 0.05, light));
        return float4(u.bloomColor.rgb * a, a);
    }

    float ca = cos(u.angleRad);
    float sa = sin(u.angleRad);
    // Transform screen-space shutter velocity vector into rotated local quad points
    float2 velLocal = float2(
        ca * u.velScreen.x + sa * u.velScreen.y,
        -sa * u.velScreen.x + ca * u.velScreen.y
    );

    float2 gHalf = max(u.glyphHalfSize, float2(1.0, 1.0));
    float travel = length(velLocal) + abs(u.velScale) * length(gHalf) * 0.55;
    float defocus = max(u.blurRadius, 0.0);
    float totalMotion = travel + defocus;

    float2 insideSharp = step(float2(0.0), in.uv) * step(in.uv, float2(1.0));
    float4 sharpSample = glyphTex.sample(linearSamp, in.uv, level(0.0)) * (insideSharp.x * insideSharp.y);
    float4 accum = sharpSample;

    if (totalMotion >= 0.14) {
        int taps = (int)clamp(ceil(travel * 1.15 + defocus * 1.85), 8.0, 28.0);
        float noise = fly_ign_noise(in.position.xy);
        float mipLvl = log2(max(u.texPerPt * max(defocus * 0.36 + travel * 0.09, 1.0), 1.0));
        float4 blurAccum = float4(0.0);
        float wSum = 0.0;

        for (int k = 0; k < taps; ++k) {
            // Symmetric forward+trailing optical shutter sweep (`-0.16..+1.0`) for buttery cinema trails
            float frac = (float(k) + noise) / float(taps);
            float s = mix(-0.16, 1.0, frac);
            float scaleDen = clamp(1.0 + s * u.velScale, 0.30, 3.4);
            float2 q = (in.localPos - s * velLocal) / scaleDen;
            if (defocus > 0.18 || travel > 1.5) {
                float turn = float(k) * 2.39996323 + noise * 6.2831853;
                float ring = sqrt((float(k) + 0.5) / float(taps));
                float feather = defocus * 1.45 + min(travel * 0.045, 2.5);
                q += float2(cos(turn), sin(turn)) * feather * ring;
            }
            float2 at = (q / gHalf) * 0.5 + 0.5;
            float2 inside = step(float2(0.0), at) * step(at, float2(1.0));
            float w = exp(-1.35 * pow(max(abs(s), 0.0), 1.5)) * (0.72 + 0.28 * cos(s * 2.4));
            blurAccum += glyphTex.sample(linearSamp, at, level(mipLvl)) * (w * inside.x * inside.y);
            wSum += w;
        }
        blurAccum /= max(wSum, 1e-4);
        float blendAmt = smoothstep(0.14, 0.90, totalMotion);
        accum = mix(sharpSample, blurAccum, blendAmt);
    }

    float baseA = saturate(accum.a);
    float3 unpre = accum.rgb / max(accum.a, 0.004);
    float cMax = max(unpre.r, max(unpre.g, unpre.b));
    float cMin = min(unpre.r, min(unpre.g, unpre.b));
    float isEmoji = smoothstep(0.06, 0.18, cMax - cMin);

    float3 ink = mix(u.mutedColor.rgb, u.heroColor.rgb, saturate(u.heroMix));
    float3 bodyRgb = mix(ink, unpre, isEmoji);

    // Diagonal sweeplight wipe mapped to word bounding coordinates (`0..1`) & vocal hold progress
    float2 wordUv = saturate((in.localPos / gHalf) * 0.5 + 0.5);
    float sweepPos = mix(-0.24, 1.24, saturate(u.sweepProgress));
    float sweepCoord = wordUv.x * 0.86 + (1.0 - wordUv.y) * 0.14;
    float sweepDist = sweepCoord - sweepPos;
    float sweepCrest = exp(-(sweepDist * sweepDist) / 0.022) * saturate(u.heroMix) * saturate(u.sweepIntensity);
    float sweepTrail = smoothstep(sweepPos + 0.08, sweepPos - 0.14, sweepCoord) * 0.22 * saturate(u.heroMix) * saturate(u.sweepIntensity);
    float3 sweepWhite = mix(u.bloomColor.rgb, float3(1.0, 0.99, 0.96), 0.72);
    bodyRgb += sweepWhite * ((sweepCrest * 0.95 + sweepTrail * 0.35) * (1.0 - isEmoji * 0.75));

    // Multi-ring luminous glyph halo bloom boosted along the active sweeplight crest
    float haloA = 0.0;
    float haloMix = pow(saturate(u.heroMix), 0.72);
    if (haloMix > 0.03 && u.glowHalo > 0.04) {
        float gMip = clamp(2.8 + u.glowHalo * 1.15, 2.0, 4.8);
        float2 spread = (1.0 / gHalf) * (3.0 + 5.8 * u.glowHalo);
        float2 diag = spread * 0.72;
        float h = glyphTex.sample(linearSamp, in.uv, level(gMip)).a * 0.32
                + glyphTex.sample(linearSamp, in.uv + float2(spread.x, 0.0), level(gMip)).a * 0.12
                + glyphTex.sample(linearSamp, in.uv - float2(spread.x, 0.0), level(gMip)).a * 0.12
                + glyphTex.sample(linearSamp, in.uv + float2(0.0, spread.y), level(gMip)).a * 0.12
                + glyphTex.sample(linearSamp, in.uv - float2(0.0, spread.y), level(gMip)).a * 0.12
                + glyphTex.sample(linearSamp, in.uv + diag, level(gMip)).a * 0.05
                + glyphTex.sample(linearSamp, in.uv - diag, level(gMip)).a * 0.05
                + glyphTex.sample(linearSamp, in.uv + float2(diag.x, -diag.y), level(gMip)).a * 0.05
                + glyphTex.sample(linearSamp, in.uv + float2(-diag.x, diag.y), level(gMip)).a * 0.05;
        haloA = saturate(h * (0.45 + 0.68 * u.glowHalo + sweepCrest * 0.75) * haloMix);
    }

    float3 glowTint = mix(u.bloomColor.rgb, u.heroColor.rgb, 0.30);
    float3 haloRgb = mix(glowTint, sweepWhite, sweepCrest * 0.55) * haloA * (1.0 - baseA * 0.85);
    float3 outRgb = bodyRgb * baseA + haloRgb;
    float outA = saturate(baseA + haloA * (1.0 - baseA));
    return float4(outRgb, outA) * saturate(u.alpha);
}

// MARK: - Liquid Glass Cover Backdrop

struct CoverGlassUniforms {
    float2 resolution;
    float time;
    float blurAmount;
    float brightness;
    float vignetteAmount;
    float refractionStrength;
    float _pad0;
};

static float cg_noise(float2 p) {
    float2 i = floor(p);
    float2 f = fract(p);
    float2 w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(
        mix(lhash21(i), lhash21(i + float2(1.0, 0.0)), w.x),
        mix(lhash21(i + float2(0.0, 1.0)), lhash21(i + float2(1.0, 1.0)), w.x),
        w.y
    );
}

static float cg_flow(float2 p, float m) {
    return 0.56 * cg_noise(p + float2(m, -m * 0.7))
         + 0.30 * cg_noise(p * 2.1 + float2(-m * 0.8, m * 0.5) + float2(3.1, 7.7))
         + 0.14 * cg_noise(p * 4.3 + float2(m * 0.6, m * 0.9) + float2(9.4, 1.2));
}

fragment float4 needle_cover_glass_fragment(
    LyricsVertexOut in [[stage_in]],
    constant CoverGlassUniforms &u [[buffer(0)]],
    texture2d<float> coverTex [[texture(0)]],
    sampler samp [[sampler(0)]]
) {
    float aspect = max(u.resolution.x / max(u.resolution.y, 1.0), 0.25);
    float2 scale = aspect >= 1.0 ? float2(1.0, 1.0 / aspect) : float2(aspect, 1.0);
    float2 fillUv = (in.uv - 0.5) * scale + 0.5;
    // Flip Y for CGImage-backed texture orientation
    fillUv.y = 1.0 - fillUv.y;

    float2 p = in.uv * float2(aspect, 1.0) * 1.05;
    float m = u.time * 0.18;
    float e = 0.008;
    float f = cg_flow(p, m);
    float2 grad = float2(cg_flow(p + float2(e, 0.0), m) - f, cg_flow(p + float2(0.0, e), m) - f) / e;
    float amount = smoothstep(0.30, 0.50, f);
    float rim = 1.0 - abs(2.0 * amount - 1.0);
    float2 bent = grad * (0.052 * saturate(u.refractionStrength)) * (0.25 + rim);
    float2 uv0 = clamp(fillUv + bent * amount, 0.004, 0.996);
    float baseMip = u.blurAmount * 1.65;
    float3 sharp = coverTex.sample(samp, uv0, level(baseMip * 0.35)).rgb;
    float2 blurStep = float2(0.003 + 0.011 * u.blurAmount);
    float2 uvGlass = clamp(fillUv + bent * 1.15, 0.004, 0.996);
    float3 soft = (
        coverTex.sample(samp, clamp(uvGlass + float2(blurStep.x, 0.0), 0.004, 0.996), level(0.4 + baseMip)).rgb
        + coverTex.sample(samp, clamp(uvGlass - float2(blurStep.x, 0.0), 0.004, 0.996), level(0.4 + baseMip)).rgb
        + coverTex.sample(samp, clamp(uvGlass + float2(0.0, blurStep.y), 0.004, 0.996), level(0.4 + baseMip)).rgb
        + coverTex.sample(samp, clamp(uvGlass - float2(0.0, blurStep.y), 0.004, 0.996), level(0.4 + baseMip)).rgb
    ) * 0.25;
    float3 col = mix(sharp, soft, saturate(u.blurAmount * 0.85 + 0.22 * pow(amount, 0.72)));

    float2 toward = grad / max(length(grad), 0.001);
    col += pow(rim, 4.5) * saturate(dot(toward, float2(-0.6, -0.8))) * (0.28 * saturate(u.refractionStrength));

    float2 v = in.uv - 0.5;
    float vignette = 1.0 - saturate(u.vignetteAmount) * smoothstep(0.32, 0.88, length(v * float2(1.05, 1.15)));
    float grain = (lhash21(in.uv * u.resolution + fract(u.time * 7.3)) - 0.5) * 0.008;
    col = col * clamp(u.brightness, 0.25, 1.25) * vignette + grain;
    return float4(saturate(col), 1.0);
}
