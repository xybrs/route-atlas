#version 300 es
precision highp float;
precision highp int;

in vec3 spot;
in vec2 cell;
out vec4 color;

uniform sampler2D facing, sunlit, photo;
uniform vec3 eye, sun, sunlight, skylight, haze, glow;
uniform float reach, hole, edge, fog, band, grain;
uniform int surface;            // 0 satellite, 1 relief, 2 slope
uniform bool detailed, contours;

const vec3 BRIGHTNESS = vec3(.3, .59, .11);

float hash(vec2 p) {
  p = fract(p * vec2(.1031, .1130));
  p += dot(p, p.yx + 33.33);
  return fract((p.x + p.y) * p.y * 7.31);
}

float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3. - 2. * f);
  return mix(mix(hash(i), hash(i + vec2(1., 0.)), f.x), mix(hash(i + vec2(0., 1.)), hash(i + vec2(1., 1.)), f.x), f.y);
}

// An even hairline wherever a value crosses a whole number. It fades out where the lines would run together.
float rule(float value, float width) {
  float change = fwidth(value);
  float away = abs(fract(value - .5) - .5) / max(change, 1e-6);
  return (1. - smoothstep(width - .5, width + .5, away)) * (1. - smoothstep(.16, .42, change));
}

vec3 slopeColor(float angle) {
  return angle < 30. ? vec3(.86, .88, .89)
    : angle < 40. ? vec3(.965, .80, .36)
    : angle < 50. ? vec3(.90, .43, .17)
    : angle < 60. ? vec3(.66, .13, .27)
    : vec3(.27, .07, .33);
}

void main() {
  // The coarse surroundings have a hole where the detailed square goes.
  if (!detailed && max(abs(spot.x), abs(spot.z)) < hole) discard;

  vec4 lie = texture(facing, cell);
  vec3 normal = normalize(vec3(lie.x, sqrt(max(0., 1. - lie.x * lie.x - lie.y * lie.y)), lie.y));
  float clear = detailed ? texture(sunlit, cell).r : 1.;
  float direct = max(dot(normal, sun), 0.) * clear;
  float open = lie.z * (.6 + .4 * normal.y);

  vec2 uv = spot.xz / (2. * reach) + .5;
  vec3 sharp = texture(photo, uv).rgb, soft = textureLod(photo, uv, detailed ? 3. : 1.).rgb;
  float snow = smoothstep(.60, .78, dot(soft, BRIGHTNESS));
  float green = smoothstep(.0, .045, soft.g - max(soft.r, soft.b)) * (1. - snow);

  vec3 c;
  if (surface == 0) {
    vec3 ground = pow(sharp, vec3(2.35)) * .94;
    // Closer than the photo can show, add some grain: coarse on rock and faint on snow.
    float pixel = max(length(dFdx(spot.xz)), length(dFdy(spot.xz)));
    float close = detailed ? 1. - smoothstep(grain * .3, grain * .95, pixel) : 0.;
    if (close > 0.) {
      vec2 q = spot.xz / grain;
      float speck = noise(q * .8) * .9 + noise(q * 2.1 + 7.) * .75 + noise(q * 5.3 + 3.) * .55 - 1.1;
      float bare = 1. - smoothstep(.5, .86, dot(sharp, BRIGHTNESS));
      ground *= max(.25, 1. + speck * close * mix(.14, .62, bare));
      normal = normalize(normal + vec3(speck, 0., noise(q * 1.7 + 19.) - .5) * close * mix(.05, .2, bare));
      direct = max(dot(normal, sun), 0.) * clear;
    }
    c = ground * (sunlight * direct + skylight * open + sunlight * .035 * (1. - normal.y) * lie.z) * .60;
    // Bright light rolls off softly, the way film does, and colours gain a little.
    c = clamp(c * (2.51 * c + .03) / (c * (2.43 * c + .59) + .14), 0., 1.);
    c = pow(c, vec3(1.06));
    c = max(mix(vec3(dot(c, vec3(.25, .65, .1))), c, 1.14), 0.);
  } else {
    float shade = clamp(.30 + .30 * open + .62 * dot(normal, sun) * mix(.55, 1., clear), 0., 1.08);
    if (surface == 1) {
      vec3 base = mix(vec3(.80, .765, .72), vec3(.93, .965, 1.), snow);
      base = mix(base, vec3(.70, .78, .60), green * .8);
      c = base * mix(vec3(.23, .27, .36), vec3(1.), shade);
    } else {
      c = slopeColor(degrees(acos(clamp(normal.y, 0., 1.)))) * mix(vec3(.42, .44, .50), vec3(1.), shade);
    }
    c = pow(c, vec3(2.2));
  }

  if (contours) {
    float line = max(rule(spot.y / band, .55) * .55, rule(spot.y / (band * 5.), .95));
    vec3 ink = surface == 0
      ? mix(vec3(1.), vec3(.02, .10, .22), snow * smoothstep(.12, .4, direct))
      : mix(vec3(.16, .07, .03), vec3(.02, .16, .36), snow);
    c = mix(c, ink, line * (surface == 0 ? .42 : surface == 1 ? .62 : .35));
  }

  vec3 sight = spot - eye;
  float away = length(sight);
  float veil = 1. - exp(-pow(away / fog, 2.6));
  veil = max(veil, smoothstep(.72, .98, max(abs(spot.x), abs(spot.z)) / edge));
  veil *= surface == 0 ? 1. : .96;
  c = mix(c, haze + glow * pow(max(dot(sight / away, sun), 0.), 5.) * .5, veil);
  color = vec4(pow(max(c, 0.), vec3(1. / 2.2)), 1.);
}
