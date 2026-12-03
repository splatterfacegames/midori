// @vitest-environment node
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it, beforeAll } from 'vitest';
import { MidoriModel } from './model';
import { NATURE_PRESETS, PRESETS, STAND_PRESETS } from './presets';
import { getParam, setParam } from './species';
import type { SpeciesJson } from './species';

const wasmPath = fileURLToPath(new URL('./wasm/midori_wasm_bg.wasm', import.meta.url));
const wasmBytes = () => readFileSync(wasmPath);

describe('MidoriModel', () => {
  let model: MidoriModel;

  beforeAll(async () => {
    model = await MidoriModel.create(wasmBytes());
  });

  it('loads the oak preset and generates LOD meshes', () => {
    const state = model.getState();
    expect(state.json?.species.name).toBe('Oak');
    expect(state.lods?.length).toBeGreaterThanOrEqual(2);
    expect(state.stats?.stem_count).toBeGreaterThan(0);
    expect(state.stats?.leaf_count).toBeGreaterThan(0);
    for (const lod of state.lods ?? []) {
      expect(lod.triangle_count).toBeGreaterThan(0);
      expect(lod.submeshes.length).toBeGreaterThan(0);
    }
  });

  it('generates deterministic material maps for the loaded species', () => {
    const maps = model.getState().maps;
    expect(maps).not.toBeNull();
    for (const map of [maps!.bark_albedo, maps!.bark_normal, maps!.leaf_card]) {
      // PNG encoding for the materials strip / file inspection.
      expect(map.png).toBeInstanceOf(Uint8Array);
      expect([...map.png!.slice(0, 4)]).toEqual([0x89, 0x50, 0x4e, 0x47]);
      // Raw RGBA8 for direct viewport texture upload — the same bake.
      const rgba = map.rgba;
      expect(rgba.width).toBeGreaterThan(0);
      expect(rgba.height).toBeGreaterThan(0);
      expect(rgba.data).toBeInstanceOf(Uint8Array);
      expect(rgba.data.length).toBe(rgba.width * rgba.height * 4);
    }
    // Map resolution follows the species' [textures] params.
    const oak = model.getState().json;
    expect(oak?.textures.resolution).toBe(maps!.bark_albedo.rgba.width);
  });

  it('bakes a crown impostor on the last LOD', () => {
    const lods = model.getState().lods ?? [];
    const last = lods[lods.length - 1];
    expect(last.name).toBe('Impostor');
    const impostor = last.submeshes.find((sub) => sub.material === 'impostor');
    expect(impostor).toBeDefined();
    expect(impostor!.index_count).toBeGreaterThan(0);
    expect(last.impostor_atlas).toBeDefined();
    // PNG encoding for the materials strip.
    expect([...last.impostor_atlas!.png!.slice(0, 4)]).toEqual([0x89, 0x50, 0x4e, 0x47]);
    // Raw RGBA8 copy for direct viewport upload: 2:1 front|side atlas.
    const atlas = last.impostor_atlas!.rgba;
    expect(atlas.width).toBe(atlas.height * 2);
    expect(atlas.data.length).toBe(atlas.width * atlas.height * 4);
    expect(atlas.data.some((b, i) => i % 4 === 3 && b > 0)).toBe(true);
  });

  it('is deterministic for the same seed', () => {
    const first = model.getState().lods;
    model.setSeed(7);
    const a = model.getState().lods;
    model.setSeed(7);
    const b = model.getState().lods;
    expect(a?.length).toBe(b?.length);
    expect(a?.[0]?.triangle_count).toBe(b?.[0]?.triangle_count);
    expect(first).not.toBeNull();
  });

  it('edits a parameter and keeps TOML/JSON in sync', () => {
    model.loadPreset('pine');
    const before = model.getState().json?.trunk.height ?? 0;
    model.updateParam('trunk.height', before + 2);
    const state = model.getState();
    expect(state.json?.trunk.height).toBe(before + 2);
    expect(state.toml).toContain(`height = ${before + 2}`);
    expect(state.paramError).toBeNull();
  });

  it('round-trips species JSON through the engine', () => {
    const json = model.getState().json;
    expect(json).not.toBeNull();
    model.updateParam('species.name', 'Test Pine');
    expect(model.getState().json?.species.name).toBe('Test Pine');
    expect(model.getState().toml).toContain('name = "Test Pine"');
  });

  it('applies and rejects TOML source edits', () => {
    const state = model.getState();
    model.editSource('[species]\nname = "Broken"\n[trunk]\nheight = 5.0\nradius = 0.3\n');
    expect(model.getState().sourceDirty).toBe(true);
    expect(model.applySource()).toBe(true);
    expect(model.getState().json?.species.name).toBe('Broken');
    expect(model.getState().sourceDirty).toBe(false);

    model.editSource('this is not toml at all');
    expect(model.applySource()).toBe(false);
    expect(model.getState().sourceError).toBeTruthy();
    // Failed apply keeps the last good document live.
    expect(model.getState().json?.species.name).toBe('Broken');
    model.revertSource();
    expect(model.getState().sourceDirty).toBe(false);
  });

  it('toggles branch levels off and back on', () => {
    model.loadPreset('oak');
    model.setBranchLevel('level3', false);
    expect(model.getState().json?.branches.level3).toBeUndefined();
    model.setBranchLevel('level3', true);
    expect(model.getState().json?.branches.level3).toBeDefined();
  });

  it('exports GLB and glTF parts', () => {
    const glb = model.exportFiles(3, 'glb', 'oak');
    expect(glb).toHaveLength(1);
    expect(glb[0].name).toBe('oak.glb');
    // GLB magic
    expect([...glb[0].data.slice(0, 4)]).toEqual([0x67, 0x6c, 0x54, 0x46]);

    const parts = model.exportFiles(3, 'gltf', 'oak');
    expect(parts.map((f) => f.name).sort()).toEqual(['oak.bin', 'oak.gltf']);
    const gltf = JSON.parse(new TextDecoder().decode(parts.find((f) => f.name === 'oak.gltf')!.data));
    expect(gltf.buffers[0].uri).toBe('oak.bin');
    expect(gltf.meshes.length).toBeGreaterThan(0);
  });

  it('embeds material maps only when requested', () => {
    const textured = model.exportFiles(3, 'gltf', 'oak', true);
    const gltf = JSON.parse(
      new TextDecoder().decode(textured.find((f) => f.name === 'oak.gltf')!.data),
    );
    expect(gltf.images.length).toBeGreaterThanOrEqual(3); // bark albedo + normal, leaf card (+impostor atlas)
    expect(gltf.textures.length).toBe(gltf.images.length);
    const materials = gltf.materials.map((m: { name?: string }) => m.name);
    expect(materials).toContain('bark');
    expect(materials).toContain('leaves');
    // Textured impostor materials are named per-LOD ("impostor_Low").
    expect(materials.some((n: string) => n.startsWith('impostor'))).toBe(true);
    // Leaf + impostor primitives must not share the bark material.
    const leafPrimitive = gltf.meshes
      .flatMap((m: { primitives: unknown[] }) => m.primitives)
      .find((p: { material: number }) => gltf.materials[p.material].name === 'leaves');
    expect(leafPrimitive).toBeDefined();

    const plain = model.exportFiles(3, 'gltf', 'oak', false);
    const plainGltf = JSON.parse(
      new TextDecoder().decode(plain.find((f) => f.name === 'oak.gltf')!.data),
    );
    // The impostor atlases embed regardless — they are the impostor's content.
    expect(plainGltf.images?.map((i: { name: string }) => i.name)).toEqual([
      'impostor_lod2',
      'impostor_lod3',
    ]);
    expect(plainGltf.materials.length).toBe(4);
    const plainNames = plainGltf.materials.map((m: { name?: string }) => m.name);
    expect(plainNames.slice(0, 2)).toEqual(['bark', 'leaves']);
    expect(plainNames[2]).toMatch(/^impostor_/);
    expect(plainNames[3]).toMatch(/^impostor_/);
  });

  it(
    'loads dichotomous, top-down, maple, ginkgo, and bistro ornamental presets',
    () => {
      for (const id of [
        'joshua_prototype',
        'topdown_conifer',
        'japanese_maple',
        'ginkgo',
        'linden',
        'italian_cypress',
        'bistro_box_hedge',
        'bistro_curved_hedge',
        'bistro_topiary_ball',
        'paris_flower_mound',
        'paris_hanging_cascade',
        'english_ivy',
        'bird_of_paradise',
      ]) {
        model.loadPreset(id);
        expect(model.getState().sourceError).toBeNull();
        expect(model.getState().lods?.[0]?.triangle_count).toBeGreaterThan(0);
      }
    },
    120_000,
  );

  it(
    'loads rosette, inflorescence, layered-bark and planted Western Australian presets',
    () => {
      for (const id of [
        'wa_grass_tree',
        'wa_zamia',
        'wa_kangaroo_paw',
        'wa_firewood_banksia',
        'wa_marri',
        'wa_karri',
        'wa_swamp_paperbark',
        'wa_sheoak',
        'perth_jacaranda',
        'perth_canary_island_date_palm',
      ]) {
        model.loadPreset(id);
        expect(model.getState().sourceError).toBeNull();
        expect(model.getState().lods?.[0]?.triangle_count).toBeGreaterThan(0);
      }
    },
    120_000,
  );

  it('keeps native and planted presets in separate library groups', () => {
    const wa = PRESETS.filter((p) => p.group === 'wa_native');
    const planted = PRESETS.filter((p) => p.group === 'perth_planted');
    expect(wa.length).toBe(29);
    expect(planted.length).toBe(20);
    expect(wa.every((p) => p.id.startsWith('wa_'))).toBe(true);
    expect(planted.every((p) => p.id.startsWith('perth_'))).toBe(true);
  });

  it('switches named seasonal/condition states live and exposes extra maps', () => {
    model.loadPreset('perth_jacaranda');
    expect(model.getState().availableStates).toEqual(['bare', 'flowering']);
    expect(model.getState().selectedState).toBeNull();
    model.selectState('flowering');
    expect(model.getState().selectedState).toBe('flowering');
    expect(model.getState().maps?.organ_albedo).toBeDefined();
    expect(model.getState().lods?.[0]?.submeshes.some((s) => s.material === 'organ')).toBe(true);

    model.loadPreset('wa_flooded_gum');
    expect(model.getState().maps?.upper_bark_albedo).toBeDefined();
    expect(model.getState().lods?.[0]?.submeshes.some((s) => s.material === 'upper_bark')).toBe(true);

    model.loadPreset('perth_cotton_palm');
    expect(model.getState().availableStates).toEqual(['untrimmed']);
    model.selectState('untrimmed');
    expect(model.getState().lods?.[0]?.triangle_count).toBeGreaterThan(200);
  }, 60_000);

  it('previews pampas_meadow, alpine_meadow, and perth_verge_lawn with card atlas and soil maps', () => {
    for (const id of ['pampas_meadow', 'alpine_meadow', 'perth_verge_lawn']) {
      const preset = NATURE_PRESETS.find((p) => p.id === id);
      expect(preset).toBeDefined();
      expect(model.loadNatureToml(preset!.toml, preset!.label)).toBe(true);
      expect(model.getState().json).toBeNull();
      const preview = model.getState().naturePreview;
      expect(preview).not.toBeNull();
      expect(preview!.card_atlas).toBeDefined();
      expect(preview!.card_atlas!.rgba.width).toBeGreaterThan(0);
      expect(preview!.terrain_albedo?.width).toBeGreaterThan(0);
      expect(preview!.terrain_normal?.width).toBeGreaterThan(0);
      expect(preview!.prototypes.some((p) => p.uses_card_atlas)).toBe(true);
    }
  });

  it('generates opaque single-tree foliage with zero alpha materials and previews all 9 volumetric stands', () => {
    model.loadPreset('wa_jarrah');
    model.setFoliageMode('opaque');
    expect(model.getState().foliageMode).toBe('opaque');
    expect(model.getState().lods?.[0]?.triangle_count).toBeGreaterThan(200);
    const glb = model.exportFiles(42, 'glb', 'wa_jarrah_opaque', false);
    expect([...glb[0].data.slice(0, 4)]).toEqual([0x67, 0x6c, 0x54, 0x46]);
    model.setFoliageMode('cutout');

    expect(STAND_PRESETS.length).toBe(9);
    expect(STAND_PRESETS.find((p) => p.id === 'got_tsushima_meadow')?.groundRgb).toEqual([
      0.22, 0.25, 0.13,
    ]);
    expect(STAND_PRESETS.find((p) => p.id === 'pnw_old_growth_rainforest')?.groundRgb).toEqual([
      0.14, 0.11, 0.08,
    ]);
    for (const preset of STAND_PRESETS) {
      model.loadStandPreset(preset.id);
      const st = model.getState();
      expect(st.mode).toBe('stand');
      expect(st.standPreview).not.toBeNull();
      expect(st.standPreview!.stats.total_stems).toBeGreaterThanOrEqual(8);
      expect(st.standPreview!.lod0.triangle_count).toBeGreaterThan(200);
      expect(st.standPreview!.lod1.triangle_count).toBeGreaterThan(20);
      expect(st.standPreview!.lod2.triangle_count).toBeGreaterThan(4);
    }
    model.selectStandLod(1);
    expect(model.getState().standLod).toBe(1);
    model.toggleStandTrack();
    expect(model.getState().standTrack).toBe(false);
  }, 60_000);

  it('loads GoT & PNW hero trees with AAA maps and zero-alpha 3D nature patches', () => {
    model.loadPreset('got_windswept_oak');
    const oakMaps = model.getState().maps;
    expect(oakMaps?.leaf_normal?.rgba.width).toBeGreaterThan(0);
    expect(oakMaps?.leaf_back_albedo?.rgba.width).toBeGreaterThan(0);
    expect(oakMaps?.leaf_roughness_transmission?.rgba.width).toBeGreaterThan(0);
    expect(oakMaps?.bark_coating?.rgba.width).toBeGreaterThan(0);

    for (const id of ['got_windswept_meadow', 'pnw_rainforest_floor']) {
      const preset = NATURE_PRESETS.find((p) => p.id === id);
      expect(preset).toBeDefined();
      expect(model.loadNatureToml(preset!.toml, preset!.label)).toBe(true);
      const preview = model.getState().naturePreview;
      expect(preview).not.toBeNull();
      expect(preview!.prototypes.length).toBeGreaterThanOrEqual(4);
      const geoCount = preview!.prototypes.filter((p) => p.is_geometric && p.alpha_mode === 'opaque').length;
      expect(geoCount).toBeGreaterThanOrEqual(id === 'got_windswept_meadow' ? 6 : 4);
      if (id === 'pnw_rainforest_floor') {
        expect(geoCount).toBe(preview!.prototypes.length);
      }
    }
  }, 90_000);
});

describe('species param helpers', () => {
  it('getParam resolves dotted paths', () => {
    const species = { trunk: { height: 6 }, branches: { level1: { angle: 55 } } } as unknown as SpeciesJson;
    expect(getParam(species, 'trunk.height')).toBe(6);
    expect(getParam(species, 'branches.level1.angle')).toBe(55);
    expect(getParam(species, 'branches.level9.count')).toBeUndefined();
  });

  it('setParam returns a new object without mutating the input', () => {
    const species = { trunk: { height: 6 } } as unknown as SpeciesJson;
    const next = setParam(species, 'trunk.height', 9);
    expect(species.trunk.height).toBe(6);
    expect(next.trunk.height).toBe(9);
  });
});
