cbuffer LyricsUniforms : register(b0) {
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

struct VertexOut {
    float4 position : SV_Position;
    float2 uv : TEXCOORD0;
};

VertexOut vs_lyrics(uint vid : SV_VertexID) {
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

float lhash21(float2 p) {
    p = frac(p * float2(234.34, 435.345));
    p += dot(p, p + 34.23);
    return frac(p.x * p.y);
}

float4 ps_lyrics_backdrop(VertexOut inp) : SV_Target {
    float aspect = max(resolution.x / max(resolution.y, 1.0), 0.25);
    float2 uv = inp.uv;
    float t = time * 0.24;

    float2 orb1 = float2(0.26 + 0.18 * cos(t), 0.34 + 0.18 * sin(t * 1.15));
    float2 orb2 = float2(0.74 + 0.16 * sin(t * 0.85), 0.64 + 0.17 * cos(t * 0.95));
    float2 orb3 = float2(0.50 + 0.22 * sin(t * 0.55 + 1.4), 0.48 + 0.15 * cos(t * 0.65));
    float2 orb4 = float2(0.35 + 0.20 * sin(t * 0.42 + 2.8), 0.72 + 0.14 * cos(t * 0.52));

    float d1 = exp(-length((uv - orb1) * float2(aspect, 1.0)) * 2.0);
    float d2 = exp(-length((uv - orb2) * float2(aspect, 1.0)) * 2.1);
    float d3 = exp(-length((uv - orb3) * float2(aspect, 1.0)) * 2.45);
    float d4 = exp(-length((uv - orb4) * float2(aspect, 1.0)) * 2.65);

    float3 base = lerp(float3(0.04, 0.03, 0.05), primaryColor.rgb * 0.15, 0.6);
    float3 col = base
        + primaryColor.rgb * d1 * 0.54
        + secondaryColor.rgb * d2 * 0.46
        + accentColor.rgb * d3 * 0.34
        + quaternaryColor.rgb * d4 * 0.28;

    float2 centered = (uv - 0.5) * float2(aspect, 1.0);
    float rad = length(centered);
    float rush = clamp(rushFactor, 0.0, 1.0);
    float streakScale = clamp(starStreaks, 0.0, 1.5);
    float flowSpeed = clamp(starFlowSpeed, 0.0, 3.0);
    float density = clamp(particleDensity, 0.0, 1.5);

    if ((density > 0.05 || streakScale > 0.05) && resolution.y > 40.0) {
        float travel = warpTravel;
        float3 sCol = lerp(float3(1.0, 0.97, 0.89), quaternaryColor.rgb, 0.24);
        float flowNorm = clamp(flowSpeed * 0.45, 0.0, 1.2);
        float streakLen = streakScale * (0.045 * flowNorm + 0.36 * rush);
        float starThresh = lerp(0.965, 0.895, clamp(density / 1.5, 0.0, 1.0));

        [unroll]
        for (int layer = 0; layer < 3; ++layer) {
            float lPhase = frac(float(layer) / 3.0 + travel * 0.34);
            float zoom = lerp(1.52, 0.42, lPhase);
            float alphaEnv = smoothstep(0.0, 0.22, lPhase) * (1.0 - smoothstep(0.72, 1.0, lPhase));
            if (alphaEnv <= 0.01) { continue; }

            float cellFreq = 20.0 + float(layer) * 4.5;
            float2 layerOff = float2(float(layer) * 37.3 + 11.7, float(layer) * 23.9 + 5.1);
            float2 gp = centered * cellFreq * zoom + layerOff;
            float2 cell = floor(gp);
            float2 f = frac(gp) - 0.5;
            float rnd = lhash21(cell + layerOff);

            if (rnd > starThresh) {
                float2 jitter = (float2(lhash21(cell + 17.3), lhash21(cell + 53.9)) - 0.5) * 0.68;
                float2 starCentered = ((cell + 0.5 + jitter) - layerOff) / (cellFreq * zoom);
                float cLen = length(starCentered);
                float2 dir = cLen > 0.02 ? (starCentered / cLen) : float2(0.0, 1.0);
                float2 perpDir = float2(-dir.y, dir.x);

                float2 delta = f - jitter;
                float along = dot(delta, dir);
                float perp = dot(delta, perpDir);
                float tail = streakLen * (0.55 + 0.65 * frac(rnd * 97.3)) * (0.40 + cLen * 1.15);
                float alongErr = along - clamp(along, -tail, 0.0);

                float d2s = alongErr * alongErr + perp * perp * (1.1 + max(rush, flowNorm * 0.35) * 3.4);
                float star = exp(-d2s * 300.0) * alphaEnv;
                float sizeBoost = 0.64 + 0.42 * frac(rnd * 41.1);
                float centerSafe = lerp(1.0, smoothstep(0.09, 0.34, rad), max(rush, flowNorm * 0.25) * 0.72);
                float moveBoost = (0.52 + 0.48 * max(rush, flowNorm * 0.45)) * centerSafe;
                col += sCol * star * sizeBoost * moveBoost;
            }
        }
    }

    return float4(clamp(col, 0.0, 1.0) * 0.96, 0.96);
}
