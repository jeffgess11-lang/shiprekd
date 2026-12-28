#!/usr/bin/env node
/**
 * Zero-dependency GLB 2.0 -> compact binary baker for SHIPREKD! (pure Rust + WebGL2)
 * Parses real CC0 .glb models (positions, normals, PBR baseColorFactor, node transforms),
 * normalizes bottom to y=0 & target height, and writes assets/meshes.bin.
 */
import fs from "fs";
import path from "path";

const MODELS = [
  { key: "stag", file: "stag.glb", targetHeight: 2.35, maxTris: 900 },
  { key: "wolf", file: "wolf.glb", targetHeight: 1.15, maxTris: 850 },
  { key: "bull", file: "bull.glb", targetHeight: 1.35, maxTris: 850 },
  { key: "fox", file: "fox.glb", targetHeight: 0.95, maxTris: 750 },
  { key: "shark", file: "shark.glb", targetHeight: 1.5, maxTris: 900 },
  { key: "fish", file: "fish.glb", targetHeight: 0.55, maxTris: 500 },
  { key: "palm", file: "palm.glb", targetHeight: 6.2, maxTris: 1200 },
  { key: "bush", file: "bush.glb", targetHeight: 1.15, maxTris: 800 },
  { key: "rock", file: "rock.glb", targetHeight: 1.55, maxTris: 500 },
  { key: "ship", file: "ship.glb", targetHeight: 11.5, maxTris: 2600 },
  { key: "bonfire", file: "bonfire.glb", targetHeight: 1.15, maxTris: 900 },
  { key: "boat", file: "boat.glb", targetHeight: 1.05, maxTris: 900 },
];

function parseGlb(buf) {
  const magic = buf.readUInt32LE(0);
  if (magic !== 0x46546c67) throw new Error("Not a valid GLB 2.0 file");
  let offset = 12;
  let json = null;
  let bin = null;
  while (offset < buf.length) {
    const chunkLen = buf.readUInt32LE(offset);
    const chunkType = buf.readUInt32LE(offset + 4);
    offset += 8;
    const chunkData = buf.subarray(offset, offset + chunkLen);
    offset += chunkLen;
    if (chunkType === 0x4e4f534a) {
      json = JSON.parse(chunkData.toString("utf8"));
    } else if (chunkType === 0x004e4942) {
      bin = chunkData;
    }
  }
  return { json, bin };
}

function mat4Identity() {
  return [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
}

function mat4Mul(a, b) {
  const out = new Array(16).fill(0);
  for (let c = 0; c < 4; c++) {
    for (let r = 0; r < 4; r++) {
      out[c * 4 + r] =
        a[r] * b[c * 4] +
        a[4 + r] * b[c * 4 + 1] +
        a[8 + r] * b[c * 4 + 2] +
        a[12 + r] * b[c * 4 + 3];
    }
  }
  return out;
}

function nodeMatrix(node) {
  if (node.matrix && node.matrix.length === 16) return node.matrix;
  const [tx, ty, tz] = node.translation || [0, 0, 0];
  const [qx, qy, qz, qw] = node.rotation || [0, 0, 0, 1];
  const [sx, sy, sz] = node.scale || [1, 1, 1];
  const x2 = qx + qx, y2 = qy + qy, z2 = qz + qz;
  const xx = qx * x2, xy = qx * y2, xz = qx * z2;
  const yy = qy * y2, yz = qy * z2, zz = qz * z2;
  const wx = qw * x2, wy = qw * y2, wz = qw * z2;
  return [
    (1 - (yy + zz)) * sx, (xy + wz) * sx, (xz - wy) * sx, 0,
    (xy - wz) * sy, (1 - (xx + zz)) * sy, (yz + wx) * sy, 0,
    (xz + wy) * sz, (yz - wx) * sz, (1 - (xx + yy)) * sz, 0,
    tx, ty, tz, 1,
  ];
}

function transformPos(m, x, y, z) {
  return [
    m[0] * x + m[4] * y + m[8] * z + m[12],
    m[1] * x + m[5] * y + m[9] * z + m[13],
    m[2] * x + m[6] * y + m[10] * z + m[14],
  ];
}

function transformDir(m, x, y, z) {
  const rx = m[0] * x + m[4] * y + m[8] * z;
  const ry = m[1] * x + m[5] * y + m[9] * z;
  const rz = m[2] * x + m[6] * y + m[10] * z;
  const l = Math.hypot(rx, ry, rz) || 1;
  return [rx / l, ry / l, rz / l];
}

function readAccessor(json, bin, idx) {
  const acc = json.accessors[idx];
  const bv = json.bufferViews[acc.bufferView];
  const compCounts = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4 };
  const nComp = compCounts[acc.type] || 1;
  const base = (bv.byteOffset || 0) + (acc.byteOffset || 0);
  const compBytes = acc.componentType === 5126 ? 4 : acc.componentType === 5125 ? 4 : acc.componentType === 5123 ? 2 : 1;
  const stride = bv.byteStride || nComp * compBytes;
  const out = [];
  for (let i = 0; i < acc.count; i++) {
    const p = base + i * stride;
    if (acc.componentType === 5126) {
      for (let c = 0; c < nComp; c++) out.push(bin.readFloatLE(p + c * 4));
    } else if (acc.componentType === 5125) {
      out.push(bin.readUInt32LE(p));
    } else if (acc.componentType === 5123) {
      out.push(bin.readUInt16LE(p));
    } else if (acc.componentType === 5121) {
      out.push(bin.readUInt8(p));
    }
  }
  return { data: out, nComp, count: acc.count };
}

