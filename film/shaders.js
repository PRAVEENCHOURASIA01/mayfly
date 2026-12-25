const HEAD = `#version 300 es
precision highp float;
precision highp int;
`;

const NOISE = `
float hash(vec2 p) {
  vec3 q = fract(vec3(p.xyx) * 0.1031);
  q += dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}
float noise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
`;

export const FULL = `${HEAD}
out vec2 uv;
void main() {
  uv = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
  gl_Position = vec4(uv * 2.0 - 1.0, 0, 1);
}`;

export const QUAD = `${HEAD}
uniform mat4 vp;
uniform mat4 model;
uniform vec4 crop;
out vec2 uv;
out vec2 place;
void main() {
  vec2 p = vec2(gl_VertexID & 1, gl_VertexID >> 1);
  place = vec2(p.x, 1.0 - p.y);
  uv = mix(crop.xy, crop.zw, place);
  gl_Position = vp * model * vec4(p - 0.5, 0, 1);
}`;

export const PICTURE = `${HEAD}
in vec2 uv;
in vec2 place;
uniform sampler2D picture;
uniform vec4 tint;
uniform float stencil;
uniform float blur;
uniform vec2 texel;
uniform float gain;
uniform vec4 fade;
out vec4 color;
void main() {
  vec4 sum = vec4(0);
  if (blur > 0.01) {
    float lod = max(0.0, log2(blur * 0.35 + 1.0));
    for (int i = 0; i < 32; i++) {
      float r = sqrt((float(i) + 0.5) / 32.0) * blur;
      float a = float(i) * 2.39996;
      vec4 one = textureLod(picture, uv + vec2(cos(a), sin(a)) * r * texel, lod);
      sum += vec4(one.rgb * one.a, one.a);
    }
    sum /= 32.0;
  } else {
    vec4 one = texture(picture, uv, -0.6);
    sum = vec4(one.rgb * one.a, one.a);
  }
  if (stencil > 0.5) sum.rgb = tint.rgb * sum.a;
  else sum.rgb *= tint.rgb;
  float edge = smoothstep(fade.x, fade.y, place.x) * smoothstep(fade.z, fade.w, 1.0 - place.x);
  color = vec4(sum.rgb * gain, sum.a) * tint.a * edge;
}`;

export const WING = `${HEAD}
in vec2 uv;
uniform sampler2D picture;
uniform vec3 near;
uniform vec3 far;
uniform float progress;
uniform float alpha;
uniform float leave;
out vec4 color;
void main() {
  vec4 c = texture(picture, uv, -0.6);
  float when = c.a > 0.01 ? c.r : 1.0;
  float lit = smoothstep(when, when + 0.02, progress * 1.08);
  float head = exp(-abs(progress * 1.08 - when) * 26.0) * step(progress, 0.995);
  float gone = 1.0 - smoothstep(when, when + 0.05, leave * 1.1);
  vec3 ink = mix(near, far, smoothstep(0.0, 0.85, when));
  color = vec4(ink + head * near * 2.0, 1.0) * c.a * lit * alpha * gone;
}`;

export const DOT = `${HEAD}
in vec2 place;
uniform vec4 tint;
uniform float gain;
uniform float core;
uniform float halo;
out vec4 color;
void main() {
  float d = length(place - 0.5) * 2.0;
  float w = fwidth(d);
  float disc = 1.0 - smoothstep(core - w, core + w, d);
  float soft = halo * pow(max(0.0, 1.0 - d), 3.0);
  color = vec4(tint.rgb * (disc * gain + soft), disc) * tint.a;
}`;

export const LINE = `${HEAD}
in vec2 place;
uniform vec4 tint;
uniform float gain;
uniform vec2 ends;
uniform float dash;
out vec4 color;
void main() {
  float a = 1.0;
  if (dash > 0.0) a = step(0.5, fract(place.x * dash));
  a *= smoothstep(0.0, max(ends.x, 1e-4), place.x) * smoothstep(0.0, max(ends.y, 1e-4), 1.0 - place.x);
  color = vec4(tint.rgb * gain, 1.0) * tint.a * a;
}`;

export const SHARDS = `${HEAD}
uniform mat4 vp;
uniform mat4 model;
uniform ivec2 grid;
uniform float burn;
uniform float time;
out vec2 uv;
out float age;
flat out float luck;
${NOISE}
void main() {
  ivec2 cell = ivec2(gl_InstanceID % grid.x, gl_InstanceID / grid.x);
  vec2 p = vec2(gl_VertexID & 1, gl_VertexID >> 1);
  vec2 size = 1.0 / vec2(grid);
  vec2 middle = (vec2(cell) + 0.5) * size;
  luck = hash(vec2(cell) + 7.0);
  float reach = clamp(length((middle - vec2(0.167, 0.374)) * vec2(1.6, 1.0)) / 1.5, 0.0, 1.0);
  float torn = noise(middle * vec2(16.0, 10.0)) * 0.24 + noise(middle * vec2(60.0, 38.0)) * 0.08;
  float start = clamp((1.0 - reach) * 0.62 + torn, 0.0, 0.94);
  age = max(0.0, (burn - start) / (0.42 + 0.5 * luck));
  float small = 1.0 - smoothstep(0.02, 1.0, age) * 0.96;
  float turn = age * (luck - 0.5) * 16.0;
  vec2 corner = (p - 0.5) * size * vec2(1.6, 1.0) * (small + step(age, 0.0) * 0.004);
  corner = mat2(cos(turn), -sin(turn), sin(turn), cos(turn)) * corner / vec2(1.6, 1.0);
  vec4 world = model * vec4(middle - 0.5 + corner, 0, 1);
  float lift = age * age * 0.5 + age * 0.35;
  vec2 drift = vec2(noise(middle * 7.0 + vec2(time * 0.5, 0)), noise(middle * 7.0 + vec2(9.0, time * 0.5))) - 0.5;
  world.y += lift * (0.7 + luck * 0.9);
  world.x += (drift.x * 1.7 + 0.32) * age * (0.6 + luck);
  world.z += (drift.y * 2.6 + (luck - 0.35) * 0.9) * age;
  uv = vec2(middle.x + (p.x - 0.5) * size.x, 1.0 - (middle.y + (p.y - 0.5) * size.y));
  gl_Position = vp * world;
}`;

