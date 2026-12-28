#!/usr/bin/env node
/**
 * SHIPREKD! CC0 Asset Fetcher
 * Uses the official public APIs of:
 *   - Poly Haven (https://api.polyhaven.com) — CC0 PBR textures & HDRIs
 *   - ambientCG v3 (https://ambientcg.com/api/v3/assets) — CC0 PBR materials
 *
 * Usage:
 *   node scripts/fetch_assets.js polyhaven sand textures
 *   node scripts/fetch_assets.js polyhaven sunset hdris
 *   node scripts/fetch_assets.js ambientcg thatch
 *   node scripts/fetch_assets.js ambientcg wood
 */

const https = require("https");

const UA = "SHIPREKD-AssetFetcher/1.0 (https://github.com/jeffgess11-lang/shiprekd)";

function getJson(url) {
  return new Promise((resolve, reject) => {
    const req = https.get(url, { headers: { "User-Agent": UA } }, (res) => {
      if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
        return resolve(getJson(res.headers.location));
      }
      if (res.statusCode !== 200) {
        return reject(new Error(`HTTP ${res.statusCode} for ${url}`));
      }
      const chunks = [];
      res.on("data", (c) => chunks.push(c));
      res.on("end", () => {
        try {
          resolve(JSON.parse(Buffer.concat(chunks).toString("utf8")));
        } catch (err) {
          reject(err);
        }
      });
    });
    req.on("error", reject);
  });
}

async function runPolyHaven(query, type = "textures") {
  const url = `https://api.polyhaven.com/assets?t=${encodeURIComponent(type)}`;
  const data = await getJson(url);
  const q = query.toLowerCase();
  const matches = Object.entries(data)
    .filter(([slug, meta]) => {
      const name = (meta.name || "").toLowerCase();
      const cats = (meta.categories || []).join(" ").toLowerCase();
      return slug.toLowerCase().includes(q) || name.includes(q) || cats.includes(q);
    })
    .slice(0, 8);

  console.log(`Poly Haven (${type}) matches for "${query}":`);
  for (const [slug, meta] of matches) {
    console.log(`  - ${slug}: ${meta.name} (categories: ${(meta.categories || []).join(", ")})`);
  }
  if (matches.length > 0) {
    const firstSlug = matches[0][0];
    console.log(`\nFiles URL for top match "${firstSlug}": https://api.polyhaven.com/files/${firstSlug}`);
  }
}

async function runAmbientCG(query) {
  const url = `https://ambientcg.com/api/v3/assets?type=material&q=${encodeURIComponent(query)}&sort=popular&limit=8&include=downloads`;
  const data = await getJson(url);
  const assets = data.foundAssets || [];
  console.log(`ambientCG v3 material matches for "${query}":`);
  for (const a of assets) {
    const dl = (a.downloads || []).find((d) => d.resolution === "1K" && d.fileFormat === "PNG")
      || (a.downloads || []).find((d) => d.resolution === "1K")
      || (a.downloads || [])[0];
    console.log(`  - ${a.assetId}${dl ? ` [${dl.resolution} ${dl.fileFormat}]: ${dl.downloadLink}` : ""}`);
  }
}

(async () => {
  const [, , source = "polyhaven", query = "sand", type = "textures"] = process.argv;
  if (source === "polyhaven") {
    await runPolyHaven(query, type);
  } else if (source === "ambientcg") {
    await runAmbientCG(query);
  } else {
    console.error("Usage: node scripts/fetch_assets.js <polyhaven|ambientcg> <query> [textures|hdris|models]");
    process.exit(1);
  }
})().catch((err) => {
  console.error("Fetch error:", err.message);
  process.exit(1);
});