function linearToSrgb(c) {
  return Math.max(0, Math.min(1, Math.pow(Math.max(0, c), 1 / 2.2)));
}

function extractTriangles(glbPath, targetHeight, maxTris) {
  const buf = fs.readFileSync(glbPath);
  const { json, bin } = parseGlb(buf);
  const tris = []; // each: [v0, v1, v2] where v = [px,py,pz,nx,ny,nz,cr,cg,cb]

  function visitNode(nodeIdx, parentMat) {
    const node = json.nodes[nodeIdx];
    const worldMat = mat4Mul(parentMat, nodeMatrix(node));
    if (node.mesh !== undefined && json.meshes && json.meshes[node.mesh]) {
      const mesh = json.meshes[node.mesh];
      for (const prim of mesh.primitives || []) {
        if ((prim.mode !== undefined && prim.mode !== 4) || prim.attributes.POSITION === undefined) continue;
        const pos = readAccessor(json, bin, prim.attributes.POSITION);
        const norm = prim.attributes.NORMAL !== undefined ? readAccessor(json, bin, prim.attributes.NORMAL) : null;
        const idx = prim.indices !== undefined ? readAccessor(json, bin, prim.indices).data : null;

        let col = [0.78, 0.72, 0.62];
        if (prim.material !== undefined && json.materials && json.materials[prim.material]) {
          const mat = json.materials[prim.material];
          const bcf = mat.pbrMetallicRoughness && mat.pbrMetallicRoughness.baseColorFactor;
          if (bcf && bcf.length >= 3) {
            col = [linearToSrgb(bcf[0]), linearToSrgb(bcf[1]), linearToSrgb(bcf[2])];
          }
        }

        const count = idx ? idx.length : pos.count;
        for (let t = 0; t + 2 < count; t += 3) {
          const i0 = idx ? idx[t] : t;
          const i1 = idx ? idx[t + 1] : t + 1;
          const i2 = idx ? idx[t + 2] : t + 2;
          const p0 = transformPos(worldMat, pos.data[i0 * 3], pos.data[i0 * 3 + 1], pos.data[i0 * 3 + 2]);
          const p1 = transformPos(worldMat, pos.data[i1 * 3], pos.data[i1 * 3 + 1], pos.data[i1 * 3 + 2]);
          const p2 = transformPos(worldMat, pos.data[i2 * 3], pos.data[i2 * 3 + 1], pos.data[i2 * 3 + 2]);
          let n0, n1, n2;
          if (norm) {
            n0 = transformDir(worldMat, norm.data[i0 * 3], norm.data[i0 * 3 + 1], norm.data[i0 * 3 + 2]);
            n1 = transformDir(worldMat, norm.data[i1 * 3], norm.data[i1 * 3 + 1], norm.data[i1 * 3 + 2]);
            n2 = transformDir(worldMat, norm.data[i2 * 3], norm.data[i2 * 3 + 1], norm.data[i2 * 3 + 2]);
          } else {
            const e1x = p1[0] - p0[0], e1y = p1[1] - p0[1], e1z = p1[2] - p0[2];
            const e2x = p2[0] - p0[0], e2y = p2[1] - p0[1], e2z = p2[2] - p0[2];
            const nx = e1y * e2z - e1z * e2y;
            const ny = e1z * e2x - e1x * e2z;
            const nz = e1x * e2y - e1y * e2x;
            const nl = Math.hypot(nx, ny, nz) || 1;
            n0 = n1 = n2 = [nx / nl, ny / nl, nz / nl];
          }
          tris.push([
            [p0[0], p0[1], p0[2], n0[0], n0[1], n0[2], col[0], col[1], col[2]],
            [p1[0], p1[1], p1[2], n1[0], n1[1], n1[2], col[0], col[1], col[2]],
            [p2[0], p2[1], p2[2], n2[0], n2[1], n2[2], col[0], col[1], col[2]],
          ]);
        }
      }
    }
    if (node.children) {
      for (const ch of node.children) visitNode(ch, worldMat);
    }
  }

  const scene = (json.scenes && json.scenes[json.scene || 0]) || { nodes: [0] };
  for (const ni of scene.nodes || []) visitNode(ni, mat4Identity());

  if (tris.length === 0) return [];

  // Normalize bounds: center XZ at 0, ground minY at 0, scale height -> targetHeight
  let minX = Infinity, maxX = -Infinity, minY = Infinity, maxY = -Infinity, minZ = Infinity, maxZ = -Infinity;
  for (const tri of tris) {
    for (const v of tri) {
      if (v[0] < minX) minX = v[0]; if (v[0] > maxX) maxX = v[0];
      if (v[1] < minY) minY = v[1]; if (v[1] > maxY) maxY = v[1];
      if (v[2] < minZ) minZ = v[2]; if (v[2] > maxZ) maxZ = v[2];
    }
  }
  const cx = (minX + maxX) * 0.5;
  const cz = (minZ + maxZ) * 0.5;
  const h = Math.max(0.001, maxY - minY);
  const scale = targetHeight / h;

  const out = [];
  const stride = Math.max(1, Math.ceil(tris.length / maxTris));
  for (let i = 0; i < tris.length; i += stride) {
    const tri = tris[i];
    out.push(tri.map((v) => [
      (v[0] - cx) * scale,
      (v[1] - minY) * scale,
      (v[2] - cz) * scale,
      v[3], v[4], v[5],
      v[6], v[7], v[8],
    ]));
  }
  return out;
}

