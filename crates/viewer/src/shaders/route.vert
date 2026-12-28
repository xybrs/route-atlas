#version 300 es
precision highp float;

// A point of the line, those before and after it, how far along it is, and which edge of the ribbon this is.
layout(location = 0) in vec3 here;
layout(location = 1) in vec3 before;
layout(location = 2) in vec3 after;
layout(location = 3) in vec2 along;

uniform mat4 matrix;
uniform vec2 window;
uniform float width, lift;
uniform vec3 eye;

out float distance;
out float offset;

vec2 pixels(vec4 p) {
  return p.xy / p.w * window * .5;
}

void main() {
  vec4 p = matrix * vec4(here, 1.), a = matrix * vec4(before, 1.), b = matrix * vec4(after, 1.);
  vec2 at = pixels(p);
  vec2 from = a.w > 1. ? at - pixels(a) : vec2(0.), to = b.w > 1. ? pixels(b) - at : vec2(0.);
  float fromLength = length(from), toLength = length(to);
  vec2 t0 = fromLength > .01 ? from / fromLength : vec2(0.), t1 = toLength > .01 ? to / toLength : vec2(0.);
  if (fromLength <= .01) t0 = t1;
  if (toLength <= .01) t1 = t0;

  // The ribbon keeps its width around corners, up to a point.
  vec2 middle = t0 + t1;
  middle = length(middle) > .2 ? normalize(middle) : t1;
  vec2 side = vec2(-middle.y, middle.x);
  float reach = width * .5 + 1.2;
  float corner = min(1. / max(dot(side, vec2(-t1.y, t1.x)), .1), 1.7);

  // Pulled a little towards the eye, so that bumps in the ground don't cut into it.
  vec3 sight = eye - here;
  float away = length(sight);
  vec4 closer = matrix * vec4(here + sight / away * min(lift + away * .0022, away * .4), 1.);

  offset = along.y * reach;
  distance = along.x;
  gl_Position = p.w > 1.
    ? vec4((p.xy / p.w + side * along.y * reach * corner / window * 2.) * p.w, closer.z / closer.w * p.w, p.w)
    : vec4(2., 2., 2., 1.);
}
