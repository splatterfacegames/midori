/**
 * Shared GLSL lookdev chunks for Midori's stylized-real AAA viewport
 * (Ghost of Tsushima / Valley benchmark):
 *
 * - Coherent 2D travelling gust wind-wave field (shared across trees, grass, and stands)
 * - Scrolling volumetric cloud shadow projection synchronized with sky dome drift
 * - Canopy sky-visibility depth + view-dependent backlit subsurface translucency
 * - Height-aware aerial perspective with golden Mie sun-scatter
 */

export const LOOKDEV_COMMON_GLSL = /* glsl */ `
float midoriHash21(vec2 p) {
  p = fract(p * vec2(123.34, 456.21));
  p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}

float midoriNoise2D(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  float a = midoriHash21(i);
  float b = midoriHash21(i + vec2(1.0, 0.0));
  float c = midoriHash21(i + vec2(0.0, 1.0));
  float d = midoriHash21(i + vec2(1.0, 1.0));
  return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

float midoriFbm2D(vec2 p) {
  float v = 0.0;
  float a = 0.52;
  mat2 rot = mat2(0.80, 0.60, -0.60, 0.80);
  for (int i = 0; i < 4; i++) {
    v += a * midoriNoise2D(p);
    p = rot * p * 2.04 + vec2(17.3, -9.1);
    a *= 0.48;
  }
  return v;
}

/**
 * Coherent travelling wind-wave & pressure-peak gust field across world XZ.
 * Returns vec2(gustStrength [0..1], gustCrestSheen [0..1]).
 */
vec2 midoriSampleWindGust(vec2 worldXZ, float time, vec2 windDir, float windSpeed) {
  vec2 dir = normalize(windDir + vec2(0.0001, 0.0));
  vec2 perp = vec2(-dir.y, dir.x);
  float along = dot(worldXZ, dir);
  float across = dot(worldXZ, perp);

  // Primary sweeping gust band + secondary oblique wave + turbulent eddy
  float band1 = sin(along * 0.19 - time * windSpeed * 1.15 + sin(across * 0.11 + time * 0.35) * 1.35);
  float band2 = sin(along * 0.41 + across * 0.17 - time * windSpeed * 1.72);
  float eddy = midoriNoise2D(worldXZ * 0.085 - dir * time * windSpeed * 0.24) * 2.0 - 1.0;

  float raw = band1 * 0.52 + band2 * 0.28 + eddy * 0.20;
  float gust = clamp(raw * 0.5 + 0.5, 0.0, 1.0);
  float crest = smoothstep(0.42, 0.94, gust);
  return vec2(gust, crest);
}

/**
 * Scrolling soft volumetric cloud shadow multiplier in [1 - strength .. 1.0].
 * Synchronized with the sky dome cloud drift direction.
 */
float midoriCloudShadow(vec2 worldXZ, float time, vec2 windDir, float strength) {
  if (strength <= 0.001) return 1.0;
  vec2 drift = normalize(windDir + vec2(0.0001, 0.0)) * time * 0.016;
  vec2 uv = worldXZ * 0.0185 - drift;
  float n = midoriFbm2D(uv + vec2(midoriNoise2D(uv * 0.55 + 3.1) * 0.35, -1.7));
  float cloud = smoothstep(0.46, 0.78, n);
  return mix(1.0, 1.0 - strength, cloud);
}

/**
 * Height-aware aerial perspective with warm Mie forward sun glow
 * and cool horizon haze.
 */
vec3 midoriAerialMist(
  vec3 color,
  vec3 worldPos,
  vec3 camPos,
  vec3 sunDir,
  vec3 horizonColor,
  vec3 sunColor,
  float mistDensity,
  float heightFalloff
) {
  if (mistDensity <= 0.00001) return color;
  vec3 toFrag = worldPos - camPos;
  float dist = length(toFrag);
  vec3 rayDir = toFrag / max(dist, 0.001);

  float heightFactor = exp(-max(worldPos.y, 0.0) * heightFalloff);
  float opticalDepth = dist * mistDensity * mix(0.42, 1.18, heightFactor);
  float mistAmt = clamp(1.0 - exp(-opticalDepth), 0.0, 0.88);

  float sunAlign = max(dot(rayDir, normalize(sunDir)), 0.0);
  vec3 scatterCol = mix(horizonColor, sunColor * 1.15, pow(sunAlign, 4.5) * 0.55);
  return mix(color, scatterCol, mistAmt);
}
`;

