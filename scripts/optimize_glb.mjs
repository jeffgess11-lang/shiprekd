#!/usr/bin/env node
/**
 * SHIPREKD! glTF-Transform + meshoptimizer Pipeline
 * Compresses CC0 .glb models from Kenney, Poly Haven, or OpenGameArt
 * for fast loading on iPad 9th Gen (Safari WebGL2).
 *
 * Requires (optional dev install):
 *   npm install -D @gltf-transform/cli meshoptimizer
 *
 * Usage:
 *   node scripts/optimize_glb.mjs assets/raw/pirate_ship.glb assets/opt/pirate_ship.glb
 */

import { spawnSync } from "child_process";

const [, , input, output] = process.argv;
if (!input || !output) {
  console.error("Usage: node scripts/optimize_glb.mjs <input.glb> <output.glb>");
  process.exit(1);
}

const args = [
  "gltf-transform",
  "optimize",
  input,
  output,
  "--compress", "meshopt",
  "--texture-compress", "webp",
  "--texture-size", "512",
];

console.log("Running:", "npx", args.join(" "));
const res = spawnSync("npx", args, { stdio: "inherit", shell: true });
process.exit(res.status ?? 1);