const glbDir = path.resolve("assets/glb");
const chunks = [];
const valid = [];

for (const m of MODELS) {
  const full = path.join(glbDir, m.file);
  if (!fs.existsSync(full)) {
    console.warn("Missing:", full);
    continue;
  }
  const tris = extractTriangles(full, m.targetHeight, m.maxTris);
  console.log(`Baked ${m.key}: ${tris.length} tris`);
  valid.push({ key: m.key, tris });
}

// Header: u32 count
const hdr = Buffer.alloc(4);
hdr.writeUInt32LE(valid.length, 0);
chunks.push(hdr);

for (const m of valid) {
  const nameBuf = Buffer.from(m.key, "utf8");
  const meta = Buffer.alloc(4 + nameBuf.length + 4);
  meta.writeUInt32LE(nameBuf.length, 0);
  nameBuf.copy(meta, 4);
  meta.writeUInt32LE(m.tris.length, 4 + nameBuf.length);
  chunks.push(meta);

  const fbuf = Buffer.alloc(m.tris.length * 3 * 9 * 4);
  let off = 0;
  for (const tri of m.tris) {
    for (const v of tri) {
      for (let k = 0; k < 9; k++) {
        fbuf.writeFloatLE(v[k], off);
        off += 4;
      }
    }
  }
  chunks.push(fbuf);
}

const outPath = path.resolve("assets/meshes.bin");
const finalBuf = Buffer.concat(chunks);
fs.writeFileSync(outPath, finalBuf);
console.log(`Wrote ${outPath} (${finalBuf.length} bytes, ${(finalBuf.length / 1024).toFixed(1)} KB)`);
