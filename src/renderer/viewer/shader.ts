// Shader del visualizzatore. Le regolazioni colore replicano esattamente src-tauri/src/equirect.rs.
export const MAX_TILES = 8;

export const VERTEX = /* glsl */ `
in vec3 position;
out vec2 vNdc;
void main() {
  vNdc = position.xy;
  gl_Position = vec4(position.xy, 0.0, 1.0);
}`;

const samplers = Array.from({ length: MAX_TILES }, (_, i) => `uniform sampler2D uTex${i};`).join('\n');
const pick = Array.from({ length: MAX_TILES }, (_, i) => `${i ? 'else ' : ''}if (idx == ${i}) c = textureGrad(uTex${i}, uv, dx, dy).rgb;`).join('\n    ');

export const FRAGMENT = /* glsl */ `
precision highp float;
precision highp int;
in vec2 vNdc;
out highp vec4 fragColor;
uniform float uYaw, uPitch, uTanHalf, uAspect;
uniform mat3 uRot;
uniform vec4 uCrop;   // sinistra, alto, larghezza, altezza (frazioni del panorama completo)
uniform float uWrap;  // 1 se il ritaglio copre tutti i 360°
uniform vec2 uGrid;   // colonne, righe dei riquadri
uniform float uExposure, uContrast, uSaturation, uHasImage;
${samplers}
const float PI = 3.14159265358979;

float srgbToLin(float x) { return x <= 0.04045 ? x / 12.92 : pow((x + 0.055) / 1.055, 2.4); }
float linToSrgb(float x) { return x <= 0.0031308 ? x * 12.92 : 1.055 * pow(x, 1.0 / 2.4) - 0.055; }
float tone(float x) {
  x = linToSrgb(clamp(srgbToLin(x) * exp2(uExposure), 0.0, 1.0));
  return (x - 0.5) * (1.0 + uContrast) + 0.5;
}

void main() {
  if (uHasImage < 0.5) { fragColor = vec4(0.05, 0.055, 0.07, 1.0); return; }
  float sy = sin(uYaw), cy = cos(uYaw), sp = sin(uPitch), cp = cos(uPitch);
  vec3 f = vec3(cp * sy, sp, cp * cy);
  vec3 r = vec3(cy, 0.0, -sy);
  vec3 u = cross(f, r);
  vec3 ray = normalize(f + r * (vNdc.x * uTanHalf * uAspect) + u * (vNdc.y * uTanHalf));
  vec3 s = uRot * ray;
  float lon = atan(s.x, s.z);
  float lat = asin(clamp(s.y, -1.0, 1.0));
  vec2 pano = vec2(lon / (2.0 * PI) + 0.5, 0.5 - lat / PI);
  vec2 cuv = (pano - uCrop.xy) / uCrop.zw;
  if (uWrap > 0.5) cuv.x = fract(cuv.x);
  if (cuv.x < 0.0 || cuv.x > 1.0 || cuv.y < 0.0 || cuv.y > 1.0) { fragColor = vec4(0.0, 0.0, 0.0, 1.0); return; }
  vec2 g = cuv * uGrid;
  vec2 dx = dFdx(g), dy = dFdy(g);
  // la cucitura a ±180° produce un salto: correggi le derivate per i mipmap
  dx.x -= uGrid.x * floor(dx.x / uGrid.x + 0.5);
  dy.x -= uGrid.x * floor(dy.x / uGrid.x + 0.5);
  vec2 cell = min(floor(g), uGrid - 1.0);
  vec2 uv = g - cell;
  int idx = int(cell.y * uGrid.x + cell.x);
  vec3 c = vec3(0.0);
  ${pick}
  c = vec3(tone(c.r), tone(c.g), tone(c.b));
  float l = dot(c, vec3(0.2126, 0.7152, 0.0722));
  c = clamp(l + (c - l) * (1.0 + uSaturation), 0.0, 1.0);
  fragColor = vec4(c, 1.0);
}`;