export const SKY_DOME_VERTEX_SHADER = /* glsl */ `
varying vec3 vWorldDir;
void main() {
  vWorldDir = position;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}
`;

export const SKY_DOME_FRAGMENT_SHADER = /* glsl */ `
uniform vec3 uZenithColor;
uniform vec3 uHorizonColor;
uniform vec3 uGroundColor;
uniform vec3 uSunColor;
uniform vec3 uSunDir;
uniform float uTime;
uniform vec2 uWindDir;
uniform float uCloudOpacity;
varying vec3 vWorldDir;

${LOOKDEV_COMMON_GLSL}

void main() {
  vec3 d = normalize(vWorldDir);
  vec3 sunD = normalize(uSunDir);
  float h = d.y;

  // Rayleigh sky gradient with warm horizon band
  vec3 sky = mix(uHorizonColor, uZenithColor, pow(clamp(h, 0.0, 1.0), 0.38));
  vec3 ground = mix(uHorizonColor, uGroundColor, pow(clamp(-h * 3.8, 0.0, 1.0), 0.78));
  vec3 col = h >= 0.0 ? sky : ground;

  // Mie atmospheric sun halo + crisp solar disk
  float sunCos = max(dot(d, sunD), 0.0);
  col += uSunColor * (
    0.26 * pow(sunCos, 4.0) +
    0.45 * pow(sunCos, 32.0) +
    1.35 * smoothstep(0.9984, 0.9997, sunCos)
  );

  // Drifting painterly volumetric cloud deck (synchronized with ground cloud shadows)
  if (h > 0.015 && uCloudOpacity > 0.001) {
    vec2 cloudPlane = d.xz / (h + 0.14);
    vec2 drift = normalize(uWindDir + vec2(0.0001, 0.0)) * uTime * 0.016;
    vec2 uv = cloudPlane * 0.62 - drift * 1.45;
    float warp = midoriFbm2D(uv * 0.65 + vec2(2.4, -1.9));
    float base = midoriFbm2D(uv + vec2(warp * 0.45, -warp * 0.35));
    float wisps = midoriNoise2D(uv * 3.1 - drift * 2.2);
    float density = smoothstep(0.45, 0.78, base * 0.85 + wisps * 0.15);

    // Self-shadowed cloud lighting: sample slightly toward sun for warm rim & cool base
    vec2 sunStep = sunD.xz * 0.12;
    float towardsSun = midoriFbm2D(uv + sunStep + vec2(warp * 0.45, -warp * 0.35));
    float litEdge = clamp(1.0 - (towardsSun - base) * 2.6, 0.25, 1.0);
    float silverLining = pow(sunCos, 6.0) * (1.0 - density * 0.45) * 0.75;

    vec3 cloudShadowCol = mix(uZenithColor * 0.62, uHorizonColor * 0.78, 0.48);
    vec3 cloudLitCol = mix(uHorizonColor * 1.08, uSunColor * 1.22, 0.55);
    vec3 cloudCol = mix(cloudShadowCol, cloudLitCol, litEdge) + uSunColor * silverLining;

    float horizonFade = smoothstep(0.015, 0.18, h);
    float alpha = density * horizonFade * uCloudOpacity;
    col = mix(col, cloudCol, clamp(alpha, 0.0, 0.92));
  }

  // Soft horizon mist band
  float haze = exp(-abs(h) * 10.5);
  col = mix(col, uHorizonColor * 1.03, haze * 0.36);

  gl_FragColor = vec4(col, 1.0);
  #include <tonemapping_fragment>
  #include <colorspace_fragment>
}
`;
