# SHIPREKD! 3D & PBR Asset Pipeline

All 8 tools/libraries integrated or wired for **SHIPREKD!** (targeting 60 FPS on iPad 9th Gen Safari WebGL2):

| Tool / Library | Role in SHIPREKD! | Status |
|---|---|---|
| **ArmorPaint** (`github.com/armory3d/armorpaint`) | Channel-packed **ORM** (`R = AO`, `G = Roughness`, `B = Metallic`) PBR workflow | **Active in `src/renderer.rs`** (`u_orm_atlas` bound on `TEXTURE2`, per-pixel roughness/AO/metallic per tile) |
| **Poly Haven** (`polyhaven.com`) | CC0 HDRIs & PBR textures (sand, bark, wood, sunset skies) | **Calibrated PBR curves + live fetcher** (`node scripts/fetch_assets.js polyhaven sand textures`) |
| **ambientCG** (`ambientcg.com`) | CC0 PBR materials (`api/v3/assets`) | **Live fetcher** (`node scripts/fetch_assets.js ambientcg thatch`) |
| **glTF-Transform** (`gltf-transform.dev`) | `dedup` + `prune` + `meshopt` + `webp` 512px optimization | **Wired** (`node scripts/optimize_glb.mjs in.glb out.glb`) |
| **meshoptimizer** (`meshoptimizer.org`) | Vertex cache reuse, quantization & geometry compression | **Wired via `gltf-transform --compress meshopt`** + distance/LOD culling in `src/lib.rs` |
| **MeshLab** (`meshlab.net`) | Decimation, normal cleanup & AO baking for custom hero meshes | External authoring step before `optimize_glb.mjs` |
| **Kenney Assets** (`kenney.nl/assets`) | CC0 stylized 3D packs (*Survival Kit*, *Pirate Kit*, *Nature Kit*) in `.glb` | Reference silhouette/palette + compatible with `optimize_glb.mjs` |
| **OpenGameArt** (`opengameart.org`) | CC0/open SFX, music loops, retro overlays | Compatible drop-in source for audio/UI |
