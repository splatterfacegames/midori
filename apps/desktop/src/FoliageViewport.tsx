import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react';
import * as THREE from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import type { Viewport3DController } from '@jethac/tools-frontend-stack/viewports';
import {
  Generator,
  type LodMesh,
  type MaterialMaps,
  type NatureMesh,
  type NaturePreview,
  type RgbaMap,
  type ScatterInstance,
  type StandPreview,
  type StandPreviewInstance,
} from './engine';
import { SPECIES_TOML_MAP_JSON } from './presets';
import {
  LOOKDEV_COMMON_GLSL,
  SKY_DOME_FRAGMENT_SHADER,
  SKY_DOME_VERTEX_SHADER,
} from './lookdevShaders';

const STAND_SPECIES_TOMLS: Record<string, string> = JSON.parse(SPECIES_TOML_MAP_JSON) as Record<
  string,
  string
>;

interface CachedStandSpeciesAsset {
  lods: LodMesh[];
  maps: MaterialMaps;
}

const standSpeciesAssetCache = new Map<string, CachedStandSpeciesAsset>();

function getOrBuildStandSpeciesAsset(
  preset: string,
  state?: string | null,
): CachedStandSpeciesAsset | null {
  const key = `${preset}::${state ?? ''}`;
  const cached = standSpeciesAssetCache.get(key);
  if (cached) return cached;
  const toml = STAND_SPECIES_TOMLS[preset];
  if (!toml) return null;
  let gen: Generator | null = null;
  try {
    gen = state ? Generator.fromTomlWithState(toml, state) : Generator.fromToml(toml);
    const lods = gen.generate(42, false);
    const maps = gen.generateMaps();
    const asset: CachedStandSpeciesAsset = { lods, maps };
    standSpeciesAssetCache.set(key, asset);
    return asset;
  } catch {
    return null;
  } finally {
    gen?.free();
  }
}

export type LightingMood = 'tsushima' | 'pnw' | 'golden' | 'day' | 'mist';
export type CameraAnglePreset = 'hero' | 'overview';

interface MoodConfig {
  label: string;
  sunAzimuthDeg: number;
  sunElevationDeg: number;
  sunColor: string;
  sunIntensity: number;
  hemiSky: string;
  hemiGround: string;
  hemiIntensity: number;
  fillColor: string;
  fillIntensity: number;
  zenithColor: string;
  horizonColor: string;
  groundHorizonColor: string;
  fogColor: string;
  fogDensity: number;
  sssColor: string;
  sssIntensity: number;
  skyShadowTint: string;
  cloudOpacity: number;
  cloudShadowStrength: number;
  mistDensity: number;
  mistHeightFalloff: number;
  exposure: number;
}

const MOODS: Record<LightingMood, MoodConfig> = {
  tsushima: {
    label: 'Tsushima',
    sunAzimuthDeg: 132,
    sunElevationDeg: 15,
    sunColor: '#ffbe76',
    sunIntensity: 3.65,
    hemiSky: '#7ea8dc',
    hemiGround: '#4a3d2b',
    hemiIntensity: 1.25,
    fillColor: '#6d96c8',
    fillIntensity: 0.68,
    zenithColor: '#1b3e7b',
    horizonColor: '#ebb986',
    groundHorizonColor: '#4c432f',
    fogColor: '#e2b688',
    fogDensity: 0.0046,
    sssColor: '#ffad44',
    sssIntensity: 0.92,
    skyShadowTint: '#2a4166',
    cloudOpacity: 0.72,
    cloudShadowStrength: 0.42,
    mistDensity: 0.0054,
    mistHeightFalloff: 0.14,
    exposure: 1.08,
  },
  pnw: {
    label: 'PNW',
    sunAzimuthDeg: 112,
    sunElevationDeg: 26,
    sunColor: '#e4f0e0',
    sunIntensity: 2.55,
    hemiSky: '#9ab9be',
    hemiGround: '#243322',
    hemiIntensity: 1.55,
    fillColor: '#7ea4ad',
    fillIntensity: 0.78,
    zenithColor: '#3e5d6a',
    horizonColor: '#b7cbc7',
    groundHorizonColor: '#1f2b1f',
    fogColor: '#acc2be',
    fogDensity: 0.0105,
    sssColor: '#9ce06c',
    sssIntensity: 0.68,
    skyShadowTint: '#254247',
    cloudOpacity: 0.88,
    cloudShadowStrength: 0.36,
    mistDensity: 0.0115,
    mistHeightFalloff: 0.085,
    exposure: 1.05,
  },
  golden: {
    label: 'Golden',
    sunAzimuthDeg: 136,
    sunElevationDeg: 23,
    sunColor: '#ffd39a',
    sunIntensity: 3.25,
    hemiSky: '#a4cbf2',
    hemiGround: '#6b5333',
    hemiIntensity: 1.38,
    fillColor: '#a6c6e6',
    fillIntensity: 0.72,
    zenithColor: '#245294',
    horizonColor: '#e8bf8e',
    groundHorizonColor: '#69583c',
    fogColor: '#deb98e',
    fogDensity: 0.0052,
    sssColor: '#ffbc63',
    sssIntensity: 0.76,
    skyShadowTint: '#324d73',
    cloudOpacity: 0.56,
    cloudShadowStrength: 0.34,
    mistDensity: 0.0042,
    mistHeightFalloff: 0.12,
    exposure: 1.06,
  },
  day: {
    label: 'Day',
    sunAzimuthDeg: 52,
    sunElevationDeg: 48,
    sunColor: '#fff5e2',
    sunIntensity: 3.0,
    hemiSky: '#9ad0ff',
    hemiGround: '#4d5b38',
    hemiIntensity: 1.35,
    fillColor: '#b4d6f5',
    fillIntensity: 0.55,
    zenithColor: '#3e78bf',
    horizonColor: '#cbe0f2',
    groundHorizonColor: '#3b442d',
    fogColor: '#c6dced',
    fogDensity: 0.0042,
    sssColor: '#ffe89c',
    sssIntensity: 0.52,
    skyShadowTint: '#3a597c',
    cloudOpacity: 0.48,
    cloudShadowStrength: 0.28,
    mistDensity: 0.0032,
    mistHeightFalloff: 0.10,
    exposure: 1.02,
  },
  mist: {
    label: 'Mist',
    sunAzimuthDeg: 118,
    sunElevationDeg: 29,
    sunColor: '#ffe7c7',
    sunIntensity: 2.15,
    hemiSky: '#cddbdf',
    hemiGround: '#445044',
    hemiIntensity: 1.5,
    fillColor: '#c0d2d6',
    fillIntensity: 0.68,
    zenithColor: '#6d8794',
    horizonColor: '#d7dedc',
    groundHorizonColor: '#364037',
    fogColor: '#ced7d5',
    fogDensity: 0.014,
    sssColor: '#ffd99e',
    sssIntensity: 0.48,
    skyShadowTint: '#485c66',
    cloudOpacity: 0.85,
    cloudShadowStrength: 0.24,
    mistDensity: 0.015,
    mistHeightFalloff: 0.09,
    exposure: 1.04,
  },
};

export interface FoliageViewportProps {
  mode: 'tree' | 'nature' | 'stand';
  lod?: LodMesh | null;
  maps?: MaterialMaps | null;
  layers?: { bark: boolean; leaves: boolean };
  isTopdown?: boolean;
  opaqueFoliage?: boolean;
  naturePreview?: NaturePreview | null;
  standPreview?: StandPreview | null;
  standLod?: 0 | 1 | 2;
  grid: boolean;
  onReady: (controller: Viewport3DController) => void;
  onError: (error: Error) => void;
  children?: ReactNode;
}

function sunDirectionFromAngles(azimuthDeg: number, elevationDeg: number): THREE.Vector3 {
  const az = THREE.MathUtils.degToRad(azimuthDeg);
  const el = THREE.MathUtils.degToRad(elevationDeg);
  const cosEl = Math.cos(el);
  return new THREE.Vector3(Math.sin(az) * cosEl, Math.sin(el), Math.cos(az) * cosEl).normalize();
}

function createDataTexture(
  src: RgbaMap,
  srgb: boolean,
  wrapRepeat: boolean,
  maxAnisotropy: number,
): THREE.DataTexture {
  const copy = new Uint8Array(src.data.length);
  copy.set(src.data);
  const tex = new THREE.DataTexture(copy, src.width, src.height, THREE.RGBAFormat);
  tex.colorSpace = srgb ? THREE.SRGBColorSpace : THREE.NoColorSpace;
  tex.wrapS = wrapRepeat ? THREE.RepeatWrapping : THREE.ClampToEdgeWrapping;
  tex.wrapT = wrapRepeat ? THREE.RepeatWrapping : THREE.ClampToEdgeWrapping;
  tex.generateMipmaps = true;
  tex.minFilter = THREE.LinearMipmapLinearFilter;
  tex.magFilter = THREE.LinearFilter;
  tex.anisotropy = Math.min(16, Math.max(1, maxAnisotropy));
  tex.flipY = false;
  tex.needsUpdate = true;
  return tex;
}

function hash2d(ix: number, iy: number): number {
  let n = Math.imul(ix, 374761393) + Math.imul(iy, 668265263);
  n = Math.imul(n ^ (n >>> 13), 1274126177);
  return ((n ^ (n >>> 16)) >>> 0) / 4294967295;
}

function valueNoise2d(x: number, y: number): number {
  const ix = Math.floor(x);
  const iy = Math.floor(y);
  const fx = x - ix;
  const fy = y - iy;
  const ux = fx * fx * (3 - 2 * fx);
  const uy = fy * fy * (3 - 2 * fy);
  const a = hash2d(ix, iy);
  const b = hash2d(ix + 1, iy);
  const c = hash2d(ix, iy + 1);
  const d = hash2d(ix + 1, iy + 1);
  return a + (b - a) * ux + (c - a) * uy + (a - b - c + d) * ux * uy;
}

function fbm2d(x: number, y: number): number {
  return (
    valueNoise2d(x, y) * 0.52 +
    valueNoise2d(x * 2.07 + 13.1, y * 2.07 - 7.4) * 0.28 +
    valueNoise2d(x * 4.31 - 5.7, y * 4.31 + 19.3) * 0.14 +
    valueNoise2d(x * 9.13 + 3.2, y * 9.13 + 11.8) * 0.06
  );
}

function createPedestalTexture(maxAnisotropy: number): THREE.DataTexture {
  const res = 256;
  const data = new Uint8Array(res * res * 4);
  for (let y = 0; y < res; y++) {
    for (let x = 0; x < res; x++) {
      const u = (x + 0.5) / res - 0.5;
      const v = (y + 0.5) / res - 0.5;
      const r = Math.min(1, Math.hypot(u, v) * 2.0);
      const macro = fbm2d(u * 11.5 + 4.2, v * 11.5 - 2.8);
      const detail = fbm2d(u * 38.0 - 9.1, v * 38.0 + 6.4);
      const grain = hash2d(x * 3 + 7, y * 3 + 13) * 0.06 - 0.03;

      // Rich forest loam right around root flare transitioning into lush moss/clover turf
      const rootSoil = Math.max(0, 1 - r * 3.1) * (0.55 + 0.45 * macro);
      const mossPatch = Math.max(0, Math.min(1, (macro - 0.32) * 1.85)) * (1 - rootSoil * 0.7);
      // Match outer rim seamlessly to vista meadow (#4c5831 -> sRGB ~0.30, 0.345, 0.19)
      const rimT = Math.max(0, Math.min(1, (r - 0.55) / 0.45));
      const rimBlend = rimT * rimT * (3 - 2 * rimT);

      const loamR = 0.34 + 0.06 * detail;
      const loamG = 0.27 + 0.05 * detail;
      const loamB = 0.18 + 0.03 * detail;

      const turfR = 0.28 + 0.06 * detail;
      const turfG = 0.36 + 0.07 * detail;
      const turfB = 0.17 + 0.04 * detail;

      const mossR = 0.23 + 0.05 * detail;
      const mossG = 0.39 + 0.07 * detail;
      const mossB = 0.15 + 0.03 * detail;

      let cr = turfR * (1 - mossPatch) + mossR * mossPatch;
      let cg = turfG * (1 - mossPatch) + mossG * mossPatch;
      let cb = turfB * (1 - mossPatch) + mossB * mossPatch;

      cr = cr * (1 - rootSoil) + loamR * rootSoil;
      cg = cg * (1 - rootSoil) + loamG * rootSoil;
      cb = cb * (1 - rootSoil) + loamB * rootSoil;

      cr = (cr + grain * (1 - rimBlend)) * (1 - rimBlend) + (76 / 255) * rimBlend;
      cg = (cg + grain * (1 - rimBlend)) * (1 - rimBlend) + (88 / 255) * rimBlend;
      cb = (cb + grain * 0.6 * (1 - rimBlend)) * (1 - rimBlend) + (49 / 255) * rimBlend;

      const idx = (y * res + x) * 4;
      data[idx] = Math.round(Math.min(1, Math.max(0, cr)) * 255);
      data[idx + 1] = Math.round(Math.min(1, Math.max(0, cg)) * 255);
      data[idx + 2] = Math.round(Math.min(1, Math.max(0, cb)) * 255);
      data[idx + 3] = 255;
    }
  }
  return createDataTexture({ data, width: res, height: res }, true, false, maxAnisotropy);
}

function createSkyDome(
  sunDir: THREE.Vector3,
  mood: MoodConfig,
  uTime: { value: number },
  uWindDir: { value: THREE.Vector2 },
  uCloudOpacity: { value: number },
): {
  mesh: THREE.Mesh;
  uniforms: {
    uZenithColor: { value: THREE.Color };
    uHorizonColor: { value: THREE.Color };
    uGroundColor: { value: THREE.Color };
    uSunColor: { value: THREE.Color };
    uSunDir: { value: THREE.Vector3 };
    uTime: { value: number };
    uWindDir: { value: THREE.Vector2 };
    uCloudOpacity: { value: number };
  };
} {
  const uniforms = {
    uZenithColor: { value: new THREE.Color(mood.zenithColor) },
    uHorizonColor: { value: new THREE.Color(mood.horizonColor) },
    uGroundColor: { value: new THREE.Color(mood.groundHorizonColor) },
    uSunColor: { value: new THREE.Color(mood.sunColor) },
    uSunDir: { value: sunDir.clone() },
    uTime,
    uWindDir,
    uCloudOpacity,
  };
  const mat = new THREE.ShaderMaterial({
    side: THREE.BackSide,
    depthWrite: false,
    fog: false,
    uniforms,
    vertexShader: SKY_DOME_VERTEX_SHADER,
    fragmentShader: SKY_DOME_FRAGMENT_SHADER,
  });
  const geo = new THREE.SphereGeometry(860, 32, 20);
  const mesh = new THREE.Mesh(geo, mat);
  mesh.frustumCulled = false;
  mesh.renderOrder = -100;
  return { mesh, uniforms };
}

function applyGroundAtmosphere(
  mat: THREE.MeshStandardMaterial,
  shared: {
    uTime: { value: number };
    uWindDir: { value: THREE.Vector2 };
    uCloudShadowStrength: { value: number };
    uSunDir: { value: THREE.Vector3 };
    uSunColor: { value: THREE.Color };
    uHorizonColor: { value: THREE.Color };
    uMistDensity: { value: number };
    uMistHeightFalloff: { value: number };
  },
): void {
  mat.onBeforeCompile = (shader) => {
    shader.uniforms.uTime = shared.uTime;
    shader.uniforms.uWindDir = shared.uWindDir;
    shader.uniforms.uCloudShadowStrength = shared.uCloudShadowStrength;
    shader.uniforms.uSunDir = shared.uSunDir;
    shader.uniforms.uSunColor = shared.uSunColor;
    shader.uniforms.uHorizonColor = shared.uHorizonColor;
    shader.uniforms.uMistDensity = shared.uMistDensity;
    shader.uniforms.uMistHeightFalloff = shared.uMistHeightFalloff;

    shader.vertexShader = shader.vertexShader
      .replace(
        '#include <common>',
        `#include <common>
        varying vec3 vLookdevWorldPos;`,
      )
      .replace(
        '#include <worldpos_vertex>',
        `#include <worldpos_vertex>
        vLookdevWorldPos = (modelMatrix * vec4(transformed, 1.0)).xyz;`,
      );

    shader.fragmentShader = shader.fragmentShader
      .replace(
        '#include <common>',
        `#include <common>
        varying vec3 vLookdevWorldPos;
        uniform float uTime;
        uniform vec2 uWindDir;
        uniform float uCloudShadowStrength;
        uniform vec3 uSunDir;
        uniform vec3 uSunColor;
        uniform vec3 uHorizonColor;
        uniform float uMistDensity;
        uniform float uMistHeightFalloff;
        ${LOOKDEV_COMMON_GLSL}`,
      )
      .replace(
        '#include <opaque_fragment>',
        `float cShadow = midoriCloudShadow(vLookdevWorldPos.xz, uTime, uWindDir, uCloudShadowStrength);
        outgoingLight *= cShadow;
        outgoingLight = midoriAerialMist(
          outgoingLight,
          vLookdevWorldPos,
          cameraPosition,
          uSunDir,
          uHorizonColor,
          uSunColor,
          uMistDensity,
          uMistHeightFalloff
        );
        #include <opaque_fragment>`,
      );
  };
}

