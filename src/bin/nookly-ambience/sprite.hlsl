// Every sprite in one call: four corners each, made here from what gpu.rs
// lists (its Quad). Built ahead of time, so nothing is compiled on the PC:
//
//   fxc /nologo /O3 /T vs_4_0 /E corner /Fo sprite.vs.cso sprite.hlsl
//   fxc /nologo /O3 /T ps_4_0 /E colour /Fo sprite.ps.cso sprite.hlsl

cbuffer Screen : register(b0) {
    // Pixels to clip space (2 / width, 2 / height); the atlas: a slot's
    // width and the gap before its cell, and the cell's width (0..1).
    float2 px;
    float slot;
    float gap;
    float cell_w;
    float3 unused;
};
Texture2D atlas : register(t0);
SamplerState smooth : register(s0);

struct Quad {
    float4 rect : RECT;
    float4 colour : COLOUR;
    float rot : ROT;
    float cell : CELL;
};
struct Out {
    float4 pos : SV_Position;
    float4 colour : COLOUR;
    float2 uv : UV;
};

Out corner(Quad q, uint id : SV_VertexID) {
    float2 c = float2(id & 1, id >> 1);
    float2 mid = (q.rect.xy + q.rect.zw) * 0.5;
    float2 p = lerp(q.rect.xy, q.rect.zw, c);
    if (q.rot != 0) {
        float s, k;
        sincos(q.rot, s, k);
        float2 d = p - mid;
        p = mid + float2(d.x * k - d.y * s, d.x * s + d.y * k);
    }
    Out o;
    o.pos = float4(p.x * px.x - 1, 1 - p.y * px.y, 0, 1);
    o.colour = q.colour;
    o.uv = float2(q.cell * slot + gap + c.x * cell_w, c.y);
    return o;
}

float4 colour(Out i) : SV_Target {
    return atlas.Sample(smooth, i.uv) * i.colour;
}
