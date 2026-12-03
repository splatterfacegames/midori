/**
 * Generate the committed showcase glTF 2.0 (.glb) samples in `samples/`.
 *
 * Uses the compiled `midori` CLI binary (release build by default; override
 * with `MIDORI_BIN=/path/to/midori`) to deterministically regenerate every
 * sample GLB listed in `samples/README.md`, then prints a summary table of
 * sizes, meshes, triangle counts, materials, and embedded textures.
 *
 * Usage:
 *   cargo build --release -p midori-cli
 *   node scripts/generate-samples.mjs
 */

import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, statSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const samplesDir = resolve(root, 'samples');
const tmpNatureDir = resolve(root, 'target/sample_nature_tmp');

function resolveMidoriBin() {
  if (process.env.MIDORI_BIN) {
    return resolve(root, process.env.MIDORI_BIN);
  }
  const exe = process.platform === 'win32' ? 'midori.exe' : 'midori';
  const releaseBin = resolve(root, 'target/release', exe);
  if (existsSync(releaseBin)) return releaseBin;
  const debugBin = resolve(root, 'target/debug', exe);
  if (existsSync(debugBin)) return debugBin;
  throw new Error(
    `midori binary not found at ${releaseBin} or ${debugBin}. Run: cargo build --release -p midori-cli`,
  );
}

const TREE_SAMPLES = [
  {
    output: 'oak.glb',
    species: 'presets/species/oak.toml',
    seed: 42,
    lodPreset: 'mobile',
    textures: true,
  },
  {
    output: 'pine.glb',
    species: 'presets/species/pine.toml',
    seed: 42,
    lodPreset: 'mobile',
    textures: true,
  },
  {
    output: 'palm.glb',
    species: 'presets/species/palm.toml',
    seed: 42,
    lodPreset: 'mobile',
    textures: true,
  },
  {
    output: 'perth_jacaranda_flowering.glb',
    species: 'presets/species/perth_jacaranda.toml',
    state: 'flowering',
    seed: 42,
    lodPreset: 'mobile',
    textures: true,
  },
  {
    output: 'wa_grass_tree.glb',
    species: 'presets/species/wa_grass_tree.toml',
    seed: 42,
    lodPreset: 'mobile',
    textures: true,
  },
  {
    output: 'bistro_curved_hedge.glb',
    species: 'presets/species/bistro_curved_hedge.toml',
    seed: 42,
    lodPreset: 'mobile',
    textures: true,
  },
  {
    output: 'wa_jarrah_opaque.glb',
    species: 'presets/species/wa_jarrah.toml',
    seed: 42,
    lodPreset: 'balanced',
    foliage: 'opaque',
    textures: false,
  },
];

function inspectGlb(filePath) {
  const buf = readFileSync(filePath);
  if (buf.subarray(0, 4).toString('ascii') !== 'glTF') {
    throw new Error(`${filePath}: invalid GLB magic`);
  }
  const version = buf.readUInt32LE(4);
  if (version !== 2) {
    throw new Error(`${filePath}: unexpected glTF version ${version}`);
  }
  const jsonLen = buf.readUInt32LE(12);
  const jsonType = buf.readUInt32LE(16);
  if (jsonType !== 0x4e4f534a) {
    throw new Error(`${filePath}: first chunk is not JSON`);
  }
  const gltf = JSON.parse(buf.subarray(20, 20 + jsonLen).toString('utf8'));
  const lodTris = (gltf.meshes ?? []).map((mesh) =>
    (mesh.primitives ?? []).reduce((sum, prim) => {
      const acc = gltf.accessors[prim.indices];
      return sum + Math.floor((acc?.count ?? 0) / 3);
    }, 0),
  );
  const materials = (gltf.materials ?? []).map((m) => m.name ?? 'unnamed');
  const images = (gltf.images ?? []).map((im) => im.name ?? 'image');
  return {
    bytes: statSync(filePath).size,
    lodTris,
    materials,
    images,
    extensionsUsed: gltf.extensionsUsed ?? [],
  };
}

const midoriBin = resolveMidoriBin();
mkdirSync(samplesDir, { recursive: true });

console.log(`Using midori binary: ${midoriBin}\n`);

const summary = [];

for (const item of TREE_SAMPLES) {
  const outPath = resolve(samplesDir, item.output);
  const args = [
    'generate',
    '--species',
    item.species,
    '--seed',
    String(item.seed),
    '--lod-preset',
    item.lodPreset,
    '--output',
    outPath,
    '--quiet',
  ];
  if (item.state) args.push('--state', item.state);
  if (item.foliage) args.push('--foliage', item.foliage);
  if (item.textures) args.push('--textures');

  execFileSync(midoriBin, args, { cwd: root, stdio: 'inherit' });
  summary.push({ name: item.output, ...inspectGlb(outPath) });
}

// Nature patch preview tile GLB
rmSync(tmpNatureDir, { recursive: true, force: true });
mkdirSync(dirname(tmpNatureDir), { recursive: true });
execFileSync(
  midoriBin,
  [
    'nature',
    '--patch',
    'presets/nature/temperate_forest_floor.toml',
    '--output',
    tmpNatureDir,
    '--no-prototypes',
    '--no-scatter',
  ],
  { cwd: root, stdio: 'inherit' },
);
const naturePreviewOut = resolve(samplesDir, 'temperate_forest_floor_preview.glb');
copyFileSync(resolve(tmpNatureDir, 'preview_tile.glb'), naturePreviewOut);
rmSync(tmpNatureDir, { recursive: true, force: true });
summary.push({ name: 'temperate_forest_floor_preview.glb', ...inspectGlb(naturePreviewOut) });

let totalBytes = 0;
console.log('\nGenerated samples:');
for (const row of summary) {
  totalBytes += row.bytes;
  const mb = (row.bytes / (1024 * 1024)).toFixed(2);
  console.log(
    `  ${row.name.padEnd(36)} ${mb.padStart(6)} MB  lods=${JSON.stringify(row.lodTris).padEnd(22)} mats=[${row.materials.join(', ')}] imgs=${row.images.length}`,
  );
}
console.log(`\nTotal: ${(totalBytes / (1024 * 1024)).toFixed(2)} MB across ${summary.length} files`);
