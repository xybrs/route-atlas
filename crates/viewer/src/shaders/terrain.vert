#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;

// A corner of a tile: column, row, and 1 for the skirt that hangs from its edge and hides the joins.
layout(location = 0) in uvec3 corner;
// Where the tile starts on the grid.
layout(location = 1) in vec2 start;

uniform sampler2D heights;
uniform mat4 matrix;
uniform float reach, spacing, skirt;
uniform int count;

out vec3 spot;
out vec2 cell;

void main() {
  ivec2 at = min(ivec2(start) + ivec2(corner.xy), ivec2(count - 1));
  float height = texelFetch(heights, at, 0).r;
  spot = vec3(-reach + float(at.x) * spacing, height, -reach + float(at.y) * spacing);
  cell = (vec2(at) + .5) / float(count);
  gl_Position = matrix * vec4(spot.x, height - float(corner.z) * skirt, spot.z, 1.);
}
