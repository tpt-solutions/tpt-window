// SPDX-License-Identifier: MIT OR Apache-2.0
// Triangle without vertex buffers: the positions and colours come from SV_VertexID.

struct VsOut {
    float4 position : SV_Position;
    float3 color : COLOR0;
};

VsOut vs_main(uint id : SV_VertexID) {
    static const float2 corners[3] = { float2(0.0, 0.6), float2(-0.6, -0.5), float2(0.6, -0.5) };
    static const float3 colors[3] = { float3(1.0, 0.2, 0.2), float3(0.2, 1.0, 0.2), float3(0.2, 0.4, 1.0) };
    VsOut o;
    o.position = float4(corners[id], 0.0, 1.0);
    o.color = colors[id];
    return o;
}

float4 ps_main(VsOut input) : SV_Target {
    return float4(input.color, 1.0);
}
