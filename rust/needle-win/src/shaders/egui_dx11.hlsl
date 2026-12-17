cbuffer EguiConstants : register(b0) {
    float2 screenSizePoints;
    float2 _pad;
};

struct VsIn {
    float2 pos : POSITION;
    float2 uv  : TEXCOORD0;
    uint   col : COLOR0;
};

struct VsOut {
    float4 pos : SV_Position;
    float2 uv  : TEXCOORD0;
    float4 col : COLOR0;
};

float4 unpackSrgba(uint c) {
    return float4(
        float((c >> 0)  & 0xFFu) / 255.0,
        float((c >> 8)  & 0xFFu) / 255.0,
        float((c >> 16) & 0xFFu) / 255.0,
        float((c >> 24) & 0xFFu) / 255.0
    );
}

VsOut vs_egui(VsIn inp) {
    VsOut o;
    o.pos = float4(
        2.0 * inp.pos.x / max(screenSizePoints.x, 1.0) - 1.0,
        1.0 - 2.0 * inp.pos.y / max(screenSizePoints.y, 1.0),
        0.0,
        1.0
    );
    o.uv = inp.uv;
    o.col = unpackSrgba(inp.col);
    return o;
}

Texture2D<float4> uiTex : register(t0);
SamplerState uiSamp : register(s0);

float4 ps_egui(VsOut inp) : SV_Target {
    float4 t = uiTex.Sample(uiSamp, inp.uv);
    // Keep straight/premultiplied colors accurate in DirectComposition/DX11 premultiplied swapchains
    float4 c = inp.col * t;
    return c;
}
