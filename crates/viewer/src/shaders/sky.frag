#version 300 es
precision highp float;

in vec2 at;
out vec4 color;

uniform vec3 right, up, ahead, sun, top, haze, glow;
uniform vec2 spread;

void main() {
  vec3 sight = normalize(ahead + right * at.x * spread.x + up * at.y * spread.y);
  // Rises gently from the horizon, or there would be a line in the sky.
  float rise = clamp(sight.y * 2.1 + .06, 0., 1.);
  float high = (1. - pow(1. - rise, 1.9)) * smoothstep(0., .16, rise);
  float sunward = max(dot(sight, sun), 0.);
  vec3 c = mix(haze, top, high) + glow * (pow(sunward, 5.) * .5 * (1. - high * .7) + pow(sunward, 90.) * .5);
  // The upper edge takes the colour of the band above the window, so the two are one sky.
  c = mix(c, top, smoothstep(.35, 1., at.y) * smoothstep(.0, .12, sight.y));
  // A little noise keeps smooth colours from showing steps.
  c += (fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5) - .5) / 420.;
  color = vec4(pow(max(c, 0.), vec3(1. / 2.2)), 1.);
}
