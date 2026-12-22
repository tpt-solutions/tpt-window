#version 450
// SPDX-License-Identifier: MIT OR Apache-2.0
// Triangle without vertex buffers: positions and colours come from gl_VertexIndex.
// Vulkan clip space has +Y pointing down, so the top vertex has a negative y.
layout(location = 0) out vec3 color;

const vec2 positions[3] = vec2[](vec2(0.0, -0.6), vec2(-0.6, 0.5), vec2(0.6, 0.5));
const vec3 colors[3] = vec3[](vec3(1.0, 0.2, 0.2), vec3(0.2, 1.0, 0.2), vec3(0.2, 0.4, 1.0));

void main() {
    gl_Position = vec4(positions[gl_VertexIndex], 0.0, 1.0);
    color = colors[gl_VertexIndex];
}
