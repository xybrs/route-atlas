#version 300 es
precision highp float;

in float distance;
in float offset;
out vec4 color;

uniform vec3 core, casing;
uniform float width, coreWidth, opacity, end, dash;

void main() {
  if (distance > end) discard;
  if (dash > 0. && fract(distance / dash) > .5) discard;
  float away = abs(offset);
  float outer = 1. - smoothstep(width * .5 - .6, width * .5 + .6, away);
  float inner = 1. - smoothstep(coreWidth * .5 - .6, coreWidth * .5 + .6, away);
  color = vec4(mix(casing, core, inner), outer * opacity);
}
