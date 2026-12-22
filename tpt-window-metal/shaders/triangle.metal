// SPDX-License-Identifier: MIT OR Apache-2.0
// Triangle without vertex buffers. Metal clip space has +Y up, like Direct3D 12.
#include <metal_stdlib>
using namespace metal;

struct VsOut {
    float4 position [[position]];
    float3 color;
};

vertex VsOut vs_main(uint vertex_id [[vertex_id]]) {
    constant float2 corners[3] = { float2(0.0, 0.6), float2(-0.6, -0.5), float2(0.6, -0.5) };
    constant float3 colors[3] = { float3(1.0, 0.2, 0.2), float3(0.2, 1.0, 0.2), float3(0.2, 0.4, 1.0) };
    VsOut out;
    out.position = float4(corners[vertex_id], 0.0, 1.0);
    out.color = colors[vertex_id];
    return out;
}

fragment float4 fs_main(VsOut in [[stage_in]]) {
    return float4(in.color, 1.0);
}