export const SHARD = `${HEAD}
in vec2 uv;
in float age;
flat in float luck;
uniform sampler2D picture;
uniform vec3 hot;
uniform vec3 cold;
out vec4 color;
void main() {
  if (age >= 1.0) discard;
  vec3 base = texture(picture, uv, -0.6).rgb;
  float warm = smoothstep(0.0, 0.10, age);
  float cool = smoothstep(0.45, 0.95, age);
  vec3 ember = mix(hot * vec3(1.0, 0.86, 0.7) * (0.35 + luck * luck * 0.85), cold * 0.7, cool);
  float shown = 1.0 - smoothstep(0.75, 1.0, age);
  float keep = mix(1.0, step(0.62, luck) , smoothstep(0.05, 0.2, age));
  color = vec4(mix(base, ember, warm), 1.0) * shown * keep;
}`;

export const WATER = `${HEAD}
in vec2 uv;
uniform mat4 back;
uniform vec3 eye;
uniform float time;
uniform float wet;
uniform float dusk;
uniform vec4 ring;
uniform sampler2D mirror;
out vec4 color;
${NOISE}
float height(vec2 p) {
  float h = 0.0;
  h += noise(p * vec2(1.1, 2.6) + vec2(time * 0.10, time * 0.22)) * 0.55;
  h += noise(p * vec2(3.1, 6.4) - vec2(time * 0.16, -time * 0.30)) * 0.26;
  h += noise(p * vec2(8.0, 17.0) + vec2(-time * 0.28, time * 0.46)) * 0.09;
  float d = length(p - ring.xy);
  float front = ring.z;
  h += sin((d - front) * 16.0) * exp(-pow((d - front) * 2.2, 2.0)) * ring.w * 0.5;
  return h;
}
void main() {
  vec4 far = back * vec4(uv * 2.0 - 1.0, 1, 1);
  vec3 ray = normalize(far.xyz / far.w - eye);
  vec3 ground = vec3(0.0036, 0.0026, 0.0068);
  float side = exp(-pow(ray.x * 1.5, 2.0));
  vec3 band = vec3(0.022, 0.010, 0.026) * exp(-abs(ray.y) * 13.0) * side * dusk;
  color = vec4(ground + band, 1);
  if (wet < 0.5 || ray.y > -0.0008) return;
  float far_off = eye.y / -ray.y;
  vec2 p = eye.xz + ray.xz * far_off;
  float e = 0.012 + far_off * 0.0016;
  vec2 slope = vec2(height(p + vec2(e, 0)) - height(p - vec2(e, 0)), height(p + vec2(0, e)) - height(p - vec2(0, e))) / (2.0 * e);
  float calm = 1.0 / (1.0 + far_off * 0.12);
  vec2 shift = vec2(slope.x * 0.0045, slope.y * 0.016) * calm;
  float facing = pow(1.0 - clamp(-ray.y, 0.0, 1.0), 4.0);
  float lod = 1.2 + 1.2 * calm;
  vec3 seen = vec3(0);
  for (int i = 0; i < 7; i++) {
    float s = float(i) - 3.0;
    seen += textureLod(mirror, uv + shift + vec2(0.0, s * 0.0035 * calm), lod).rgb;
  }
  seen /= 7.0;
  vec3 deep = ground * 0.6 + band * 0.5;
  color = vec4(deep + seen * (0.12 + 0.62 * facing), 1);
}`;

export const COPY = `${HEAD}
in vec2 uv;
uniform sampler2D picture;
uniform float gain;
out vec4 color;
void main() {
  color = vec4(texture(picture, uv).rgb * gain, 1);
}`;

export const FINISH = `${HEAD}
in vec2 uv;
uniform sampler2D picture;
uniform float gain;
uniform float light;
uniform float seed;
out vec4 color;
${NOISE}
vec3 soft(float lod) {
  vec2 t = exp2(lod) / vec2(textureSize(picture, 0));
  vec3 sum = vec3(0);
  for (int y = -2; y <= 2; y++) for (int x = -2; x <= 2; x++) {
    float w = (3.0 - abs(float(x))) * (3.0 - abs(float(y)));
    sum += textureLod(picture, uv + vec2(x, y) * t * 0.75, lod).rgb * w;
  }
  return sum / 81.0;
}
void main() {
  vec3 c = texture(picture, uv).rgb;
  vec3 halation = soft(2.0) * 0.3 + soft(4.0) * 0.4 + soft(6.0) * 0.3;
  c = c + halation * 0.13;
  c *= gain * light;
  vec2 q = (uv - 0.5) * vec2(1.0, 0.8);
  c *= 1.0 - dot(q, q) * 0.55;
  c = mix(c, 0.8 + 0.2 * (1.0 - exp(-(c - 0.8) * 5.0)), step(0.8, c));
  c = mix(c * 12.92, 1.055 * pow(max(c, 1e-5), vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c));
  float n = hash(gl_FragCoord.xy + seed * 61.0) + hash(gl_FragCoord.yx + seed * 17.0 + 91.0) - 1.0;
  color = vec4(c + n * 0.9 / 255.0, 1);
}`;
