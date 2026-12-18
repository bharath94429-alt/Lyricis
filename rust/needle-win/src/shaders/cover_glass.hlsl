cbuffer CoverGlassUniforms : register(b0) {
    float2 resolution;
    float time;
    float blurAmount;
    float brightness;
    float vignetteAmount;
    float refractionStrength;
    float _pad0;
};

Texture2D<float4> coverTex : register(t0);
SamplerState samp : register(s0);

struct VertexOut {
    float4 position : SV_Position;
    float2 uv : TEXCOORD0;
};

VertexOut vs_cover(uint vid : SV_VertexID) {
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

float cg_noise(float2 p) {
    float2 i = floor(p);
    float2 f = frac(p);
    float2 w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return lerp(
        lerp(lhash21(i), lhash21(i + float2(1.0, 0.0)), w.x),
        lerp(lhash21(i + float2(0.0, 1.0)), lhash21(i + float2(1.0, 1.0)), w.x),
        w.y
    );
}

float cg_flow(float2 p, float m) {
    return 0.56 * cg_noise(p + float2(m, -m * 0.7))
         + 0.30 * cg_noise(p * 2.1 + float2(-m * 0.8, m * 0.5) + float2(3.1, 7.7))
         + 0.14 * cg_noise(p * 4.3 + float2(m * 0.6, m * 0.9) + float2(9.4, 1.2));
}

float4 ps_cover_glass(VertexOut inp) : SV_Target {
    uint tw = 1, th = 1;
    coverTex.GetDimensions(tw, th);
    float texAspect = max((float)tw / max((float)th, 1.0), 0.1);
    float screenAspect = max(resolution.x / max(resolution.y, 1.0), 0.1);
    float ratio = screenAspect / texAspect;
    float2 scale = ratio >= 1.0 ? float2(1.0, 1.0 / ratio) : float2(ratio, 1.0);
    float2 fillUv = (inp.uv - 0.5) * scale + 0.5;
    fillUv.y = 1.0 - fillUv.y;

    float2 p = inp.uv * float2(screenAspect, 1.0) * 1.05;
    float m = time * 0.18;
    float e = 0.008;
    float f = cg_flow(p, m);
    float2 grad = float2(cg_flow(p + float2(e, 0.0), m) - f, cg_flow(p + float2(0.0, e), m) - f) / e;
    float amount = smoothstep(0.30, 0.50, f);
    float rim = 1.0 - abs(2.0 * amount - 1.0);

    float2 bent = grad * (0.052 * saturate(refractionStrength)) * (0.25 + rim);
    float2 uv0 = clamp(fillUv + bent * amount, 0.004, 0.996);
    float baseMip = blurAmount * 1.65;
    float3 sharp = coverTex.SampleLevel(samp, uv0, baseMip * 0.35).rgb;
    float2 blurStep = float2(0.003 + 0.011 * blurAmount, 0.003 + 0.011 * blurAmount);
    float2 uvGlass = clamp(fillUv + bent * 1.15, 0.004, 0.996);
    float3 soft = (
        coverTex.SampleLevel(samp, clamp(uvGlass + float2(blurStep.x, 0.0), 0.004, 0.996), 0.4 + baseMip).rgb
        + coverTex.SampleLevel(samp, clamp(uvGlass - float2(blurStep.x, 0.0), 0.004, 0.996), 0.4 + baseMip).rgb
        + coverTex.SampleLevel(samp, clamp(uvGlass + float2(0.0, blurStep.y), 0.004, 0.996), 0.4 + baseMip).rgb
        + coverTex.SampleLevel(samp, clamp(uvGlass - float2(0.0, blurStep.y), 0.004, 0.996), 0.4 + baseMip).rgb
    ) * 0.25;
    float3 col = lerp(sharp, soft, saturate(blurAmount * 0.85 + 0.22 * pow(amount, 0.72)));

    float2 toward = grad / max(length(grad), 0.001);
    col += pow(max(rim, 0.0), 4.5) * saturate(dot(toward, float2(-0.6, -0.8))) * (0.28 * saturate(refractionStrength));

    float2 v = inp.uv - 0.5;
    float vignette = 1.0 - saturate(vignetteAmount) * smoothstep(0.32, 0.88, length(v * float2(1.05, 1.15)));
    float grain = (lhash21(inp.uv * resolution + frac(time * 7.3)) - 0.5) * 0.008;
    col = col * clamp(brightness, 0.25, 1.25) * vignette + grain;
    return float4(saturate(col), 1.0);
}

float4 ps_video_wallpaper(VertexOut inp) : SV_Target {
    uint tw = 1, th = 1;
    coverTex.GetDimensions(tw, th);
    float texAspect = max((float)tw / max((float)th, 1.0), 0.1);
    float screenAspect = max(resolution.x / max(resolution.y, 1.0), 0.1);
    float ratio = screenAspect / texAspect;
    float2 scale = ratio >= 1.0 ? float2(1.0, 1.0 / ratio) : float2(ratio, 1.0);
    float2 fillUv = (inp.uv - 0.5) * scale + 0.5;
    fillUv.y = 1.0 - fillUv.y;

    float3 col = coverTex.SampleLevel(samp, clamp(fillUv, 0.001, 0.999), 0.0).rgb;
    float a = saturate(brightness);
    return float4(saturate(col) * a, a);
}
