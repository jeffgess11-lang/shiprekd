use crate::renderer::Renderer;
use std::collections::HashMap;

pub struct BakedMesh {
    /// Flattened triangles: tri_count * 3 * 9 floats (pos.xyz, norm.xyz, col.rgb)
    pub data: Vec<f32>,
}

pub struct MeshLib {
    pub meshes: HashMap<String, BakedMesh>,
}

impl MeshLib {
    pub fn empty() -> Self {
        Self {
            meshes: HashMap::new(),
        }
    }

    pub fn load_from_bin(&mut self, bytes: &[u8]) -> u32 {
        let mut off = 0usize;
        if bytes.len() < 4 {
            return 0;
        }
        let count = read_u32(bytes, &mut off) as usize;
        let mut loaded = 0u32;
        for _ in 0..count {
            if off + 4 > bytes.len() {
                break;
            }
            let name_len = read_u32(bytes, &mut off) as usize;
            if off + name_len + 4 > bytes.len() {
                break;
            }
            let name = String::from_utf8_lossy(&bytes[off..off + name_len]).to_string();
            off += name_len;
            let tri_count = read_u32(bytes, &mut off) as usize;
            let float_count = tri_count * 3 * 9;
            let byte_count = float_count * 4;
            if off + byte_count > bytes.len() {
                break;
            }
            let mut data = Vec::with_capacity(float_count);
            for _ in 0..float_count {
                let b = [bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]];
                data.push(f32::from_le_bytes(b));
                off += 4;
            }
            self.meshes.insert(name, BakedMesh { data });
            loaded += 1;
        }
        loaded
    }

    pub fn draw(
        &self,
        r: &mut Renderer,
        key: &str,
        pos: [f32; 3],
        yaw: f32,
        scale: f32,
        tint: [f32; 3],
        mat_id: f32,
        emissive: f32,
    ) -> bool {
        let Some(mesh) = self.meshes.get(key) else {
            return false;
        };
        let (sy, cy) = yaw.sin_cos();
        let (u0, v0, u1, v1) = Renderer::tile_uv(15);
        let d = &mesh.data;
        let mut i = 0usize;
        while i + 26 < d.len() {
            let xform_p = |idx: usize| -> [f32; 3] {
                let x = d[idx] * scale;
                let y = d[idx + 1] * scale;
                let z = d[idx + 2] * scale;
                [pos[0] + x * cy + z * sy, pos[1] + y, pos[2] - x * sy + z * cy]
            };
            let xform_n = |idx: usize| -> [f32; 3] {
                let nx = d[idx];
                let ny = d[idx + 1];
                let nz = d[idx + 2];
                [nx * cy + nz * sy, ny, -nx * sy + nz * cy]
            };
            let col_at = |idx: usize| -> [f32; 3] {
                [d[idx] * tint[0], d[idx + 1] * tint[1], d[idx + 2] * tint[2]]
            };

            let p0 = xform_p(i);
            let n0 = xform_n(i + 3);
            let c0 = col_at(i + 6);
            let p1 = xform_p(i + 9);
            let n1 = xform_n(i + 12);
            let c1 = col_at(i + 15);
            let p2 = xform_p(i + 18);
            let n2 = xform_n(i + 21);
            let c2 = col_at(i + 24);

            r.push_tri_smooth(
                p0, p1, p2, n0, n1, n2, c0, c1, c2,
                [u0, v0], [u1, v0], [u0, v1],
                mat_id, 0.96, 0.96, 0.96, emissive,
            );
            i += 27;
        }
        true
    }
}

#[inline]
fn read_u32(bytes: &[u8], off: &mut usize) -> u32 {
    let v = u32::from_le_bytes([bytes[*off], bytes[*off + 1], bytes[*off + 2], bytes[*off + 3]]);
    *off += 4;
    v
}
