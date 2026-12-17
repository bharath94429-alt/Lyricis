cbuffer FlyWordUniforms : register(b0) {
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

Texture2D<float4> glyphTex : register(t0);
SamplerState linearSamp : register(s0);

struct FlyWordVertexOut {
    float4 position : SV_Position;
    float2 uv : TEXCOORD0;
    float2 localPos : TEXCOORD1;
};

float fly_ign_noise(float2 p) {
    return frac(52.9829189 * frac(dot(p, float2(0.06711056, 0.00583715))));
}

FlyWordVertexOut vs_fly_word(uint vid : SV_VertexID) {
    float2 corner = float2(float(vid & 1u), float((vid >> 1u) & 1u));
    float2 local = (corner * 2.0 - 1.0) * halfSize;
    float ca = cos(angleRad);
    float sa = sin(angleRad);
    float2 p = center + float2(ca * local.x - sa * local.y, sa * local.x + ca * local.y);

    FlyWordVertexOut o;
    o.position = float4(
        p.x / max(viewport.x, 1.0) * 2.0 - 1.0,
        1.0 - p.y / max(viewport.y, 1.0) * 2.0,
        0.0,
        1.0
    );
    o.uv = lerp(uvBounds.xy, uvBounds.zw, corner);
    o.localPos = local;
    return o;
}

float4 ps_fly_word(FlyWordVertexOut inp) : SV_Target {
    if (isBokeh > 0.5) {
        float2 q = (inp.uv - 0.5) * 2.0;
        float r2 = dot(q, q);
        float light = exp(-r2 * 4.2) * saturate(1.0 - r2);
        float grain = (fly_ign_noise(inp.position.xy) - 0.5) * (1.5 / 255.0);
        float a = saturate(light * alpha + grain * smoothstep(0.0, 0.05, light));
        return float4(bloomColor.rgb * a, a);
    }

    float ca = cos(angleRad);
    float sa = sin(angleRad);
    float2 velLocal = float2(
        ca * velScreen.x + sa * velScreen.y,
        -sa * velScreen.x + ca * velScreen.y
    );

    float2 gHalf = max(glyphHalfSize, float2(1.0, 1.0));
    float travel = length(velLocal) + abs(velScale) * length(gHalf) * 0.55;
    float defocus = max(blurRadius, 0.0);
    float totalMotion = travel + defocus;

    float2 insideSharp = step(float2(0.0, 0.0), inp.uv) * step(inp.uv, float2(1.0, 1.0));
    float4 sharpSample = glyphTex.SampleLevel(linearSamp, inp.uv, 0.0) * (insideSharp.x * insideSharp.y);
    float4 accum = sharpSample;

    if (totalMotion >= 0.14) {
        int taps = (int)clamp(ceil(travel * 1.15 + defocus * 1.85), 8.0, 28.0);
        float noise = fly_ign_noise(inp.position.xy);
        float mipLvl = log2(max(texPerPt * max(defocus * 0.36 + travel * 0.09, 1.0), 1.0));
        float4 blurAccum = float4(0.0, 0.0, 0.0, 0.0);
        float wSum = 0.0;

        [loop]
        for (int k = 0; k < taps; ++k) {
            float fraction = (float(k) + noise) / float(taps);
            float s = lerp(-0.16, 1.0, fraction);
            float scaleDen = clamp(1.0 + s * velScale, 0.30, 3.4);
            float2 q = (inp.localPos - s * velLocal) / scaleDen;
            if (defocus > 0.18 || travel > 1.5) {
                float turn = float(k) * 2.39996323 + noise * 6.2831853;
                float ring = sqrt((float(k) + 0.5) / float(taps));
                float feather = defocus * 1.45 + min(travel * 0.045, 2.5);
                q += float2(cos(turn), sin(turn)) * feather * ring;
            }
            float2 at = (q / gHalf) * 0.5 + 0.5;
            float2 inside = step(float2(0.0, 0.0), at) * step(at, float2(1.0, 1.0));
            float w = exp(-1.35 * pow(max(abs(s), 0.0), 1.5)) * (0.72 + 0.28 * cos(s * 2.4));
            blurAccum += glyphTex.SampleLevel(linearSamp, at, mipLvl) * (w * inside.x * inside.y);
            wSum += w;
        }
        blurAccum /= max(wSum, 1e-4);
        float blendAmt = smoothstep(0.14, 0.90, totalMotion);
        accum = lerp(sharpSample, blurAccum, blendAmt);
    }

    float baseA = saturate(accum.a);
    float3 unpre = accum.rgb / max(accum.a, 0.004);
    float cMax = max(unpre.r, max(unpre.g, unpre.b));
    float cMin = min(unpre.r, min(unpre.g, unpre.b));
    float isEmoji = smoothstep(0.06, 0.18, cMax - cMin);

    float3 ink = lerp(mutedColor.rgb, heroColor.rgb, saturate(heroMix));
    float3 bodyRgb = lerp(ink, unpre, isEmoji);

    // Vocal-timed diagonal sweeplight wipe across glyph bounds (`0..1`)
    float2 wordUv = saturate((inp.localPos / gHalf) * 0.5 + 0.5);
    float sweepPos = lerp(-0.24, 1.24, saturate(sweepProgress));
    float sweepCoord = wordUv.x * 0.86 + (1.0 - wordUv.y) * 0.14;
    float sweepDist = sweepCoord - sweepPos;
    float sweepCrest = exp(-(sweepDist * sweepDist) / 0.022) * saturate(heroMix) * saturate(sweepIntensity);
    float sweepTrail = smoothstep(sweepPos + 0.08, sweepPos - 0.14, sweepCoord) * 0.22 * saturate(heroMix) * saturate(sweepIntensity);
    float3 sweepWhite = lerp(bloomColor.rgb, float3(1.0, 0.99, 0.96), 0.72);
    bodyRgb += sweepWhite * ((sweepCrest * 0.95 + sweepTrail * 0.35) * (1.0 - isEmoji * 0.75));

    float haloA = 0.0;
    float haloMix = pow(saturate(heroMix), 0.72);
    if (haloMix > 0.03 && glowHalo > 0.04) {
        float gMip = clamp(2.8 + glowHalo * 1.15, 2.0, 4.8);
        float2 spread = (1.0 / gHalf) * (3.0 + 5.8 * glowHalo);
        float2 diag = spread * 0.72;
        float h = glyphTex.SampleLevel(linearSamp, inp.uv, gMip).a * 0.32
                + glyphTex.SampleLevel(linearSamp, inp.uv + float2(spread.x, 0.0), gMip).a * 0.12
                + glyphTex.SampleLevel(linearSamp, inp.uv - float2(spread.x, 0.0), gMip).a * 0.12
                + glyphTex.SampleLevel(linearSamp, inp.uv + float2(0.0, spread.y), gMip).a * 0.12
                + glyphTex.SampleLevel(linearSamp, inp.uv - float2(0.0, spread.y), gMip).a * 0.12
                + glyphTex.SampleLevel(linearSamp, inp.uv + diag, gMip).a * 0.05
                + glyphTex.SampleLevel(linearSamp, inp.uv - diag, gMip).a * 0.05
                + glyphTex.SampleLevel(linearSamp, inp.uv + float2(diag.x, -diag.y), gMip).a * 0.05
                + glyphTex.SampleLevel(linearSamp, inp.uv + float2(-diag.x, diag.y), gMip).a * 0.05;
        haloA = saturate(h * (0.45 + 0.68 * glowHalo + sweepCrest * 0.75) * haloMix);
    }

    float3 glowTint = lerp(bloomColor.rgb, heroColor.rgb, 0.30);
    float3 haloRgb = lerp(glowTint, sweepWhite, sweepCrest * 0.55) * haloA * (1.0 - baseA * 0.85);
    float3 outRgb = bodyRgb * baseA + haloRgb;
    float outA = saturate(baseA + haloA * (1.0 - baseA));
    return float4(outRgb, outA) * saturate(alpha);
}