/**
 * Lightweight Ghost of Tsushima–style drifting sunlit wind motes / leaves.
 * Single InstancedMesh draw call synchronized with the shared wind direction.
 */
function createWindMotes(
  span: number,
  heightSpan: number,
  baseY: number,
  tintHex: string,
  shared: {
    uTime: { value: number };
    uWindStrength: { value: number };
    uWindDir: { value: THREE.Vector2 };
    uSubsurfaceColor: { value: THREE.Color };
  },
): THREE.InstancedMesh {
  const count = 42;
  const geo = new THREE.PlaneGeometry(0.085, 0.042);
  const seedAttr = new Float32Array(count * 4);
  for (let i = 0; i < count; i++) {
    seedAttr[i * 4] = (hash2d(i * 11 + 3, 29) - 0.5) * span;
    seedAttr[i * 4 + 1] = baseY + 0.35 + hash2d(i * 17 + 7, 53) * heightSpan;
    seedAttr[i * 4 + 2] = (hash2d(i * 23 + 13, 89) - 0.5) * span;
    seedAttr[i * 4 + 3] = hash2d(i * 31 + 5, 131);
  }
  geo.setAttribute('aMoteSeed', new THREE.InstancedBufferAttribute(seedAttr, 4));

  const mat = new THREE.MeshBasicMaterial({
    color: tintHex,
    transparent: true,
    opacity: 0.72,
    depthWrite: false,
    side: THREE.DoubleSide,
  });
  mat.onBeforeCompile = (shader) => {
    shader.uniforms.uTime = shared.uTime;
    shader.uniforms.uWindStrength = shared.uWindStrength;
    shader.uniforms.uWindDir = shared.uWindDir;
    shader.uniforms.uSubsurfaceColor = shared.uSubsurfaceColor;
    shader.uniforms.uSpan = { value: span };

    shader.vertexShader = shader.vertexShader
      .replace(
        '#include <common>',
        `#include <common>
        attribute vec4 aMoteSeed;
        uniform float uTime;
        uniform float uWindStrength;
        uniform vec2 uWindDir;
        uniform float uSpan;
        varying float vMoteAlpha;`,
      )
      .replace(
        '#include <begin_vertex>',
        `#include <begin_vertex>
        vec2 wDir = normalize(uWindDir + vec2(0.0001, 0.0));
        float ph = aMoteSeed.w * 6.28318;
        float speed = (1.35 + aMoteSeed.w * 1.45) * max(0.15, uWindStrength);
        vec2 driftXZ = aMoteSeed.xz + wDir * (uTime * speed);
        // Wrap smoothly inside the local lookdev volume
        vec2 wrappedXZ = mod(driftXZ + uSpan * 0.5, uSpan) - uSpan * 0.5;
        float bobY = sin(uTime * 1.6 + ph) * 0.32 - fract(uTime * 0.06 + aMoteSeed.w) * 0.45;
        float tumble = uTime * (2.2 + aMoteSeed.w * 2.5) + ph;
        float ct = cos(tumble);
        float st = sin(tumble);
        vec3 p = transformed;
        p = vec3(p.x * ct - p.y * st, p.x * st + p.y * ct, p.z);
        p = vec3(p.x, p.y * cos(tumble * 0.7) - p.z * sin(tumble * 0.7), p.y * sin(tumble * 0.7) + p.z * cos(tumble * 0.7));
        transformed = p + vec3(wrappedXZ.x, aMoteSeed.y + bobY, wrappedXZ.y);
        float edgeFade = 1.0 - smoothstep(uSpan * 0.36, uSpan * 0.5, max(abs(wrappedXZ.x), abs(wrappedXZ.y)));
        vMoteAlpha = edgeFade * smoothstep(0.05, 0.35, uWindStrength);`,
      );

    shader.fragmentShader = shader.fragmentShader
      .replace(
        '#include <common>',
        `#include <common>
        uniform vec3 uSubsurfaceColor;
        varying float vMoteAlpha;`,
      )
      .replace(
        '#include <dithering_fragment>',
        `gl_FragColor.rgb = mix(gl_FragColor.rgb, uSubsurfaceColor * 1.15, 0.45);
        gl_FragColor.a *= vMoteAlpha;
        if (gl_FragColor.a < 0.02) discard;
        #include <dithering_fragment>`,
      );
  };

  const mesh = new THREE.InstancedMesh(geo, mat, count);
  const ident = new THREE.Matrix4();
  for (let i = 0; i < count; i++) {
    mesh.setMatrixAt(i, ident);
  }
  mesh.instanceMatrix.needsUpdate = true;
  mesh.frustumCulled = false;
  return mesh;
}

function disposeGroup(group: THREE.Group): void {
  group.traverse((obj) => {
    if (obj instanceof THREE.Mesh || obj instanceof THREE.LineSegments) {
      obj.geometry.dispose();
      const mats = Array.isArray(obj.material) ? obj.material : [obj.material];
      for (const m of mats) {
        if (m && typeof m === 'object') {
          const std = m as THREE.MeshStandardMaterial;
          std.map?.dispose();
          std.normalMap?.dispose();
          const extras = std.userData?.extraTextures as THREE.Texture[] | undefined;
          if (extras) {
            for (const tex of extras) tex.dispose();
          }
          m.dispose();
        }
      }
    }
  });
  group.clear();
}

export function FoliageViewport({
  mode,
  lod,
  maps,
  layers = { bark: true, leaves: true },
  isTopdown = false,
  opaqueFoliage = false,
  naturePreview,
  standPreview,
  standLod = 0,
  grid,
  onReady,
  onError,
  children,
}: FoliageViewportProps) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const [mood, setMood] = useState<LightingMood>('tsushima');
  const [cameraPreset, setCameraPreset] = useState<CameraAnglePreset>('hero');
  const [windOn, setWindOn] = useState(true);
  const [cloudsOn, setCloudsOn] = useState(true);

  const windEnabledRef = useRef(true);
  windEnabledRef.current = windOn;

  const fitFnRef = useRef<((presetOverride?: CameraAnglePreset) => void) | null>(null);

  const sharedUniformsRef = useRef({
    uTime: { value: 0 },
    uWindStrength: { value: 1 },
    uWindDir: { value: new THREE.Vector2(Math.sin(THREE.MathUtils.degToRad(38)), Math.cos(THREE.MathUtils.degToRad(38))).normalize() },
    uSunDir: { value: sunDirectionFromAngles(MOODS.tsushima.sunAzimuthDeg, MOODS.tsushima.sunElevationDeg) },
    uSunColor: { value: new THREE.Color(MOODS.tsushima.sunColor) },
    uHorizonColor: { value: new THREE.Color(MOODS.tsushima.horizonColor) },
    uSubsurfaceColor: { value: new THREE.Color(MOODS.tsushima.sssColor) },
    uSubsurfaceIntensity: { value: MOODS.tsushima.sssIntensity },
    uSkyShadowTint: { value: new THREE.Color(MOODS.tsushima.skyShadowTint) },
    uCloudOpacity: { value: MOODS.tsushima.cloudOpacity },
    uCloudShadowStrength: { value: MOODS.tsushima.cloudShadowStrength },
    uMistDensity: { value: MOODS.tsushima.mistDensity },
    uMistHeightFalloff: { value: MOODS.tsushima.mistHeightFalloff },
  });

  const sceneRefs = useRef<{
    renderer: THREE.WebGLRenderer;
    scene: THREE.Scene;
    camera: THREE.PerspectiveCamera;
    controls: OrbitControls;
    contentGroup: THREE.Group;
    gridGroup: THREE.Group;
    sunLight: THREE.DirectionalLight;
    hemiLight: THREE.HemisphereLight;
    fillLight: THREE.DirectionalLight;
    fog: THREE.FogExp2;
    skyUniforms: ReturnType<typeof createSkyDome>['uniforms'];
    sceneBounds: { center: THREE.Vector3; size: THREE.Vector3; isNature: boolean; tileSize: number; isTopdown: boolean };
  } | null>(null);

  const applyCameraPreset = useCallback((preset: CameraAnglePreset) => {
    const ctx = sceneRefs.current;
    if (!ctx) return;
    const { camera, controls, sceneBounds } = ctx;
    const { center, size, isNature, tileSize, isTopdown: topdown } = sceneBounds;

    if (isNature) {
      const half = Math.max(4, tileSize * 0.5);
      if (preset === 'hero') {
        if (tileSize >= 40) {
          // Volumetric stand: sweeping low-oblique bushland vista gazing along the edge into multi-stratum canopy
          const target = new THREE.Vector3(0, center.y + Math.min(4.5, size.y * 0.25), -half * 0.14);
          const camPos = new THREE.Vector3(half * 0.42, center.y + Math.max(4.5, size.y * 0.32), half * 0.96);
          camera.position.copy(camPos);
          controls.target.copy(target);
        } else {
          // Immersive Ghost of Tsushima rider-height vista gazing across swaying plumes toward the horizon
          const target = new THREE.Vector3(0, center.y + 0.64, -half * 0.16);
          const camPos = new THREE.Vector3(-half * 0.42, center.y + 1.94, half * 0.68);
          camera.position.copy(camPos);
          controls.target.copy(target);
        }
      } else {
        const dist = tileSize * 0.98;
        camera.position.set(-dist * 0.58, center.y + dist * 0.64, dist * 0.72);
        controls.target.set(0, center.y + 0.2, 0);
      }
    } else {
      const height = Math.max(0.45, size.y);
      const radius = Math.max(0.38, Math.max(size.x, size.z) * 0.5);
      const halfV = THREE.MathUtils.degToRad(camera.fov * 0.5);
      const safeAspect = Math.max(0.38, camera.aspect || 1);
      const halfH = Math.atan(Math.tan(halfV) * safeAspect);
      const fitDistV = (height * 0.56) / Math.tan(halfV);
      const fitDistH = (radius * 1.14) / Math.tan(halfH);
      const baseDist = Math.max(fitDistV, fitDistH);
      const isCompact = size.y < 2.2;

      if (topdown) {
        // Distinct isometric ARPG Hero (46 deg) vs steep tactical RTS Overview (74 deg) on sunlit 3/4 side
        const elev = THREE.MathUtils.degToRad(preset === 'overview' ? 74 : 46);
        const dist = baseDist * (preset === 'overview' ? 1.16 : 1.14);
        camera.position.set(
          center.x + dist * Math.cos(elev) * 0.60,
          center.y + dist * Math.sin(elev),
          center.z + dist * Math.cos(elev) * 0.80,
        );
        controls.target.set(center.x, center.y - height * 0.03, center.z);
      } else if (preset === 'overview') {
        const elev = THREE.MathUtils.degToRad(isCompact ? 38 : 34);
        const dist = baseDist * 1.18;
        const sideSign = isCompact ? 1 : -1;
        camera.position.set(
          center.x + sideSign * dist * Math.cos(elev) * 0.58,
          center.y + dist * Math.sin(elev),
          center.z + dist * Math.cos(elev) * 0.82,
        );
        controls.target.set(center.x, center.y - height * 0.04, center.z);
      } else if (isCompact) {
        // Sunlit 3/4 terrace / garden-eye framing for hedges, topiary, floral planters, and potted plants
        const elev = THREE.MathUtils.degToRad(21);
        const dist = baseDist * 1.14;
        camera.position.set(
          center.x + dist * Math.cos(elev) * 0.56,
          center.y + dist * Math.sin(elev),
          center.z + dist * Math.cos(elev) * 0.83,
        );
        controls.target.set(center.x, center.y - height * 0.02, center.z);
      } else {
        // Hero upward-gazing tree portrait framing root buttresses, turf carpet, and sunlit crown pads
        const elev = THREE.MathUtils.degToRad(11.5);
        const dist = baseDist * 1.08;
        camera.position.set(
          center.x - dist * Math.cos(elev) * 0.54,
          Math.max(0.55, center.y - height * 0.14 + dist * Math.sin(elev)),
          center.z + dist * Math.cos(elev) * 0.84,
        );
        controls.target.set(center.x, center.y - height * 0.02, center.z);
      }
    }
    camera.near = 0.08;
    camera.far = 1100;
    camera.updateProjectionMatrix();
    controls.update();
  }, []);

  fitFnRef.current = (presetOverride?: CameraAnglePreset) => {
    applyCameraPreset(presetOverride ?? cameraPreset);
  };

  // Mount WebGLRenderer, SkyDome, Lights, OrbitControls, and Animation Loop once
  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;

    let renderer: THREE.WebGLRenderer;
    try {
      renderer = new THREE.WebGLRenderer({
        antialias: true,
        powerPreference: 'high-performance',
      });
    } catch (err) {
      onError(err instanceof Error ? err : new Error(String(err)));
      return;
    }

    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    renderer.toneMapping = THREE.AgXToneMapping;
    renderer.toneMappingExposure = MOODS.tsushima.exposure;
    renderer.shadowMap.enabled = true;
    renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    renderer.domElement.style.display = 'block';
    renderer.domElement.style.width = '100%';
    renderer.domElement.style.height = '100%';
    host.insertBefore(renderer.domElement, host.firstChild);

    const scene = new THREE.Scene();
    const initialMood = MOODS.tsushima;
    const fog = new THREE.FogExp2(initialMood.fogColor, initialMood.fogDensity);
    scene.fog = fog;

    const camera = new THREE.PerspectiveCamera(44, 1, 0.08, 1100);
    camera.position.set(-4, 3.2, 8);

    const controls = new OrbitControls(camera, renderer.domElement);
    controls.enableDamping = true;
    controls.dampingFactor = 0.07;
    controls.maxPolarAngle = Math.PI * 0.495;
    controls.minDistance = 0.35;
    controls.maxDistance = 180;

    const sunDir = sunDirectionFromAngles(initialMood.sunAzimuthDeg, initialMood.sunElevationDeg);
    const sky = createSkyDome(
      sunDir,
      initialMood,
      sharedUniformsRef.current.uTime,
      sharedUniformsRef.current.uWindDir,
      sharedUniformsRef.current.uCloudOpacity,
    );
    scene.add(sky.mesh);

    const hemiLight = new THREE.HemisphereLight(
      initialMood.hemiSky,
      initialMood.hemiGround,
      initialMood.hemiIntensity,
    );
    scene.add(hemiLight);

    const sunLight = new THREE.DirectionalLight(initialMood.sunColor, initialMood.sunIntensity);
    sunLight.position.copy(sunDir).multiplyScalar(32);
    sunLight.castShadow = true;
    sunLight.shadow.mapSize.set(2048, 2048);
    sunLight.shadow.bias = -0.0005;
    sunLight.shadow.normalBias = 0.022;
    sunLight.shadow.camera.near = 1;
    sunLight.shadow.camera.far = 110;
    scene.add(sunLight);
    scene.add(sunLight.target);

    const fillLight = new THREE.DirectionalLight(initialMood.fillColor, initialMood.fillIntensity);
    fillLight.position.set(-sunDir.x * 20, 12, -sunDir.z * 20);
    scene.add(fillLight);

    const contentGroup = new THREE.Group();
    const gridGroup = new THREE.Group();
    scene.add(contentGroup);
    scene.add(gridGroup);

    const syncSize = () => {
      const rect = host.getBoundingClientRect();
      const w = Math.max(1, Math.floor(rect.width));
      const h = Math.max(1, Math.floor(rect.height));
      renderer.setSize(w, h, false);
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
    };
    syncSize();

    const resizeObs = new ResizeObserver(syncSize);
    resizeObs.observe(host);

    sceneRefs.current = {
      renderer,
      scene,
      camera,
      controls,
      contentGroup,
      gridGroup,
      sunLight,
      hemiLight,
      fillLight,
      fog,
      skyUniforms: sky.uniforms,
      sceneBounds: {
        center: new THREE.Vector3(0, 3, 0),
        size: new THREE.Vector3(4, 6, 4),
        isNature: mode === 'nature',
        tileSize: 24,
        isTopdown,
      },
    };

    const controller: Viewport3DController = {
      updateMeshes: () => {},
      setSelection: () => {},
      fitAll: () => fitFnRef.current?.(),
      fitSelection: () => fitFnRef.current?.(),
      setCamera: () => {},
      setGizmo: () => {},
      dispose: () => {},
    };
    onReady(controller);

    let rafId = 0;
    const startMs = performance.now();
    const tick = () => {
      rafId = requestAnimationFrame(tick);
      const elapsed = (performance.now() - startMs) * 0.001;
      sharedUniformsRef.current.uTime.value = elapsed;
      const targetWind = windEnabledRef.current ? 1 : 0;
      sharedUniformsRef.current.uWindStrength.value +=
        (targetWind - sharedUniformsRef.current.uWindStrength.value) * 0.08;
      controls.update();
      sky.mesh.position.copy(camera.position);
      renderer.render(scene, camera);
    };
    rafId = requestAnimationFrame(tick);

    return () => {
      cancelAnimationFrame(rafId);
      resizeObs.disconnect();
      controls.dispose();
      disposeGroup(contentGroup);
      disposeGroup(gridGroup);
      sky.mesh.geometry.dispose();
      (sky.mesh.material as THREE.Material).dispose();
      renderer.dispose();
      renderer.domElement.remove();
      sceneRefs.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Update Lighting Mood & Cloud Shadows
  useEffect(() => {
    const ctx = sceneRefs.current;
    if (!ctx) return;
    const cfg = MOODS[mood];
    const sunDir = sunDirectionFromAngles(cfg.sunAzimuthDeg, cfg.sunElevationDeg);

    sharedUniformsRef.current.uSunDir.value.copy(sunDir);
    sharedUniformsRef.current.uSunColor.value.set(cfg.sunColor);
    sharedUniformsRef.current.uHorizonColor.value.set(cfg.horizonColor);
    sharedUniformsRef.current.uSubsurfaceColor.value.set(cfg.sssColor);
    sharedUniformsRef.current.uSubsurfaceIntensity.value = cfg.sssIntensity;
    sharedUniformsRef.current.uSkyShadowTint.value.set(cfg.skyShadowTint);
    sharedUniformsRef.current.uCloudOpacity.value = cloudsOn ? cfg.cloudOpacity : 0;
    sharedUniformsRef.current.uCloudShadowStrength.value = cloudsOn ? cfg.cloudShadowStrength : 0;
    sharedUniformsRef.current.uMistDensity.value = cfg.mistDensity;
    sharedUniformsRef.current.uMistHeightFalloff.value = cfg.mistHeightFalloff;

    ctx.renderer.toneMappingExposure = cfg.exposure;
    ctx.sunLight.color.set(cfg.sunColor);
    ctx.sunLight.intensity = cfg.sunIntensity;
    const shadowDist = ctx.sceneBounds.isNature ? ctx.sceneBounds.tileSize * 1.45 : 28;
    ctx.sunLight.position.copy(ctx.sceneBounds.center).addScaledVector(sunDir, shadowDist);
    ctx.sunLight.target.position.copy(ctx.sceneBounds.center);
    ctx.sunLight.target.updateMatrixWorld();

    ctx.hemiLight.color.set(cfg.hemiSky);
    ctx.hemiLight.groundColor.set(cfg.hemiGround);
    ctx.hemiLight.intensity = cfg.hemiIntensity;

    ctx.fillLight.color.set(cfg.fillColor);
    ctx.fillLight.intensity = cfg.fillIntensity;
    ctx.fillLight.position.set(-sunDir.x * 24, 14, -sunDir.z * 24);

    ctx.fog.color.set(cfg.fogColor);
    ctx.fog.density = cfg.fogDensity;

    ctx.skyUniforms.uZenithColor.value.set(cfg.zenithColor);
    ctx.skyUniforms.uHorizonColor.value.set(cfg.horizonColor);
    ctx.skyUniforms.uGroundColor.value.set(cfg.groundHorizonColor);
    ctx.skyUniforms.uSunColor.value.set(cfg.sunColor);
    ctx.skyUniforms.uSunDir.value.copy(sunDir);
  }, [mood, cloudsOn]);

  // Toggle optional reference scale grid
  useEffect(() => {
    const ctx = sceneRefs.current;
    if (!ctx) return;
    disposeGroup(ctx.gridGroup);
    if (!grid) return;
    const extent = ctx.sceneBounds.isNature ? Math.max(16, ctx.sceneBounds.tileSize) : 16;
    const helper = new THREE.GridHelper(extent, Math.round(extent), 0x7c8578, 0x525a4e);
    helper.position.y = 0.006;
    const mat = helper.material as THREE.LineBasicMaterial;
    mat.transparent = true;
    mat.opacity = ctx.sceneBounds.isNature ? 0.14 : 0.22;
    mat.depthWrite = false;
    ctx.gridGroup.add(helper);
  }, [grid, mode, lod, naturePreview]);

  // Build Tree or Nature Scene Content
  useEffect(() => {
    const ctx = sceneRefs.current;
    if (!ctx) return;
    disposeGroup(ctx.contentGroup);

    const maxAniso = ctx.renderer.capabilities.getMaxAnisotropy();
    const shared = sharedUniformsRef.current;

    if (mode === 'tree') {
      if (!lod || lod.vertices.positions.length < 9) return;

      const positions = Float32Array.from(lod.vertices.positions);
      const normals = Float32Array.from(lod.vertices.normals);
      const uvs = lod.vertices.uvs.length > 0 ? Float32Array.from(lod.vertices.uvs) : null;
      const rawColors = lod.vertices.colors;
      const vCount = positions.length / 3;

      const box = new THREE.Box3();
      for (let i = 0; i < positions.length; i += 3) {
        box.expandByPoint(new THREE.Vector3(positions[i], positions[i + 1], positions[i + 2]));
      }
      const center = box.getCenter(new THREE.Vector3());
      const size = box.getSize(new THREE.Vector3());
      const groundY = box.min.y < -0.08 ? box.min.y - 0.18 : 0;
      const minY = Math.min(groundY, box.min.y);
      const treeHeight = Math.max(0.5, box.max.y - minY);
      const pedRadius = Math.max(2.0, Math.max(size.x, size.z) * 0.72);

      // Compute ground-contact footprint so turf tufts never poke up inside hedges or planters
      let footMinX = Infinity;
      let footMaxX = -Infinity;
      let footMinZ = Infinity;
      let footMaxZ = -Infinity;
      for (let i = 0; i < positions.length; i += 3) {
        if (positions[i + 1] <= groundY + 0.42) {
          if (positions[i] < footMinX) footMinX = positions[i];
          if (positions[i] > footMaxX) footMaxX = positions[i];
          if (positions[i + 2] < footMinZ) footMinZ = positions[i + 2];
          if (positions[i + 2] > footMaxZ) footMaxZ = positions[i + 2];
        }
      }

      // Update shadow frustum tightly around tree + ground shadow throw
      const shadowSpan = Math.max(pedRadius * 1.45, treeHeight * 0.95);
      ctx.sunLight.shadow.camera.left = -shadowSpan;
      ctx.sunLight.shadow.camera.right = shadowSpan;
      ctx.sunLight.shadow.camera.top = shadowSpan;
      ctx.sunLight.shadow.camera.bottom = -shadowSpan;
      ctx.sunLight.shadow.camera.near = 0.5;
      ctx.sunLight.shadow.camera.far = shadowSpan * 4.5;
      ctx.sunLight.shadow.camera.updateProjectionMatrix();
      ctx.sunLight.position.copy(center).addScaledVector(shared.uSunDir.value, shadowSpan * 2.1);
      ctx.sunLight.target.position.copy(center);
      ctx.sunLight.target.updateMatrixWorld();

      // Circular polar mossy earth mound meeting root buttresses at y=0 and blending seamlessly into vista
      const discR = pedRadius * 1.18;
      const moundHeightAt = (x: number, z: number) => {
        const rf = Math.min(1, Math.hypot(x, z) / discR);
        const sm = rf * rf * (3 - 2 * rf);
        const fade = Math.max(0, 1 - Math.max(0, (rf - 0.55) / 0.45));
        const mu = (fbm2d(x * 0.65 + 3.1, z * 0.65 - 1.9) - 0.5) * 0.028 * fade * fade;
        return 0.004 * (1 - sm) - 0.068 * sm + mu;
      };
      const rings = 24;
      const sectors = 64;
      const dPos: number[] = [0, moundHeightAt(0, 0), 0];
      const dUv: number[] = [0.5, 0.5];
      const dIdx: number[] = [];
      for (let ri = 1; ri <= rings; ri++) {
        const rr = (ri / rings) * discR;
        for (let si = 0; si < sectors; si++) {
          const ang = (si / sectors) * Math.PI * 2;
          const px = Math.cos(ang) * rr;
          const pz = Math.sin(ang) * rr;
          dPos.push(px, ri === rings ? -0.068 : moundHeightAt(px, pz), pz);
          dUv.push(0.5 + px / (discR * 2), 0.5 + pz / (discR * 2));
        }
      }
      for (let si = 0; si < sectors; si++) {
        const nxt = (si + 1) % sectors;
        dIdx.push(0, 1 + nxt, 1 + si);
      }
      for (let ri = 1; ri < rings; ri++) {
        const r0 = 1 + (ri - 1) * sectors;
        const r1 = 1 + ri * sectors;
        for (let si = 0; si < sectors; si++) {
          const nxt = (si + 1) % sectors;
          dIdx.push(r0 + si, r0 + nxt, r1 + nxt, r0 + si, r1 + nxt, r1 + si);
        }
      }
      const pedGeo = new THREE.BufferGeometry();
      pedGeo.setAttribute('position', new THREE.Float32BufferAttribute(dPos, 3));
      pedGeo.setAttribute('uv', new THREE.Float32BufferAttribute(dUv, 2));
      pedGeo.setIndex(dIdx);
      pedGeo.computeVertexNormals();
      // Force outer ring normals to pure +Y so lighting matches vista ground 100% seamlessly
      const pedNrm = pedGeo.attributes.normal;
      const outerStart = 1 + (rings - 1) * sectors;
      for (let i = outerStart; i < pedNrm.count; i++) {
        pedNrm.setXYZ(i, 0, 1, 0);
      }
      const pedMat = new THREE.MeshStandardMaterial({
        map: createPedestalTexture(maxAniso),
        roughness: 0.96,
        metalness: 0.0,
      });
      applyGroundAtmosphere(pedMat, shared);
      const pedestal = new THREE.Mesh(pedGeo, pedMat);
      pedestal.position.set(0, groundY, 0);
      pedestal.receiveShadow = true;
      ctx.contentGroup.add(pedestal);

      // Wide sunlit landscape ground plane under horizon haze
      const vistaGeo = new THREE.CircleGeometry(700, 56);
      vistaGeo.rotateX(-Math.PI / 2);
      const vistaMat = new THREE.MeshStandardMaterial({
        color: '#4c5831',
        roughness: 0.96,
        metalness: 0.0,
      });
      applyGroundAtmosphere(vistaMat, shared);
      const vista = new THREE.Mesh(vistaGeo, vistaMat);
      vista.position.set(0, groundY - 0.0685, 0);
      vista.receiveShadow = true;
      ctx.contentGroup.add(vista);

      // Subtle Ghost of Tsushima drifting wind motes around full-scale trees
      if (treeHeight >= 2.2) {
        const motes = createWindMotes(
          Math.max(10, pedRadius * 2.4),
          Math.max(4, treeHeight * 0.85),
          groundY,
          '#e8d59a',
          shared,
        );
        ctx.contentGroup.add(motes);
      }

      // Grounding 5-blade grass tussocks & fallen species leaves around root flare (scaled for shrubs & trees)
      {
        const turfScale = Math.min(1.0, Math.max(0.45, treeHeight / 3.8));
        // 5-blade arched mini-tussock prototype (30 tris per tuft)
        const bPos: number[] = [];
        const bNrm: number[] = [];
        const bCol: number[] = [];
        const bIdx: number[] = [];
        const segs = 3;
        const bladesPerTuft = 5;
        for (let b = 0; b < bladesPerTuft; b++) {
          const bYaw = (b / bladesPerTuft) * Math.PI * 2 + 0.37 * b;
          const sinY = Math.sin(bYaw);
          const cosY = Math.cos(bYaw);
          const bScaleH = (0.78 + 0.11 * (b % 3)) * turfScale;
          const archOut = (0.14 + 0.03 * (b % 2)) * turfScale;
          const baseV = (bPos.length / 3);
          for (let s = 0; s <= segs; s++) {
            const t = s / segs;
            const hw = 0.015 * turfScale * (1 - 0.88 * t * t);
            const ly = 0.28 * bScaleH * (t - 0.18 * t * t);
            const lz = archOut * t * t + 0.018 * (1 - t);
            const lx0 = -hw * cosY + lz * sinY;
            const lz0 = hw * sinY + lz * cosY;
            const lx1 = hw * cosY + lz * sinY;
            const lz1 = -hw * sinY + lz * cosY;
            bPos.push(lx0, ly, lz0, lx1, ly, lz1);
            bNrm.push(-0.25 * cosY, 0.90, 0.25 * sinY, 0.25 * cosY, 0.90, -0.25 * sinY);
            const rCol = 0.19 + 0.34 * t;
            const gCol = 0.30 + 0.40 * t;
            const bC = 0.11 + 0.14 * t;
            bCol.push(rCol, gCol, bC, rCol, gCol, bC);
            if (s < segs) {
              const k = baseV + s * 2;
              bIdx.push(k, k + 1, k + 3, k, k + 3, k + 2);
            }
          }
        }
        const bladeGeo = new THREE.BufferGeometry();
        bladeGeo.setAttribute('position', new THREE.Float32BufferAttribute(bPos, 3));
        bladeGeo.setAttribute('normal', new THREE.Float32BufferAttribute(bNrm, 3));
        bladeGeo.setAttribute('color', new THREE.Float32BufferAttribute(bCol, 3));
        bladeGeo.setIndex(bIdx);

        const bladeMat = new THREE.MeshStandardMaterial({
          vertexColors: true,
          side: THREE.DoubleSide,
          roughness: 0.74,
          metalness: 0.0,
        });
        bladeMat.onBeforeCompile = (shader) => {
          shader.uniforms.uTime = shared.uTime;
          shader.uniforms.uWindStrength = shared.uWindStrength;
          shader.vertexShader = shader.vertexShader
            .replace(
              '#include <common>',
              `#include <common>
              uniform float uTime;
              uniform float uWindStrength;`,
            )
            .replace(
              '#include <begin_vertex>',
              `#include <begin_vertex>
              float tipT = clamp(transformed.y * 3.2, 0.0, 1.0);
              #ifdef USE_INSTANCING
              vec3 bOrig = vec3(instanceMatrix[3][0], instanceMatrix[3][1], instanceMatrix[3][2]);
              #else
              vec3 bOrig = vec3(0.0);
              #endif
              float gSway = sin(uTime * 2.1 + bOrig.x * 0.9 + bOrig.z * 0.8) * 0.065 * tipT * tipT * uWindStrength;
              transformed.x += gSway;
              transformed.z += gSway * 0.7;`,
            );
        };

        const tuftCount = 105;
        const grassInst = new THREE.InstancedMesh(bladeGeo, bladeMat, tuftCount);
        const dummyG = new THREE.Object3D();
        const innerR = Math.max(0.24, Math.min(0.72, Math.max(size.x, size.z) * 0.052));
        let placedTufts = 0;
        for (let i = 0; i < tuftCount; i++) {
          const h1 = hash2d(i * 7 + 11, 31);
          const h2 = hash2d(i * 13 + 5, 97);
          const h3 = hash2d(i * 19 + 3, 53);
          const ang = h1 * Math.PI * 2;
          const dist = innerR + Math.pow(h2, 0.72) * (pedRadius * 0.78 - innerR);
          const gx = Math.cos(ang) * dist;
          const gz = Math.sin(ang) * dist;
          if (
            gx > footMinX - 0.12 &&
            gx < footMaxX + 0.12 &&
            gz > footMinZ - 0.12 &&
            gz < footMaxZ + 0.12
          ) {
            continue;
          }
          dummyG.position.set(gx, groundY + moundHeightAt(gx, gz) - 0.012, gz);
          dummyG.rotation.set(0, h3 * Math.PI * 2, 0);
          const sH = (0.72 + 0.68 * h1) * (1 - 0.35 * (dist / pedRadius));
          dummyG.scale.set(0.88 + 0.36 * h2, Math.max(0.38, sH), 0.88 + 0.36 * h2);
          dummyG.updateMatrix();
          grassInst.setMatrixAt(placedTufts++, dummyG.matrix);
        }
        grassInst.count = placedTufts;
        grassInst.instanceMatrix.needsUpdate = true;
        grassInst.receiveShadow = true;
        ctx.contentGroup.add(grassInst);

        // Fallen leaf carpet under full-scale deciduous / broadleaf / needle crowns (skip manicured hedges & planters)
        if (maps?.leaf_card.rgba && layers.leaves && size.y >= 2.4 && groundY >= -0.02) {
          const flGeo = new THREE.PlaneGeometry(0.28, 0.28);
          flGeo.rotateX(-Math.PI / 2);
          const flMat = new THREE.MeshStandardMaterial({
            map: createDataTexture(maps.leaf_card.rgba, true, false, maxAniso),
            alphaTest: 0.36,
            side: THREE.DoubleSide,
            roughness: 0.82,
            metalness: 0.0,
          });
          const fallenCount = 48;
          const fallenInst = new THREE.InstancedMesh(flGeo, flMat, fallenCount);
          const flCol = new THREE.Color();
          for (let i = 0; i < fallenCount; i++) {
            const h1 = hash2d(i * 23 + 17, 71);
            const h2 = hash2d(i * 29 + 9, 113);
            const h3 = hash2d(i * 37 + 3, 149);
            const ang = h1 * Math.PI * 2;
            const dist = innerR * 1.15 + Math.pow(h2, 0.82) * (pedRadius * 0.74 - innerR);
            const lx = Math.cos(ang) * dist;
            const lz = Math.sin(ang) * dist;
            dummyG.position.set(lx, moundHeightAt(lx, lz) + 0.012, lz);
            dummyG.rotation.set((h1 - 0.5) * 0.16, h3 * Math.PI * 2, (h2 - 0.5) * 0.16);
            const sc = (0.75 + 0.65 * h3) * turfScale;
            dummyG.scale.set(sc, sc, sc);
            dummyG.updateMatrix();
            fallenInst.setMatrixAt(i, dummyG.matrix);
            const warm = 0.82 + 0.24 * h1;
            flCol.setRGB(warm * 1.04, warm * 0.96, warm * 0.86);
            fallenInst.setColorAt(i, flCol);
          }
          fallenInst.instanceMatrix.needsUpdate = true;
          if (fallenInst.instanceColor) fallenInst.instanceColor.needsUpdate = true;
          fallenInst.receiveShadow = true;
          ctx.contentGroup.add(fallenInst);
        }
      }

      const ranges =
        lod.submeshes.length > 0
          ? lod.submeshes
          : [{ index_start: 0, index_count: lod.indices.length, material: 'bark' as const }];

      for (const sub of ranges) {
        if (sub.index_count === 0) continue;
        const isBark = sub.material === 'bark' || sub.material === 'upper_bark';
        const isUpperBark = sub.material === 'upper_bark';
        if (isBark && !layers.bark) continue;
        if (!isBark && !layers.leaves) continue;

        const subIndices = Uint32Array.from(
          lod.indices.slice(sub.index_start, sub.index_start + sub.index_count),
        );
        const geo = new THREE.BufferGeometry();
        geo.setAttribute('position', new THREE.BufferAttribute(positions, 3));
        geo.setAttribute('normal', new THREE.BufferAttribute(normals, 3));
        if (uvs) geo.setAttribute('uv', new THREE.BufferAttribute(uvs, 2));
        geo.setIndex(new THREE.BufferAttribute(subIndices, 1));

        if (isBark) {
          const lastIdx = subIndices.length > 0 ? subIndices[subIndices.length - 1] : 0;
          const hasBarkTintAo =
            opaqueFoliage ||
            (rawColors.length === vCount * 4 &&
              rawColors[lastIdx * 4 + 3] > 0.95 &&
              rawColors[lastIdx * 4 + 1] > 0.35);
          if (hasBarkTintAo) {
            const rgb = new Float32Array(vCount * 3);
            for (let v = 0; v < vCount; v++) {
              rgb[v * 3] = rawColors[v * 4];
              rgb[v * 3 + 1] = rawColors[v * 4 + 1];
              rgb[v * 3 + 2] = rawColors[v * 4 + 2];
            }
            geo.setAttribute('color', new THREE.BufferAttribute(rgb, 3));
          }

          const rawUv2 = lod.vertices.uv2s;
          const barkUv2 =
            rawUv2 && rawUv2.length === vCount * 2
              ? Float32Array.from(rawUv2)
              : new Float32Array(vCount * 2);
          geo.setAttribute('aBarkUv2', new THREE.BufferAttribute(barkUv2, 2));

          const barkAlbedoMap = opaqueFoliage
            ? undefined
            : isUpperBark
              ? maps?.upper_bark_albedo ?? maps?.bark_albedo
              : maps?.bark_albedo;
          const barkNormalMap = isUpperBark ? maps?.upper_bark_normal ?? maps?.bark_normal : maps?.bark_normal;
          const barkMat = new THREE.MeshStandardMaterial({
            color: opaqueFoliage || barkAlbedoMap ? '#ffffff' : isUpperBark ? '#b8b0a2' : '#6c5138',
            vertexColors: opaqueFoliage || hasBarkTintAo,
            roughness: isUpperBark ? 0.78 : 0.88,
            metalness: 0.0,
          });
          if (barkAlbedoMap) {
            barkMat.map = createDataTexture(barkAlbedoMap.rgba, true, true, maxAniso);
          }
          if (barkNormalMap) {
            barkMat.normalMap = createDataTexture(barkNormalMap.rgba, false, true, maxAniso);
            barkMat.normalScale = new THREE.Vector2(isUpperBark ? 1.1 : 1.55, isUpperBark ? 1.1 : 1.55);
          }
          const barkCoatingTex = maps?.bark_coating
            ? createDataTexture(maps.bark_coating.rgba, false, true, maxAniso)
            : null;
          if (barkCoatingTex) {
            barkMat.userData.extraTextures = [barkCoatingTex];
          }
          barkMat.onBeforeCompile = (shader) => {
            shader.uniforms.uTime = shared.uTime;
            shader.uniforms.uWindStrength = shared.uWindStrength;
            shader.uniforms.uWindDir = shared.uWindDir;
            shader.uniforms.uCloudShadowStrength = shared.uCloudShadowStrength;
            shader.uniforms.uSunDir = shared.uSunDir;
            shader.uniforms.uSunColor = shared.uSunColor;
            shader.uniforms.uHorizonColor = shared.uHorizonColor;
            shader.uniforms.uSkyShadowTint = shared.uSkyShadowTint;
            shader.uniforms.uMistDensity = shared.uMistDensity;
            shader.uniforms.uMistHeightFalloff = shared.uMistHeightFalloff;
            shader.uniforms.uTreeHeight = { value: treeHeight };
            shader.uniforms.uTreeMinY = { value: minY };
            shader.uniforms.uHasBarkCoating = { value: barkCoatingTex ? 1.0 : 0.0 };
            shader.uniforms.uBarkCoatingMap = { value: barkCoatingTex };
            shader.vertexShader = shader.vertexShader
              .replace(
                '#include <common>',
                `#include <common>
                attribute vec2 aBarkUv2;
                uniform float uTime;
                uniform float uWindStrength;
                uniform vec2 uWindDir;
                uniform float uTreeHeight;
                uniform float uTreeMinY;
                varying float vBarkRootAo;
                varying float vBarkDepth;
                varying vec3 vBarkPos;
                varying vec3 vBarkObjNormal;
                varying vec3 vLookdevWorldPos;
                varying vec2 vBarkCoatUv;
                ${LOOKDEV_COMMON_GLSL}`,
              )
              .replace(
                '#include <begin_vertex>',
                `#include <begin_vertex>
                vBarkPos = transformed;
                vBarkObjNormal = normalize(normal);
                vBarkDepth = aBarkUv2.x;
                #if defined( USE_UV ) || defined( USE_MAP )
                vBarkCoatUv = uv;
                #else
                vBarkCoatUv = vec2(0.0);
                #endif
                float hNorm = clamp((transformed.y - uTreeMinY) / max(uTreeHeight, 0.5), 0.0, 1.0);
                vBarkRootAo = mix(0.76, 1.0, smoothstep(0.0, 0.14, hNorm));
                float branchFlex = mix(0.30, 1.48, smoothstep(0.0, 0.75, aBarkUv2.x));
                vec2 gustInfo = midoriSampleWindGust(transformed.xz, uTime, uWindDir, 1.45);
                float gustSway = (0.28 + 0.72 * gustInfo.x) * 0.095 * pow(hNorm, 1.6) * branchFlex * uWindStrength;
                vec2 wDir = normalize(uWindDir + vec2(0.0001, 0.0));
                transformed.x += wDir.x * gustSway;
                transformed.z += wDir.y * gustSway;`,
              )
              .replace(
                '#include <worldpos_vertex>',
                `#include <worldpos_vertex>
                vLookdevWorldPos = (modelMatrix * vec4(transformed, 1.0)).xyz;`,
              );
            shader.fragmentShader = shader.fragmentShader
              .replace(
                '#include <common>',
                `#include <common>
                uniform float uTreeMinY;
                uniform float uTime;
                uniform vec2 uWindDir;
                uniform float uCloudShadowStrength;
                uniform vec3 uSunDir;
                uniform vec3 uSunColor;
                uniform vec3 uHorizonColor;
                uniform vec3 uSkyShadowTint;
                uniform float uMistDensity;
                uniform float uMistHeightFalloff;
                uniform float uHasBarkCoating;
                uniform sampler2D uBarkCoatingMap;
                varying float vBarkRootAo;
                varying float vBarkDepth;
                varying vec3 vBarkPos;
                varying vec3 vBarkObjNormal;
                varying vec3 vLookdevWorldPos;
                varying vec2 vBarkCoatUv;
                ${LOOKDEV_COMMON_GLSL}`,
              )
              .replace(
                '#include <color_fragment>',
                `#include <color_fragment>
                float barkGrain = sin(vBarkPos.y * 95.0 + sin(vBarkPos.x * 42.0 + vBarkPos.z * 42.0) * 2.2) * 0.5 + 0.5;
                float grainAmp = mix(0.09, 0.03, smoothstep(0.25, 0.70, vBarkDepth));
                diffuseColor.rgb *= (1.0 - grainAmp * 0.5 + grainAmp * barkGrain) * vBarkRootAo;
                float collarY = vBarkPos.y - uTreeMinY;
                float mossNoise = sin(vBarkPos.x * 19.0 + vBarkPos.z * 23.0) * cos(vBarkPos.y * 17.0 - vBarkPos.x * 13.0);
                float rootMoss = (1.0 - smoothstep(0.04, 0.52, collarY))
                  * smoothstep(-0.10, 0.55, vBarkObjNormal.y + mossNoise * 0.36)
                  * (1.0 - smoothstep(0.15, 0.45, vBarkDepth))
                  * 0.52;
                float boughMoss = (1.0 - smoothstep(0.22, 0.48, vBarkDepth))
                  * smoothstep(0.62, 0.92, vBarkObjNormal.y + mossNoise * 0.22)
                  * smoothstep(0.6, 2.5, collarY)
                  * 0.14;
                float mossAmt = clamp(rootMoss + boughMoss, 0.0, 0.54);
                float lichenAmt = 0.0;
                if (uHasBarkCoating > 0.5) {
                  vec4 coat = texture2D(uBarkCoatingMap, vBarkCoatUv);
                  mossAmt = clamp(max(mossAmt, coat.r * smoothstep(-0.1, 0.65, vBarkObjNormal.y) * 0.72), 0.0, 0.72);
                  lichenAmt = coat.g * 0.42;
                  diffuseColor.rgb *= mix(1.0, 0.68, coat.b * (1.0 - smoothstep(0.0, 0.9, collarY)));
                }
                diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.14, 0.25, 0.09), mossAmt);
                diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.56, 0.61, 0.52), lichenAmt);`,
              )
              .replace(
                '#include <normal_fragment_maps>',
                `#ifdef USE_NORMALMAP_TANGENTSPACE
                vec3 mapN = texture2D( normalMap, vNormalMapUv ).xyz * 2.0 - 1.0;
                float hierarchyRelief = mix(1.0, 0.28, smoothstep(0.20, 0.72, vBarkDepth));
                mapN.xy *= normalScale * hierarchyRelief;
                normal = normalize( tbn * mapN );
                #else
                #include <normal_fragment_maps>
                #endif`,
              )
              .replace(
                '#include <roughnessmap_fragment>',
                `#include <roughnessmap_fragment>
                float barkLum = dot(diffuseColor.rgb, vec3(0.299, 0.587, 0.114));
                float twigSmooth = smoothstep(0.35, 0.75, vBarkDepth) * 0.12;
                roughnessFactor = clamp(mix(0.96, 0.76, smoothstep(0.06, 0.38, barkLum)) - twigSmooth, 0.62, 0.98);`,
              )
              .replace(
                '#include <opaque_fragment>',
                `float barkCloud = midoriCloudShadow(vLookdevWorldPos.xz, uTime, uWindDir, uCloudShadowStrength);
                outgoingLight = outgoingLight * barkCloud + diffuseColor.rgb * uSkyShadowTint * 0.14;
                outgoingLight = midoriAerialMist(
                  outgoingLight,
                  vLookdevWorldPos,
                  cameraPosition,
                  uSunDir,
                  uHorizonColor,
                  uSunColor,
                  uMistDensity,
                  uMistHeightFalloff
                );
                #include <opaque_fragment>`,
              );
          };
          const mesh = new THREE.Mesh(geo, barkMat);
          mesh.castShadow = true;
          mesh.receiveShadow = true;
          ctx.contentGroup.add(mesh);
        } else {
          const sampleIdx = subIndices[0] ?? 0;
          const hasTintAo =
            opaqueFoliage ||
            ((sub.material === 'leaves' || sub.material === 'organ') &&
              rawColors.length === vCount * 4 &&
              rawColors[sampleIdx * 4 + 3] > 0.5);

          if (hasTintAo) {
            const rgb = new Float32Array(vCount * 3);
            for (let v = 0; v < vCount; v++) {
              rgb[v * 3] = rawColors[v * 4];
              rgb[v * 3 + 1] = rawColors[v * 4 + 1];
              rgb[v * 3 + 2] = rawColors[v * 4 + 2];
            }
            geo.setAttribute('color', new THREE.BufferAttribute(rgb, 3));
          }

          const isImpostor = sub.material === 'impostor';
          const isOrgan = sub.material === 'organ';
          const mapSource = opaqueFoliage
            ? undefined
            : isImpostor
              ? lod.impostor_atlas?.rgba
              : isOrgan
                ? maps?.organ_albedo?.rgba ?? maps?.leaf_card.rgba
                : maps?.leaf_card.rgba;
          const leafMat = new THREE.MeshStandardMaterial({
            color: opaqueFoliage || mapSource ? '#ffffff' : isOrgan ? '#d48b3b' : '#4c8a3d',
            vertexColors: opaqueFoliage || hasTintAo,
            alphaTest: !opaqueFoliage && mapSource ? 0.28 : 0.0,
            alphaToCoverage: !opaqueFoliage && Boolean(mapSource),
            side: opaqueFoliage ? THREE.FrontSide : THREE.DoubleSide,
            roughness: isOrgan ? 0.66 : 0.84,
            metalness: 0.0,
          });
          if (mapSource) {
            leafMat.map = createDataTexture(mapSource, true, false, maxAniso);
          }
          if (!opaqueFoliage && !isImpostor && !isOrgan && maps?.leaf_normal?.rgba) {
            leafMat.normalMap = createDataTexture(maps.leaf_normal.rgba, false, false, maxAniso);
            leafMat.normalScale = new THREE.Vector2(0.55, 0.55);
          }

          const leafOpticsTex =
            !opaqueFoliage && !isImpostor && maps?.leaf_roughness_transmission
              ? createDataTexture(maps.leaf_roughness_transmission.rgba, false, false, maxAniso)
              : null;
          if (leafOpticsTex) {
            leafMat.userData.extraTextures = [leafOpticsTex];
          }
          const crownCenter = center.clone();
          crownCenter.y = minY + treeHeight * 0.62;
          const crownRadius = Math.max(0.65, Math.max(size.x, size.z, treeHeight * 0.65) * 0.52);

          leafMat.onBeforeCompile = (shader) => {
            shader.uniforms.uTime = shared.uTime;
            shader.uniforms.uWindStrength = shared.uWindStrength;
            shader.uniforms.uWindDir = shared.uWindDir;
            shader.uniforms.uCloudShadowStrength = shared.uCloudShadowStrength;
            shader.uniforms.uTreeHeight = { value: treeHeight };
            shader.uniforms.uTreeMinY = { value: minY };
            shader.uniforms.uCrownCenter = { value: crownCenter };
            shader.uniforms.uCrownRadius = { value: crownRadius };
            shader.uniforms.uSunDir = shared.uSunDir;
            shader.uniforms.uSunColor = shared.uSunColor;
            shader.uniforms.uHorizonColor = shared.uHorizonColor;
            shader.uniforms.uSubsurfaceColor = shared.uSubsurfaceColor;
            shader.uniforms.uSubsurfaceIntensity = shared.uSubsurfaceIntensity;
            shader.uniforms.uSkyShadowTint = shared.uSkyShadowTint;
            shader.uniforms.uMistDensity = shared.uMistDensity;
            shader.uniforms.uMistHeightFalloff = shared.uMistHeightFalloff;
            shader.uniforms.uKeepCanopyNormal = { value: isImpostor ? 0.0 : 0.82 };
            shader.uniforms.uHasLeafOptics = { value: leafOpticsTex ? 1.0 : 0.0 };
            shader.uniforms.uLeafOpticsMap = { value: leafOpticsTex };

            shader.vertexShader = shader.vertexShader
              .replace(
                '#include <common>',
                `#include <common>
                uniform float uTime;
                uniform float uWindStrength;
                uniform vec2 uWindDir;
                uniform float uTreeHeight;
                uniform float uTreeMinY;
                uniform vec3 uCrownCenter;
                uniform float uCrownRadius;
                varying vec3 vLookdevWorldPos;
                varying float vCanopySkyVis;
                varying float vGustCrest;
                varying vec2 vOpticsUv;
                ${LOOKDEV_COMMON_GLSL}`,
              )
              .replace(
                '#include <begin_vertex>',
                `#include <begin_vertex>
                float hNorm = clamp((transformed.y - uTreeMinY) / max(uTreeHeight, 0.5), 0.0, 1.0);
                vec3 fromCrown = transformed - uCrownCenter;
                float radialShell = clamp(length(fromCrown) / max(uCrownRadius, 0.5), 0.0, 1.25);
                float verticalShell = clamp((fromCrown.y / max(uCrownRadius, 0.5)) * 0.5 + 0.55, 0.0, 1.0);
                vCanopySkyVis = clamp(mix(0.28, 1.0, smoothstep(0.18, 0.96, radialShell * 0.72 + verticalShell * 0.34)), 0.22, 1.0);

                vec2 gustInfo = midoriSampleWindGust(transformed.xz, uTime, uWindDir, 1.45);
                vec2 wDir = normalize(uWindDir + vec2(0.0001, 0.0));
                float boughSway = (0.28 + 0.72 * gustInfo.x) * 0.105 * pow(hNorm, 1.7) * uWindStrength;
                #if defined( USE_MAP ) || defined( USE_ALPHAMAP )
                float tipFlex = clamp(1.0 - uv.y, 0.0, 1.0);
                vOpticsUv = uv;
                #else
                float tipFlex = 0.5;
                vOpticsUv = vec2(0.5);
                #endif
                float flutter = sin(uTime * 3.8 + transformed.x * 2.9 + transformed.y * 2.3 + transformed.z * 2.7)
                  * (0.018 + 0.024 * gustInfo.y) * tipFlex * uWindStrength;
                transformed.x += wDir.x * boughSway + flutter;
                transformed.y += flutter * 0.38;
                transformed.z += wDir.y * boughSway - flutter * 0.68;
                vGustCrest = gustInfo.y * tipFlex * uWindStrength;`,
              )
              .replace(
                '#include <worldpos_vertex>',
                `#include <worldpos_vertex>
                vLookdevWorldPos = (modelMatrix * vec4(transformed, 1.0)).xyz;`,
              );

            shader.fragmentShader = shader.fragmentShader
              .replace(
                '#include <common>',
                `#include <common>
                uniform float uTime;
                uniform vec2 uWindDir;
                uniform float uCloudShadowStrength;
                uniform vec3 uSunDir;
                uniform vec3 uSunColor;
                uniform vec3 uHorizonColor;
                uniform vec3 uSubsurfaceColor;
                uniform float uSubsurfaceIntensity;
                uniform vec3 uSkyShadowTint;
                uniform float uMistDensity;
                uniform float uMistHeightFalloff;
                uniform float uKeepCanopyNormal;
                uniform float uHasLeafOptics;
                uniform sampler2D uLeafOpticsMap;
                varying vec3 vLookdevWorldPos;
                varying float vCanopySkyVis;
                varying float vGustCrest;
                varying vec2 vOpticsUv;
                ${LOOKDEV_COMMON_GLSL}`,
              )
              .replace(
                '#include <color_fragment>',
                `#include <color_fragment>
                float microAo = 1.0;
                if (uHasLeafOptics > 0.5) {
                  vec4 opt = texture2D(uLeafOpticsMap, vOpticsUv);
                  microAo = mix(0.65, 1.0, opt.b);
                }
                // Deepen canopy interior while preserving sunlit outer puff saturation
                float interiorOcclusion = mix(0.52, 1.0, vCanopySkyVis) * microAo;
                diffuseColor.rgb *= interiorOcclusion;`,
              )
              .replace(
                '#include <normal_fragment_maps>',
                `#include <normal_fragment_maps>
                if (uKeepCanopyNormal > 0.0) {
                  vec3 canopyOutward = normalize(vNormal);
                  float leafLum = dot(diffuseColor.rgb, vec3(0.299, 0.587, 0.114));
                  vec3 vpDx = dFdx(vViewPosition);
                  vec3 vpDy = dFdy(vViewPosition);
                  vec3 veinBump = (vpDx * dFdx(leafLum) + vpDy * dFdy(leafLum)) * 1.6;
                  normal = normalize(mix(normal, canopyOutward, uKeepCanopyNormal) + veinBump);
                  vec3 viewDirClamp = normalize(vViewPosition);
                  float nvClamp = dot(normal, viewDirClamp);
                  if (nvClamp < 0.30) {
                    normal = normalize(normal + viewDirClamp * (0.30 - nvClamp));
                  }
                }`,
              )
              .replace(
                '#include <roughnessmap_fragment>',
                `#include <roughnessmap_fragment>
                if (uHasLeafOptics > 0.5) {
                  float cutRough = texture2D(uLeafOpticsMap, vOpticsUv).r;
                  roughnessFactor = clamp(cutRough, 0.32, 0.94);
                }`,
              )
              .replace(
                '#include <opaque_fragment>',
                `float leafCloud = midoriCloudShadow(vLookdevWorldPos.xz, uTime, uWindDir, uCloudShadowStrength);
                vec3 sssViewDir = normalize(vViewPosition);
                vec3 sunViewDir = normalize((viewMatrix * vec4(uSunDir, 0.0)).xyz);
                float thickness = uHasLeafOptics > 0.5 ? texture2D(uLeafOpticsMap, vOpticsUv).g : 0.78;
                // Normal-distorted view-dependent subsurface translucency gated by sky visibility & clouds
                vec3 transLightDir = normalize(sunViewDir + normal * 0.42);
                float backLit = pow(clamp(dot(sssViewDir, -transLightDir), 0.0, 1.0), 2.8);
                float wrapSun = clamp(dot(normal, sunViewDir) * 0.5 + 0.5, 0.0, 1.0);
                float outerMask = smoothstep(0.25, 0.95, vCanopySkyVis);
                // Cool sky ambient fill in shaded interior pockets
                vec3 interiorCool = diffuseColor.rgb * uSkyShadowTint * (1.0 - outerMask) * 0.32;
                // Warm backlit translucency + sunlit outer puff wrap + gust leaf-flip glint
                vec3 sssGlow = diffuseColor.rgb * uSubsurfaceColor * (0.06 + 0.94 * backLit)
                  * thickness * outerMask * leafCloud * uSubsurfaceIntensity;
                float rimGlint = pow(1.0 - clamp(dot(normal, sssViewDir), 0.0, 1.0), 3.0)
                  * wrapSun * outerMask * leafCloud;
                vec3 cuticleSheen = uSunColor * (0.10 * rimGlint + 0.14 * vGustCrest * wrapSun * leafCloud);
                outgoingLight = outgoingLight * leafCloud + interiorCool + sssGlow + cuticleSheen + diffuseColor.rgb * (0.06 * wrapSun * leafCloud);
                outgoingLight = midoriAerialMist(
                  outgoingLight,
                  vLookdevWorldPos,
                  cameraPosition,
                  uSunDir,
                  uHorizonColor,
                  uSunColor,
                  uMistDensity,
                  uMistHeightFalloff
                );
                #include <opaque_fragment>`,
              );
          };

          const mesh = new THREE.Mesh(geo, leafMat);
          mesh.castShadow = true;
          mesh.receiveShadow = true;
          ctx.contentGroup.add(mesh);
        }
      }

      const prevWasNature = ctx.sceneBounds.isNature;
      const prevTopdown = ctx.sceneBounds.isTopdown;
      ctx.sceneBounds = {
        center,
        size,
        isNature: false,
        tileSize: 16,
        isTopdown,
      };
      if (prevWasNature || prevTopdown !== isTopdown) {
        applyCameraPreset(cameraPreset);
      }
      return;
    }

    // VOLUMETRIC STAND MODE
    if (mode === 'stand') {
      if (!standPreview) return;
      const tileSize = Math.max(16, standPreview.tile_size_m);
      const activeMesh: NatureMesh =
        standLod === 0 ? standPreview.lod0 : standLod === 1 ? standPreview.lod1 : standPreview.lod2;

      const buildOpaqueMesh = (
        src: NatureMesh,
        roughness: number,
        castShadow: boolean,
        isCanopy: boolean,
      ): THREE.Mesh => {
        const pos = Float32Array.from(src.vertices.positions);
        const nrm = Float32Array.from(src.vertices.normals);
        const rawCols = src.vertices.colors;
        const vCnt = pos.length / 3;
        const rgb = new Float32Array(vCnt * 3);
        for (let v = 0; v < vCnt; v++) {
          rgb[v * 3] = rawCols[v * 4] ?? 0.4;
          rgb[v * 3 + 1] = rawCols[v * 4 + 1] ?? 0.45;
          rgb[v * 3 + 2] = rawCols[v * 4 + 2] ?? 0.35;
        }
        const geo = new THREE.BufferGeometry();
        geo.setAttribute('position', new THREE.BufferAttribute(pos, 3));
        geo.setAttribute('normal', new THREE.BufferAttribute(nrm, 3));
        geo.setAttribute('color', new THREE.BufferAttribute(rgb, 3));
        geo.setIndex(new THREE.BufferAttribute(Uint32Array.from(src.indices), 1));

        const mat = new THREE.MeshStandardMaterial({
          color: '#ffffff',
          vertexColors: true,
          roughness,
          metalness: 0.0,
          side: THREE.FrontSide,
        });
        if (!isCanopy) {
          applyGroundAtmosphere(mat, shared);
        } else {
          mat.onBeforeCompile = (shader) => {
            shader.uniforms.uTime = shared.uTime;
            shader.uniforms.uWindStrength = shared.uWindStrength;
            shader.uniforms.uWindDir = shared.uWindDir;
            shader.uniforms.uCloudShadowStrength = shared.uCloudShadowStrength;
            shader.uniforms.uSunDir = shared.uSunDir;
            shader.uniforms.uSunColor = shared.uSunColor;
            shader.uniforms.uHorizonColor = shared.uHorizonColor;
            shader.uniforms.uSubsurfaceColor = shared.uSubsurfaceColor;
            shader.uniforms.uSubsurfaceIntensity = shared.uSubsurfaceIntensity;
            shader.uniforms.uSkyShadowTint = shared.uSkyShadowTint;
            shader.uniforms.uMistDensity = shared.uMistDensity;
            shader.uniforms.uMistHeightFalloff = shared.uMistHeightFalloff;

            shader.vertexShader = shader.vertexShader
              .replace(
                '#include <common>',
                `#include <common>
                uniform float uTime;
                uniform float uWindStrength;
                uniform vec2 uWindDir;
                varying vec3 vLookdevWorldPos;
                varying float vStandHeightMask;
                varying float vStandGust;
                ${LOOKDEV_COMMON_GLSL}`,
              )
              .replace(
                '#include <begin_vertex>',
                `#include <begin_vertex>
                float hMask = smoothstep(0.6, 8.0, transformed.y);
                vec2 gustInfo = midoriSampleWindGust(transformed.xz, uTime, uWindDir, 1.35);
                vec2 wDir = normalize(uWindDir + vec2(0.0001, 0.0));
                float sway = (0.22 + 0.78 * gustInfo.x) * 0.14 * hMask * uWindStrength;
                transformed.x += wDir.x * sway;
                transformed.z += wDir.y * sway;
                vStandHeightMask = hMask;
                vStandGust = gustInfo.y * hMask * uWindStrength;`,
              )
              .replace(
                '#include <worldpos_vertex>',
                `#include <worldpos_vertex>
                vLookdevWorldPos = (modelMatrix * vec4(transformed, 1.0)).xyz;`,
              );

            shader.fragmentShader = shader.fragmentShader
              .replace(
                '#include <common>',
                `#include <common>
                uniform float uTime;
                uniform vec2 uWindDir;
                uniform float uCloudShadowStrength;
                uniform vec3 uSunDir;
                uniform vec3 uSunColor;
                uniform vec3 uHorizonColor;
                uniform vec3 uSubsurfaceColor;
                uniform float uSubsurfaceIntensity;
                uniform vec3 uSkyShadowTint;
                uniform float uMistDensity;
                uniform float uMistHeightFalloff;
                varying vec3 vLookdevWorldPos;
                varying float vStandHeightMask;
                varying float vStandGust;
                ${LOOKDEV_COMMON_GLSL}`,
              )
              .replace(
                '#include <opaque_fragment>',
                `float standCloud = midoriCloudShadow(vLookdevWorldPos.xz, uTime, uWindDir, uCloudShadowStrength);
                vec3 sssViewDir = normalize(vViewPosition);
                vec3 sunViewDir = normalize((viewMatrix * vec4(uSunDir, 0.0)).xyz);
                vec3 transLightDir = normalize(sunViewDir + normal * 0.4);
                float backLit = pow(clamp(dot(sssViewDir, -transLightDir), 0.0, 1.0), 2.8);
                float wrapSun = clamp(dot(normal, sunViewDir) * 0.5 + 0.5, 0.0, 1.0);
                vec3 coolInterior = diffuseColor.rgb * uSkyShadowTint * (1.0 - vStandHeightMask * 0.6) * 0.22;
                vec3 sssGlow = diffuseColor.rgb * uSubsurfaceColor * (0.08 + 0.85 * backLit)
                  * vStandHeightMask * standCloud * uSubsurfaceIntensity * 0.72;
                vec3 gustSheen = uSunColor * (vStandGust * 0.12 * wrapSun * standCloud);
                outgoingLight = outgoingLight * standCloud + coolInterior + sssGlow + gustSheen;
                outgoingLight = midoriAerialMist(
                  outgoingLight,
                  vLookdevWorldPos,
                  cameraPosition,
                  uSunDir,
                  uHorizonColor,
                  uSunColor,
                  uMistDensity,
                  uMistHeightFalloff
                );
                #include <opaque_fragment>`,
              );
          };
        }
        const m = new THREE.Mesh(geo, mat);
        m.castShadow = castShadow;
        m.receiveShadow = true;
        return m;
      };

      const groundObj = buildOpaqueMesh(standPreview.ground, 0.95, false, false);
      ctx.contentGroup.add(groundObj);

      const standInstances = standPreview.instances ?? [];
      let renderedHeroStand = false;

      if (standLod === 0 && standInstances.length > 0) {
        const groups = new Map<
          string,
          { preset: string; state: string | null; isDead: boolean; items: StandPreviewInstance[] }
        >();
        for (const inst of standInstances) {
          const key = `${inst.preset}::${inst.state ?? ''}::${inst.is_dead ? 'dead' : 'live'}`;
          let entry = groups.get(key);
          if (!entry) {
            entry = {
              preset: inst.preset,
              state: inst.state ?? null,
              isDead: Boolean(inst.is_dead),
              items: [],
            };
            groups.set(key, entry);
          }
          entry.items.push(inst);
        }

        const uniqueSpeciesCount = new Set(standInstances.map((i) => `${i.preset}::${i.state ?? ''}`)).size;
        const preferredLodIndex = uniqueSpeciesCount <= 4 ? 0 : 1;
        const dummy = new THREE.Object3D();

        for (const group of groups.values()) {
          const asset = getOrBuildStandSpeciesAsset(group.preset, group.state);
          if (!asset || asset.lods.length === 0) continue;
          const treeLod = asset.lods[Math.min(preferredLodIndex, asset.lods.length - 1)] ?? asset.lods[0];
          const treeMaps = asset.maps;
          const vCount = treeLod.vertices.positions.length / 3;
          if (vCount === 0 || treeLod.indices.length === 0) continue;

          const posArr = Float32Array.from(treeLod.vertices.positions);
          const nrmArr = Float32Array.from(treeLod.vertices.normals);
          const uvArr = Float32Array.from(treeLod.vertices.uvs);
          const colArr =
            treeLod.vertices.colors && treeLod.vertices.colors.length === vCount * 4
              ? Float32Array.from(treeLod.vertices.colors)
              : null;

          let treeMinY = Infinity;
          let treeMaxY = -Infinity;
          for (let i = 1; i < posArr.length; i += 3) {
            if (posArr[i] < treeMinY) treeMinY = posArr[i];
            if (posArr[i] > treeMaxY) treeMaxY = posArr[i];
          }
          const treeHeight = Math.max(0.5, treeMaxY - treeMinY);

          for (const sub of treeLod.submeshes) {
            if (sub.index_count === 0) continue;
            const isBark = sub.material === 'bark' || sub.material === 'upper_bark';
            const isUpperBark = sub.material === 'upper_bark';
            const isOrgan = sub.material === 'organ';
            const isImpostor = sub.material === 'impostor';
            if (group.isDead && !isBark) continue;

            const subIndices = treeLod.indices.slice(sub.index_start, sub.index_start + sub.index_count);
            const geo = new THREE.BufferGeometry();
            geo.setAttribute('position', new THREE.BufferAttribute(posArr, 3));
            geo.setAttribute('normal', new THREE.BufferAttribute(nrmArr, 3));
            geo.setAttribute('uv', new THREE.BufferAttribute(uvArr, 2));
            geo.setIndex(new THREE.BufferAttribute(Uint32Array.from(subIndices), 1));

            let hasTintAo = false;
            if (colArr) {
              const rgb = new Float32Array(vCount * 3);
              for (let i = 0; i < vCount; i++) {
                const r = colArr[i * 4];
                const g = colArr[i * 4 + 1];
                const b = colArr[i * 4 + 2];
                const ao = colArr[i * 4 + 3];
                if (ao > 0.01 && ao < 0.999) hasTintAo = true;
                const mul = isBark ? 1.0 : Math.max(0.45, ao > 0.01 ? ao : 1.0);
                rgb[i * 3] = (r > 0.001 ? r : 1.0) * mul;
                rgb[i * 3 + 1] = (g > 0.001 ? g : 1.0) * mul;
                rgb[i * 3 + 2] = (b > 0.001 ? b : 1.0) * mul;
              }
              if (hasTintAo || !isBark) {
                geo.setAttribute('color', new THREE.BufferAttribute(rgb, 3));
              }
            }

            let mat: THREE.MeshStandardMaterial;
            if (isBark) {
              const barkAlbedoMap = isUpperBark
                ? treeMaps.upper_bark_albedo ?? treeMaps.bark_albedo
                : treeMaps.bark_albedo;
              const barkNormalMap = isUpperBark
                ? treeMaps.upper_bark_normal ?? treeMaps.bark_normal
                : treeMaps.bark_normal;
              mat = new THREE.MeshStandardMaterial({
                color: '#ffffff',
                roughness: isUpperBark ? 0.78 : 0.88,
                metalness: 0.0,
              });
              mat.map = createDataTexture(barkAlbedoMap.rgba, true, true, maxAniso);
              mat.normalMap = createDataTexture(barkNormalMap.rgba, false, true, maxAniso);
              mat.normalScale = new THREE.Vector2(1.3, 1.3);
              const coatTex = treeMaps.bark_coating
                ? createDataTexture(treeMaps.bark_coating.rgba, false, true, maxAniso)
                : null;
              if (coatTex) mat.userData.extraTextures = [coatTex];

              mat.onBeforeCompile = (shader) => {
                shader.uniforms.uTime = shared.uTime;
                shader.uniforms.uWindDir = shared.uWindDir;
                shader.uniforms.uCloudShadowStrength = shared.uCloudShadowStrength;
                shader.uniforms.uSunDir = shared.uSunDir;
                shader.uniforms.uSunColor = shared.uSunColor;
                shader.uniforms.uHorizonColor = shared.uHorizonColor;
                shader.uniforms.uMistDensity = shared.uMistDensity;
                shader.uniforms.uMistHeightFalloff = shared.uMistHeightFalloff;
                shader.uniforms.uHasBarkCoating = { value: coatTex ? 1.0 : 0.0 };
                shader.uniforms.uBarkCoatingMap = { value: coatTex };
                shader.vertexShader = shader.vertexShader
                  .replace(
                    '#include <common>',
                    `#include <common>
                    varying vec3 vLookdevWorldPos;
                    varying vec3 vBarkWorldNormal;
                    varying vec2 vBarkCoatUv;`,
                  )
                  .replace(
                    '#include <worldpos_vertex>',
                    `#include <worldpos_vertex>
                    #ifdef USE_INSTANCING
                    vLookdevWorldPos = (modelMatrix * instanceMatrix * vec4(transformed, 1.0)).xyz;
                    vBarkWorldNormal = normalize(mat3(modelMatrix) * mat3(instanceMatrix) * objectNormal);
                    #else
                    vLookdevWorldPos = (modelMatrix * vec4(transformed, 1.0)).xyz;
                    vBarkWorldNormal = normalize(mat3(modelMatrix) * objectNormal);
                    #endif
                    vBarkCoatUv = uv;`,
                  );
                shader.fragmentShader = shader.fragmentShader
                  .replace(
                    '#include <common>',
                    `#include <common>
                    uniform float uTime;
                    uniform vec2 uWindDir;
                    uniform float uCloudShadowStrength;
                    uniform vec3 uSunDir;
                    uniform vec3 uSunColor;
                    uniform vec3 uHorizonColor;
                    uniform float uMistDensity;
                    uniform float uMistHeightFalloff;
                    uniform float uHasBarkCoating;
                    uniform sampler2D uBarkCoatingMap;
                    varying vec3 vLookdevWorldPos;
                    varying vec3 vBarkWorldNormal;
                    varying vec2 vBarkCoatUv;
                    ${LOOKDEV_COMMON_GLSL}`,
                  )
                  .replace(
                    '#include <color_fragment>',
                    `#include <color_fragment>
                    if (uHasBarkCoating > 0.5) {
                      vec3 coat = texture2D(uBarkCoatingMap, vBarkCoatUv).rgb;
                      float upMask = smoothstep(-0.1, 0.72, vBarkWorldNormal.y);
                      diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.08, 0.16, 0.05), coat.r * (0.42 + 0.50 * upMask) * 0.72);
                      diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.32, 0.36, 0.25), coat.g * 0.34);
                      diffuseColor.rgb *= mix(1.0, 0.62, coat.b * 0.55);
                    }`,
                  )
                  .replace(
                    '#include <opaque_fragment>',
                    `float barkCloud = midoriCloudShadow(vLookdevWorldPos.xz, uTime, uWindDir, uCloudShadowStrength);
                    outgoingLight *= barkCloud;
                    outgoingLight = midoriAerialMist(
                      outgoingLight, vLookdevWorldPos, cameraPosition,
                      uSunDir, uHorizonColor, uSunColor, uMistDensity, uMistHeightFalloff
                    );
                    #include <opaque_fragment>`,
                  );
              };
            } else {
              const mapSource = isImpostor
                ? treeLod.impostor_atlas?.rgba
                : isOrgan
                  ? treeMaps.organ_albedo?.rgba ?? treeMaps.leaf_card.rgba
                  : treeMaps.leaf_card.rgba;
              mat = new THREE.MeshStandardMaterial({
                color: '#ffffff',
                vertexColors: Boolean(colArr),
                alphaTest: mapSource ? 0.28 : 0.0,
                alphaToCoverage: Boolean(mapSource),
                side: THREE.DoubleSide,
                roughness: isOrgan ? 0.64 : 0.76,
                metalness: 0.0,
              });
              if (mapSource) {
                mat.map = createDataTexture(mapSource, true, false, maxAniso);
              }
              if (!isImpostor && !isOrgan && treeMaps.leaf_normal?.rgba) {
                mat.normalMap = createDataTexture(treeMaps.leaf_normal.rgba, false, false, maxAniso);
                mat.normalScale = new THREE.Vector2(0.55, 0.55);
              }
              const leafOpticsTex =
                !isImpostor && treeMaps.leaf_roughness_transmission?.rgba
                  ? createDataTexture(treeMaps.leaf_roughness_transmission.rgba, false, false, maxAniso)
                  : null;
              if (leafOpticsTex) mat.userData.extraTextures = [leafOpticsTex];

              mat.onBeforeCompile = (shader) => {
                shader.uniforms.uTime = shared.uTime;
                shader.uniforms.uWindStrength = shared.uWindStrength;
                shader.uniforms.uWindDir = shared.uWindDir;
                shader.uniforms.uCloudShadowStrength = shared.uCloudShadowStrength;
                shader.uniforms.uTreeHeight = { value: treeHeight };
                shader.uniforms.uTreeMinY = { value: treeMinY };
                shader.uniforms.uSunDir = shared.uSunDir;
                shader.uniforms.uSunColor = shared.uSunColor;
                shader.uniforms.uHorizonColor = shared.uHorizonColor;
                shader.uniforms.uSubsurfaceColor = shared.uSubsurfaceColor;
                shader.uniforms.uSubsurfaceIntensity = shared.uSubsurfaceIntensity;
                shader.uniforms.uSkyShadowTint = shared.uSkyShadowTint;
                shader.uniforms.uMistDensity = shared.uMistDensity;
                shader.uniforms.uMistHeightFalloff = shared.uMistHeightFalloff;
                shader.uniforms.uHasLeafOptics = { value: leafOpticsTex ? 1.0 : 0.0 };
                shader.uniforms.uLeafOpticsMap = { value: leafOpticsTex };
                shader.vertexShader = shader.vertexShader
                  .replace(
                    '#include <common>',
                    `#include <common>
                    uniform float uTime;
                    uniform float uWindStrength;
                    uniform vec2 uWindDir;
                    uniform float uTreeHeight;
                    uniform float uTreeMinY;
                    varying vec3 vLookdevWorldPos;
                    varying float vLeafHeightNorm;
                    varying vec2 vLeafOpticsUv;
                    ${LOOKDEV_COMMON_GLSL}`,
                  )
                  .replace(
                    '#include <begin_vertex>',
                    `#include <begin_vertex>
                    float hNorm = clamp((position.y - uTreeMinY) / max(uTreeHeight, 0.5), 0.0, 1.0);
                    vLeafHeightNorm = hNorm;
                    vLeafOpticsUv = uv;
                    #ifdef USE_INSTANCING
                    vec3 instOrigin = vec3(instanceMatrix[3][0], instanceMatrix[3][1], instanceMatrix[3][2]);
                    #else
                    vec3 instOrigin = vec3(0.0);
                    #endif
                    vec2 leafGust = midoriSampleWindGust(instOrigin.xz + position.xz * 0.25, uTime, uWindDir, 1.15);
                    float sway = (0.04 + 0.14 * leafGust.x) * hNorm * hNorm * uWindStrength;
                    float flutter = sin(uTime * 4.2 + instOrigin.x * 1.9 + position.x * 3.1 + position.z * 2.7) * 0.025 * hNorm * uWindStrength;
                    transformed.x += uWindDir.x * sway + flutter;
                    transformed.z += uWindDir.y * sway + flutter * 0.7;`,
                  )
                  .replace(
                    '#include <worldpos_vertex>',
                    `#include <worldpos_vertex>
                    #ifdef USE_INSTANCING
                    vLookdevWorldPos = (modelMatrix * instanceMatrix * vec4(transformed, 1.0)).xyz;
                    #else
                    vLookdevWorldPos = (modelMatrix * vec4(transformed, 1.0)).xyz;
                    #endif`,
                  );
                shader.fragmentShader = shader.fragmentShader
                  .replace(
                    '#include <common>',
                    `#include <common>
                    uniform float uTime;
                    uniform vec2 uWindDir;
                    uniform float uCloudShadowStrength;
                    uniform vec3 uSunDir;
                    uniform vec3 uSunColor;
                    uniform vec3 uHorizonColor;
                    uniform vec3 uSubsurfaceColor;
                    uniform float uSubsurfaceIntensity;
                    uniform vec3 uSkyShadowTint;
                    uniform float uMistDensity;
                    uniform float uMistHeightFalloff;
                    uniform float uHasLeafOptics;
                    uniform sampler2D uLeafOpticsMap;
                    varying vec3 vLookdevWorldPos;
                    varying float vLeafHeightNorm;
                    varying vec2 vLeafOpticsUv;
                    ${LOOKDEV_COMMON_GLSL}`,
                  )
                  .replace(
                    '#include <opaque_fragment>',
                    `float leafCloud = midoriCloudShadow(vLookdevWorldPos.xz, uTime, uWindDir, uCloudShadowStrength);
                    float sssThick = 0.72;
                    if (uHasLeafOptics > 0.5) {
                      vec3 opt = texture2D(uLeafOpticsMap, vLeafOpticsUv).rgb;
                      sssThick = mix(0.35, 1.15, opt.g);
                    }
                    vec3 sssViewDir = normalize(vViewPosition);
                    vec3 sunViewDir = normalize((viewMatrix * vec4(uSunDir, 0.0)).xyz);
                    vec3 transDir = normalize(sunViewDir + normal * 0.35);
                    float backLit = pow(clamp(dot(sssViewDir, -transDir), 0.0, 1.0), 2.6);
                    vec3 skyCool = diffuseColor.rgb * uSkyShadowTint * (1.0 - vLeafHeightNorm * 0.55) * 0.24;
                    vec3 sssGlow = diffuseColor.rgb * uSubsurfaceColor * (0.10 + 0.85 * backLit)
                      * sssThick * leafCloud * uSubsurfaceIntensity * 0.78;
                    outgoingLight = outgoingLight * leafCloud + skyCool + sssGlow;
                    outgoingLight = midoriAerialMist(
                      outgoingLight, vLookdevWorldPos, cameraPosition,
                      uSunDir, uHorizonColor, uSunColor, uMistDensity, uMistHeightFalloff
                    );
                    #include <opaque_fragment>`,
                  );
              };
            }

            const instMesh = new THREE.InstancedMesh(geo, mat, group.items.length);
            instMesh.castShadow = true;
            instMesh.receiveShadow = true;
            for (let i = 0; i < group.items.length; i++) {
              const inst = group.items[i];
              dummy.position.set(inst.position[0], inst.position[1], inst.position[2]);
              dummy.rotation.set(0, inst.yaw, 0);
              dummy.scale.setScalar(inst.scale);
              dummy.updateMatrix();
              instMesh.setMatrixAt(i, dummy.matrix);
            }
            instMesh.instanceMatrix.needsUpdate = true;
            instMesh.computeBoundingBox();
            instMesh.computeBoundingSphere();
            ctx.contentGroup.add(instMesh);
            renderedHeroStand = true;
          }
        }

        // Render stand zero-alpha 3D geometric meadow / rainforest floor strata at LOD0
        const meadowProtos = standPreview.meadow_prototypes ?? [];
        const meadowScatter = standPreview.meadow_scatter ?? [];
        if (meadowProtos.length > 0 && meadowScatter.length > 0) {
          const protoByName = new Map(meadowProtos.map((p) => [p.name, p]));
          for (const set of meadowScatter) {
            if (!set.instances || set.instances.length === 0) continue;
            const proto = protoByName.get(set.layer_name);
            const mLod0 = proto?.lods[0] ?? proto?.lods.at(-1);
            if (!mLod0 || mLod0.vertices.positions.length < 9) continue;

            const pPos = Float32Array.from(mLod0.vertices.positions);
            const pNrm = Float32Array.from(mLod0.vertices.normals);
            const pIdx = Uint32Array.from(mLod0.indices);
            const pvCount = pPos.length / 3;
            const foliageData = new Float32Array(pvCount * 4);
            if (mLod0.vertices.colors.length === pvCount * 4) {
              foliageData.set(mLod0.vertices.colors);
            } else {
              for (let i = 0; i < pvCount; i++) {
                foliageData[i * 4] = 0.5;
                foliageData[i * 4 + 1] = 0.5;
                foliageData[i * 4 + 2] = Math.min(1, Math.max(0, pPos[i * 3 + 1] * 2));
                foliageData[i * 4 + 3] = 1 - foliageData[i * 4 + 2];
              }
            }

            const geo = new THREE.BufferGeometry();
            geo.setAttribute('position', new THREE.BufferAttribute(pPos, 3));
            geo.setAttribute('normal', new THREE.BufferAttribute(pNrm, 3));
            geo.setAttribute('aFoliageData', new THREE.BufferAttribute(foliageData, 4));
            geo.setIndex(new THREE.BufferAttribute(pIdx, 1));

            const kind = set.kind || proto?.kind || 'grass';
            const lname = set.layer_name.toLowerCase();
            const isMoss = kind === 'moss' || lname.includes('moss') || lname.includes('hummock');
            const isFlower = kind === 'flower' || lname.includes('daisy') || lname.includes('bloom') || lname.includes('crimson');
            const isPampas = lname.includes('pampas') || lname.includes('susuki');
            const baseHex = proto?.color_base ?? '#254016';
            const tipHex = proto?.color_tip ?? '#98b448';

            const mat = new THREE.MeshStandardMaterial({
              color: '#ffffff',
              alphaTest: 0.0,
              side: THREE.DoubleSide,
              roughness: isMoss ? 0.86 : isPampas ? 0.62 : 0.58,
              metalness: 0.0,
            });

            mat.onBeforeCompile = (shader) => {
              shader.uniforms.uTime = shared.uTime;
              shader.uniforms.uWindStrength = shared.uWindStrength;
              shader.uniforms.uWindDir = shared.uWindDir;
              shader.uniforms.uCloudShadowStrength = shared.uCloudShadowStrength;
              shader.uniforms.uBaseColor = { value: new THREE.Color(baseHex) };
              shader.uniforms.uTipColor = { value: new THREE.Color(tipHex) };
              shader.uniforms.uStemColor = { value: new THREE.Color('#3f6b28') };
              shader.uniforms.uIsFlower = { value: isFlower ? 1.0 : 0.0 };
              shader.uniforms.uIsMoss = { value: isMoss ? 1.0 : 0.0 };
              shader.uniforms.uSunDir = shared.uSunDir;
              shader.uniforms.uSunColor = shared.uSunColor;
              shader.uniforms.uHorizonColor = shared.uHorizonColor;
              shader.uniforms.uSubsurfaceColor = shared.uSubsurfaceColor;
              shader.uniforms.uSubsurfaceIntensity = shared.uSubsurfaceIntensity;
              shader.uniforms.uSkyShadowTint = shared.uSkyShadowTint;
              shader.uniforms.uMistDensity = shared.uMistDensity;
              shader.uniforms.uMistHeightFalloff = shared.uMistHeightFalloff;

              shader.vertexShader = shader.vertexShader
                .replace(
                  '#include <common>',
                  `#include <common>
                  attribute vec4 aFoliageData;
                  varying vec4 vFoliageData;
                  varying float vGustSheen;
                  varying vec3 vLookdevWorldPos;
                  uniform float uTime;
                  uniform float uWindStrength;
                  uniform vec2 uWindDir;
                  uniform float uIsMoss;
                  ${LOOKDEV_COMMON_GLSL}`,
                )
                .replace(
                  '#include <begin_vertex>',
                  `#include <begin_vertex>
                  vFoliageData = aFoliageData;
                  float flex = (1.0 - uIsMoss * 0.85) * pow(clamp(1.0 - aFoliageData.w, 0.0, 1.0), 1.35);
                  #ifdef USE_INSTANCING
                  vec3 instOrigin = vec3(instanceMatrix[3][0], instanceMatrix[3][1], instanceMatrix[3][2]);
                  vec2 localWind = normalize(vec2(
                    dot(vec2(instanceMatrix[0][0], instanceMatrix[0][2]), uWindDir),
                    dot(vec2(instanceMatrix[2][0], instanceMatrix[2][2]), uWindDir)
                  ) + vec2(0.0001, 0.0));
                  #else
                  vec3 instOrigin = vec3(0.0);
                  vec2 localWind = uWindDir;
                  #endif
                  vec2 gustInfo = midoriSampleWindGust(instOrigin.xz, uTime, uWindDir, 1.35);
                  float flutter = sin(uTime * 4.4 + instOrigin.x * 3.5 + instOrigin.z * 3.9 + aFoliageData.y * 6.283) * 0.14;
                  float bend = (0.06 + 0.30 * gustInfo.x + flutter * 0.22) * flex * uWindStrength;
                  transformed.x += localWind.x * bend;
                  transformed.z += localWind.y * bend;
                  transformed.y -= abs(bend) * 0.18 * flex;
                  vGustSheen = gustInfo.y * flex * uWindStrength;`,
                )
                .replace(
                  '#include <worldpos_vertex>',
                  `#include <worldpos_vertex>
                  #ifdef USE_INSTANCING
                  vLookdevWorldPos = (modelMatrix * instanceMatrix * vec4(transformed, 1.0)).xyz;
                  #else
                  vLookdevWorldPos = (modelMatrix * vec4(transformed, 1.0)).xyz;
                  #endif`,
                );
              shader.fragmentShader = shader.fragmentShader
                .replace(
                  '#include <common>',
                  `#include <common>
                  varying vec4 vFoliageData;
                  varying float vGustSheen;
                  varying vec3 vLookdevWorldPos;
                  uniform float uTime;
                  uniform vec2 uWindDir;
                  uniform float uCloudShadowStrength;
                  uniform vec3 uBaseColor;
                  uniform vec3 uTipColor;
                  uniform vec3 uStemColor;
                  uniform float uIsFlower;
                  uniform float uIsMoss;
                  uniform vec3 uSunDir;
                  uniform vec3 uSunColor;
                  uniform vec3 uHorizonColor;
                  uniform vec3 uSubsurfaceColor;
                  uniform float uSubsurfaceIntensity;
                  uniform vec3 uSkyShadowTint;
                  uniform float uMistDensity;
                  uniform float uMistHeightFalloff;
                  ${LOOKDEV_COMMON_GLSL}`,
                )
                .replace(
                  '#include <color_fragment>',
                  `#include <color_fragment>
                  float hGrad = clamp(vFoliageData.b, 0.0, 1.0);
                  vec3 gradCol;
                  if (uIsFlower > 0.5) {
                    gradCol = hGrad < 0.55
                      ? mix(uBaseColor, uStemColor, hGrad / 0.55)
                      : mix(uStemColor, uTipColor, smoothstep(0.55, 0.72, hGrad));
                  } else if (uIsMoss > 0.5) {
                    gradCol = hGrad > 0.90
                      ? mix(uTipColor, vec3(0.92, 0.96, 0.86), smoothstep(0.90, 0.96, hGrad))
                      : mix(uBaseColor, uTipColor, smoothstep(0.05, 0.80, hGrad));
                  } else {
                    gradCol = mix(uBaseColor, uTipColor, smoothstep(0.02, 0.92, hGrad));
                  }
                  diffuseColor.rgb *= gradCol;`,
                )
                .replace(
                  '#include <opaque_fragment>',
                  `float mCloud = midoriCloudShadow(vLookdevWorldPos.xz, uTime, uWindDir, uCloudShadowStrength);
                  vec3 sssViewDir = normalize(vViewPosition);
                  vec3 sunViewDir = normalize((viewMatrix * vec4(uSunDir, 0.0)).xyz);
                  float backLit = pow(clamp(dot(sssViewDir, -sunViewDir), 0.0, 1.0), 2.8);
                  vec3 sssGlow = diffuseColor.rgb * uSubsurfaceColor * (0.08 + 0.72 * backLit) * vFoliageData.b * mCloud * uSubsurfaceIntensity * 0.65;
                  outgoingLight = outgoingLight * mCloud + sssGlow + uSunColor * (vGustSheen * 0.08 * mCloud);
                  outgoingLight = midoriAerialMist(
                    outgoingLight, vLookdevWorldPos, cameraPosition,
                    uSunDir, uHorizonColor, uSunColor, uMistDensity, uMistHeightFalloff
                  );
                  #include <opaque_fragment>`,
                );
            };

            const mInst = new THREE.InstancedMesh(geo, mat, set.instances.length);
            mInst.castShadow = false;
            mInst.receiveShadow = true;
            for (let i = 0; i < set.instances.length; i++) {
              const inst = set.instances[i];
              dummy.position.set(inst.position[0], inst.position[1], inst.position[2]);
              dummy.rotation.set(0, inst.yaw, 0);
              dummy.scale.set(inst.width, inst.height, inst.width);
              dummy.updateMatrix();
              mInst.setMatrixAt(i, dummy.matrix);
            }
            mInst.instanceMatrix.needsUpdate = true;
            mInst.computeBoundingBox();
            mInst.computeBoundingSphere();
            ctx.contentGroup.add(mInst);
          }
        }
      }

      if (!renderedHeroStand && activeMesh.indices.length > 0) {
        const standObj = buildOpaqueMesh(activeMesh, 0.84, true, true);
        ctx.contentGroup.add(standObj);
      }
      ctx.contentGroup.add(
        createWindMotes(Math.min(48, tileSize * 0.85), 9, 0.5, '#f2d99b', shared),
      );

      // Compute full stand bounds for shadow frustum & camera framing
      const sBox = new THREE.Box3().setFromObject(ctx.contentGroup);
      const center = sBox.getCenter(new THREE.Vector3());
      const size = sBox.getSize(new THREE.Vector3());

      const shadowHalf = tileSize * 0.72;
      ctx.sunLight.shadow.camera.left = -shadowHalf;
      ctx.sunLight.shadow.camera.right = shadowHalf;
      ctx.sunLight.shadow.camera.top = shadowHalf;
      ctx.sunLight.shadow.camera.bottom = -shadowHalf;
      ctx.sunLight.shadow.camera.near = 1.0;
      ctx.sunLight.shadow.camera.far = tileSize * 4.5;
      ctx.sunLight.shadow.camera.updateProjectionMatrix();
      ctx.sunLight.position.copy(center).addScaledVector(shared.uSunDir.value, tileSize * 1.75);
      ctx.sunLight.target.position.copy(center);
      ctx.sunLight.target.updateMatrixWorld();

      // Distant horizon skirt matching biome soil
      const b = standPreview.biome.toLowerCase();
      const vistaCol = b.includes('tsushima') || b.includes('meadow')
        ? '#2c3a18'
        : b.includes('pnw') || b.includes('rainforest')
          ? '#1e2816'
          : b.includes('heath')
            ? '#c8be9f'
            : b.includes('banksia') || b.includes('tuart')
              ? '#a8a08d'
              : b.includes('jarrah') || b.includes('pine')
                ? '#664a34'
                : '#3d392e';
      const vistaGeo = new THREE.PlaneGeometry(1800, 1800);
      vistaGeo.rotateX(-Math.PI / 2);
      const vistaMat = new THREE.MeshStandardMaterial({
        color: vistaCol,
        roughness: 0.98,
        metalness: 0.0,
      });
      applyGroundAtmosphere(vistaMat, shared);
      const vista = new THREE.Mesh(vistaGeo, vistaMat);
      vista.position.set(0, -0.06, 0);
      vista.receiveShadow = true;
      ctx.contentGroup.add(vista);

      const prevTile = ctx.sceneBounds.tileSize;
      const prevWasNature = ctx.sceneBounds.isNature;
      ctx.sceneBounds = {
        center,
        size,
        isNature: true,
        tileSize,
        isTopdown: false,
      };
      if (!prevWasNature || Math.abs(prevTile - tileSize) > 2) {
        applyCameraPreset(cameraPreset);
      }
      return;
    }

    // NATURE PATCH MODE
    if (!naturePreview) return;

    const tileSize = Math.max(8, naturePreview.stats.tile_size);
    const tVerts = naturePreview.terrain.vertices;
    const tPos = Float32Array.from(tVerts.positions);
    const tNrm = Float32Array.from(tVerts.normals);
    const tUv = Float32Array.from(tVerts.uvs);
    const tIdx = Uint32Array.from(naturePreview.terrain.indices);

    const tBox = new THREE.Box3();
    for (let i = 0; i < tPos.length; i += 3) {
      tBox.expandByPoint(new THREE.Vector3(tPos[i], tPos[i + 1], tPos[i + 2]));
    }
    const center = tBox.getCenter(new THREE.Vector3());
    const size = tBox.getSize(new THREE.Vector3());

    // Configure directional shadow frustum across the patch
    const shadowHalf = tileSize * 0.68;
    ctx.sunLight.shadow.camera.left = -shadowHalf;
    ctx.sunLight.shadow.camera.right = shadowHalf;
    ctx.sunLight.shadow.camera.top = shadowHalf;
    ctx.sunLight.shadow.camera.bottom = -shadowHalf;
    ctx.sunLight.shadow.camera.near = 1.0;
    ctx.sunLight.shadow.camera.far = tileSize * 4.2;
    ctx.sunLight.shadow.camera.updateProjectionMatrix();
    ctx.sunLight.position.copy(center).addScaledVector(shared.uSunDir.value, tileSize * 1.65);
    ctx.sunLight.target.position.copy(center);
    ctx.sunLight.target.updateMatrixWorld();

    // Distant horizon skirt matching biome palette so patch blends into vast rolling hills
    const biome = (naturePreview.biome ?? '').toLowerCase();
    const vistaColor = biome.includes('dune')
      ? '#c8be9f'
      : biome.includes('banksia')
        ? '#a7a194'
        : biome.includes('jarrah')
          ? '#6f4531'
          : biome.includes('wetland')
            ? '#38332b'
            : biome.includes('verge')
              ? '#5d6b3b'
              : biome.includes('arid')
                ? '#7c6242'
                : biome.includes('forest')
                  ? '#313820'
                  : '#48562b';
    const skirtGeo = new THREE.CircleGeometry(700, 56);
    skirtGeo.rotateX(-Math.PI / 2);
    const skirtMat = new THREE.MeshStandardMaterial({
      color: vistaColor,
      roughness: 0.98,
      metalness: 0.0,
    });
    applyGroundAtmosphere(skirtMat, shared);
    const skirt = new THREE.Mesh(skirtGeo, skirtMat);
    skirt.position.set(0, tBox.min.y - 0.04, 0);
    skirt.receiveShadow = true;
    ctx.contentGroup.add(skirt);

    // Normal-mapped & biome-shaded terrain mesh
    const terrainGeo = new THREE.BufferGeometry();
    terrainGeo.setAttribute('position', new THREE.BufferAttribute(tPos, 3));
    terrainGeo.setAttribute('normal', new THREE.BufferAttribute(tNrm, 3));
    if (tUv.length > 0) terrainGeo.setAttribute('uv', new THREE.BufferAttribute(tUv, 2));
    terrainGeo.setIndex(new THREE.BufferAttribute(tIdx, 1));

    const terrainMat = new THREE.MeshStandardMaterial({
      color: naturePreview.terrain_albedo ? '#ffffff' : vistaColor,
      roughness: 0.94,
      metalness: 0.0,
    });
    if (naturePreview.terrain_albedo) {
      terrainMat.map = createDataTexture(naturePreview.terrain_albedo, true, false, maxAniso);
    }
    if (naturePreview.terrain_normal) {
      terrainMat.normalMap = createDataTexture(
        naturePreview.terrain_normal,
        false,
        false,
        maxAniso,
      );
      terrainMat.normalScale = new THREE.Vector2(1.3, 1.3);
    }
    applyGroundAtmosphere(terrainMat, shared);
    const terrainMesh = new THREE.Mesh(terrainGeo, terrainMat);
    terrainMesh.receiveShadow = true;
    ctx.contentGroup.add(terrainMesh);

    // Wind parameters from NaturePatch (synchronized with sky clouds & drifting motes)
    const windCfg = naturePreview.wind ?? {
      direction_degrees: 38,
      strength: 0.75,
      speed: 2.1,
      gust_scale: 0.5,
      flutter: 0.75,
    };
    const windRad = THREE.MathUtils.degToRad(windCfg.direction_degrees);
    const windDirVec = new THREE.Vector2(Math.sin(windRad), Math.cos(windRad)).normalize();
    shared.uWindDir.value.copy(windDirVec);
    const windAmp = Math.max(0.2, windCfg.strength);
    const windSpeed = Math.max(0.6, windCfg.speed * 1.15);

    ctx.contentGroup.add(
      createWindMotes(Math.max(12, tileSize * 0.95), 3.6, tBox.min.y, '#f5e1a8', shared),
    );

    const dummy = new THREE.Object3D();
    const instCol = new THREE.Color();

    for (const set of naturePreview.scatter_sets) {
      const proto =
        naturePreview.prototypes[set.layer_index] ??
        naturePreview.prototypes.find((p) => p.name === set.layer_name || p.kind === set.kind);
      const lod0 = proto?.lods[0] ?? proto?.lods.at(-1);
      if (!lod0 || lod0.vertices.positions.length < 9) continue;

      const instances: ScatterInstance[] = [];
      for (const chunk of set.chunks) {
        for (const inst of chunk.instances) {
          instances.push(inst);
        }
      }
      if (instances.length === 0) continue;

      const pPos = Float32Array.from(lod0.vertices.positions);
      const pNrm = Float32Array.from(lod0.vertices.normals);
      const pUv = lod0.vertices.uvs.length > 0 ? Float32Array.from(lod0.vertices.uvs) : null;
      const pIdx = Uint32Array.from(lod0.indices);
      const pvCount = pPos.length / 3;

      const foliageData = new Float32Array(pvCount * 4);
      if (lod0.vertices.colors.length === pvCount * 4) {
        foliageData.set(lod0.vertices.colors);
      } else {
        for (let i = 0; i < pvCount; i++) {
          foliageData[i * 4] = 0.5;
          foliageData[i * 4 + 1] = 0.5;
          foliageData[i * 4 + 2] = Math.min(1, Math.max(0, pPos[i * 3 + 1] * 2));
          foliageData[i * 4 + 3] = 1 - foliageData[i * 4 + 2];
        }
      }

      const geo = new THREE.BufferGeometry();
      geo.setAttribute('position', new THREE.BufferAttribute(pPos, 3));
      geo.setAttribute('normal', new THREE.BufferAttribute(pNrm, 3));
      if (pUv) geo.setAttribute('uv', new THREE.BufferAttribute(pUv, 2));
      geo.setAttribute('aFoliageData', new THREE.BufferAttribute(foliageData, 4));
      geo.setIndex(new THREE.BufferAttribute(pIdx, 1));

      const useAtlas = Boolean(
        !proto?.is_geometric &&
          proto?.alpha_mode?.toLowerCase() !== 'opaque' &&
          proto?.uses_card_atlas &&
          naturePreview.card_atlas,
      );
      const kind = set.kind;
      const isRigid = kind === 'rock' || kind === 'log' || kind === 'litter';
      const baseHex = proto?.color_base ?? '#2f451c';
      const tipHex = proto?.color_tip ?? '#9ec052';

      const mat = new THREE.MeshStandardMaterial({
        color: '#ffffff',
        alphaTest: useAtlas ? 0.36 : 0.0,
        side: isRigid && kind !== 'litter' ? THREE.FrontSide : THREE.DoubleSide,
        roughness: kind === 'rock' ? 0.88 : kind === 'moss' ? 0.92 : 0.68,
        metalness: 0.0,
      });
      if (useAtlas && naturePreview.card_atlas) {
        mat.map = createDataTexture(naturePreview.card_atlas.rgba, true, false, maxAniso);
      }

      mat.onBeforeCompile = (shader) => {
        shader.uniforms.uTime = shared.uTime;
        shader.uniforms.uWindStrength = shared.uWindStrength;
        shader.uniforms.uWindAmp = { value: isRigid ? 0.0 : windAmp };
        shader.uniforms.uWindSpeed = { value: windSpeed };
        shader.uniforms.uWindDir = shared.uWindDir;
        shader.uniforms.uCloudShadowStrength = shared.uCloudShadowStrength;
        shader.uniforms.uBaseColor = { value: new THREE.Color(baseHex) };
        shader.uniforms.uTipColor = { value: new THREE.Color(tipHex) };
        shader.uniforms.uStemColor = { value: new THREE.Color('#4c7a34') };
        shader.uniforms.uUseGradient = { value: useAtlas ? 0.0 : 1.0 };
        shader.uniforms.uIsFlower = { value: !useAtlas && kind === 'flower' ? 1.0 : 0.0 };
        shader.uniforms.uIsRigid = { value: isRigid ? 1.0 : 0.0 };
        shader.uniforms.uSunDir = shared.uSunDir;
        shader.uniforms.uSunColor = shared.uSunColor;
        shader.uniforms.uHorizonColor = shared.uHorizonColor;
        shader.uniforms.uSubsurfaceColor = shared.uSubsurfaceColor;
        shader.uniforms.uSubsurfaceIntensity = shared.uSubsurfaceIntensity;
        shader.uniforms.uSkyShadowTint = shared.uSkyShadowTint;
        shader.uniforms.uMistDensity = shared.uMistDensity;
        shader.uniforms.uMistHeightFalloff = shared.uMistHeightFalloff;

        shader.vertexShader = shader.vertexShader
          .replace(
            '#include <common>',
            `#include <common>
            attribute vec4 aFoliageData;
            varying vec4 vFoliageData;
            varying float vGustSheen;
            varying vec3 vLookdevWorldPos;
            uniform float uTime;
            uniform float uWindStrength;
            uniform float uWindAmp;
            uniform float uWindSpeed;
            uniform vec2 uWindDir;
            ${LOOKDEV_COMMON_GLSL}`,
          )
          .replace(
            '#include <begin_vertex>',
            `#include <begin_vertex>
            vFoliageData = aFoliageData;
            float flex = pow(clamp(1.0 - aFoliageData.w, 0.0, 1.0), 1.38);
            #ifdef USE_INSTANCING
            vec3 instOrigin = vec3(instanceMatrix[3][0], instanceMatrix[3][1], instanceMatrix[3][2]);
            vec2 localWind = normalize(vec2(
              dot(vec2(instanceMatrix[0][0], instanceMatrix[0][2]), uWindDir),
              dot(vec2(instanceMatrix[2][0], instanceMatrix[2][2]), uWindDir)
            ) + vec2(0.0001, 0.0));
            #else
            vec3 instOrigin = vec3(0.0);
            vec2 localWind = uWindDir;
            #endif
            vec2 gustInfo = midoriSampleWindGust(instOrigin.xz, uTime, uWindDir, uWindSpeed);
            float flutter = sin(uTime * 4.6 + instOrigin.x * 3.7 + instOrigin.z * 4.1 + aFoliageData.y * 6.283) * 0.14;
            float bend = (0.07 + 0.36 * gustInfo.x + flutter * (0.18 + 0.14 * gustInfo.y)) * flex * uWindAmp * uWindStrength;
            transformed.x += localWind.x * bend;
            transformed.z += localWind.y * bend;
            transformed.y -= abs(bend) * 0.22 * flex;
            vGustSheen = gustInfo.y * flex * uWindStrength;`,
          )
          .replace(
            '#include <worldpos_vertex>',
            `#include <worldpos_vertex>
            #ifdef USE_INSTANCING
            vLookdevWorldPos = (modelMatrix * instanceMatrix * vec4(transformed, 1.0)).xyz;
            #else
            vLookdevWorldPos = (modelMatrix * vec4(transformed, 1.0)).xyz;
            #endif`,
          );

        shader.fragmentShader = shader.fragmentShader
          .replace(
            '#include <common>',
            `#include <common>
            varying vec4 vFoliageData;
            varying float vGustSheen;
            varying vec3 vLookdevWorldPos;
            uniform float uTime;
            uniform vec2 uWindDir;
            uniform float uCloudShadowStrength;
            uniform vec3 uBaseColor;
            uniform vec3 uTipColor;
            uniform vec3 uStemColor;
            uniform float uUseGradient;
            uniform float uIsFlower;
            uniform float uIsRigid;
            uniform vec3 uSunDir;
            uniform vec3 uSunColor;
            uniform vec3 uHorizonColor;
            uniform vec3 uSubsurfaceColor;
            uniform float uSubsurfaceIntensity;
            uniform vec3 uSkyShadowTint;
            uniform float uMistDensity;
            uniform float uMistHeightFalloff;
            ${LOOKDEV_COMMON_GLSL}`,
          )
          .replace(
            '#include <color_fragment>',
            `#include <color_fragment>
            float ct = clamp(vFoliageData.z, 0.0, 1.0);
            if (uUseGradient > 0.5) {
              vec3 gradCol;
              if (uIsFlower > 0.5) {
                gradCol = ct < 0.42
                  ? mix(uBaseColor, uStemColor, clamp(ct / 0.42, 0.0, 1.0))
                  : mix(uTipColor * 0.88, uTipColor * 1.08, clamp((ct - 0.42) / 0.58, 0.0, 1.0));
              } else {
                gradCol = mix(uBaseColor, uTipColor, pow(ct, 0.82));
              }
              diffuseColor.rgb *= gradCol;
            }
            float rootAo = uIsRigid > 0.5
              ? mix(0.62, 1.0, smoothstep(0.0, 0.35, ct))
              : mix(0.42, 1.0, smoothstep(0.0, 0.48, ct));
            diffuseColor.rgb *= rootAo;`,
          )
          .replace(
            '#include <opaque_fragment>',
            `float grassCloud = midoriCloudShadow(vLookdevWorldPos.xz, uTime, uWindDir, uCloudShadowStrength);
            outgoingLight *= grassCloud;
            if (uIsRigid < 0.5) {
              vec3 sssViewDir = normalize(vViewPosition);
              vec3 sunViewDir = normalize((viewMatrix * vec4(uSunDir, 0.0)).xyz);
              vec3 transDir = normalize(sunViewDir + normal * 0.38);
              float backLit = pow(clamp(dot(sssViewDir, -transDir), 0.0, 1.0), 2.6);
              float tipMask = smoothstep(0.14, 0.92, clamp(vFoliageData.z, 0.0, 1.0));
              vec3 rootCool = diffuseColor.rgb * uSkyShadowTint * (1.0 - tipMask) * 0.24;
              outgoingLight += rootCool;
              outgoingLight += diffuseColor.rgb * uSubsurfaceColor * (0.08 + 0.92 * backLit) * tipMask * grassCloud * uSubsurfaceIntensity;
              outgoingLight += uSunColor * (vGustSheen * 0.16 * tipMask * grassCloud);
            }
            outgoingLight = midoriAerialMist(
              outgoingLight,
              vLookdevWorldPos,
              cameraPosition,
              uSunDir,
              uHorizonColor,
              uSunColor,
              uMistDensity,
              uMistHeightFalloff
            );
            #include <opaque_fragment>`,
          );
      };

      const halfTile = Math.max(4, tileSize * 0.5);
      const heroEyeX = -halfTile * 0.42;
      const heroEyeZ = halfTile * 0.68;
      const instMesh = new THREE.InstancedMesh(geo, mat, instances.length);
      for (let i = 0; i < instances.length; i++) {
        const inst = instances[i];
        let hMul = inst.height;
        if (kind === 'weed' || kind === 'shrub') {
          const dCam = Math.hypot(inst.position[0] - heroEyeX, inst.position[2] - heroEyeZ);
          if (dCam < 1.8) {
            const tClear = Math.max(0, Math.min(1, (dCam - 0.5) / 1.3));
            hMul *= 0.28 + 0.72 * (tClear * tClear * (3 - 2 * tClear));
          }
        }
        dummy.position.set(inst.position[0], inst.position[1], inst.position[2]);
        dummy.rotation.set(0, inst.yaw, 0);
        dummy.scale.set(inst.width, hMul, inst.width);
        dummy.updateMatrix();
        instMesh.setMatrixAt(i, dummy.matrix);

        // Subtle organic per-clump brightness & warm/cool variation
        const v = inst.color_variation - 0.5;
        instCol.setRGB(
          Math.min(1.18, Math.max(0.82, 1 + v * 0.22)),
          Math.min(1.16, Math.max(0.84, 1 + v * 0.16)),
          Math.min(1.14, Math.max(0.82, 1 - v * 0.14)),
        );
        instMesh.setColorAt(i, instCol);
      }
      instMesh.instanceMatrix.needsUpdate = true;
      if (instMesh.instanceColor) instMesh.instanceColor.needsUpdate = true;
      instMesh.castShadow = kind === 'rock' || kind === 'log' || kind === 'weed' || kind === 'shrub';
      instMesh.receiveShadow = true;
      ctx.contentGroup.add(instMesh);
    }

    const prevWasNature = ctx.sceneBounds.isNature;
    ctx.sceneBounds = {
      center,
      size,
      isNature: true,
      tileSize,
      isTopdown: false,
    };
    if (!prevWasNature) {
      applyCameraPreset(cameraPreset);
    }
  }, [mode, lod, maps, layers.bark, layers.leaves, isTopdown, opaqueFoliage, naturePreview, standPreview, standLod, applyCameraPreset, cameraPreset]);

  return (
    <div ref={hostRef} className="midori-foliage-viewport">
      <div className="midori-viewport-hud">
        <div className="midori-hud-group" role="group" aria-label="Lighting mood">
          {(['tsushima', 'pnw', 'golden', 'day', 'mist'] as const).map((m) => (
            <button
              key={m}
              type="button"
              className={mood === m ? 'active' : ''}
              onClick={() => setMood(m)}
            >
              {MOODS[m].label}
            </button>
          ))}
        </div>
        <div className="midori-hud-group" role="group" aria-label="Camera angle">
          <button
            type="button"
            className={cameraPreset === 'hero' ? 'active' : ''}
            onClick={() => {
              setCameraPreset('hero');
              applyCameraPreset('hero');
            }}
          >
            {mode === 'nature' ? 'Field' : 'Hero'}
          </button>
          <button
            type="button"
            className={cameraPreset === 'overview' ? 'active' : ''}
            onClick={() => {
              setCameraPreset('overview');
              applyCameraPreset('overview');
            }}
          >
            Overview
          </button>
        </div>
        <div className="midori-hud-group" role="group" aria-label="Wind and clouds">
          <button
            type="button"
            className={windOn ? 'active' : ''}
            onClick={() => setWindOn((v) => !v)}
          >
            {windOn ? 'Wind' : 'Still'}
          </button>
          <button
            type="button"
            className={cloudsOn ? 'active' : ''}
            onClick={() => setCloudsOn((v) => !v)}
          >
            {cloudsOn ? 'Clouds' : 'Clear'}
          </button>
        </div>
      </div>
      {children}
    </div>
  );
}
