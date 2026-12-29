use crate::mesh_lib::MeshLib;
use crate::renderer::Renderer;
use crate::world::{
    Canoe, Entity, EntityKind, PlacedBuilding, ResourceKind, ResourceNode, SupplyDrop,
    TreasureChest, Vehicle, VehicleKind, WorldState,
};

#[inline]
fn rot_y(v: [f32; 3], yaw: f32) -> [f32; 3] {
    let (s, c) = yaw.sin_cos();
    [v[0] * c + v[2] * s, v[1], -v[0] * s + v[2] * c]
}

#[inline]
fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn xf(base: [f32; 3], yaw: f32, local: [f32; 3]) -> [f32; 3] {
    add3(base, rot_y(local, yaw))
}

#[inline]
fn norm3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(0.0001);
    [v[0] / l, v[1] / l, v[2] / l]
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let u = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u]
}

// ============================================================
// STAGE 1: 10x CAMERA-CENTERED SMOOTH+CRISP TERRAIN & OCEAN
// ============================================================
pub fn draw_ocean(r: &mut Renderer, cam: [f32; 3], y_off: f32) {
    let (u0, v0, u1, v1) = Renderer::tile_uv(1);
    let n = [0.0, 1.0, 0.0];
    let col = [0.10, 0.56, 0.78];
    let step = 24.0;
    let cx = (cam[0] / step).floor() * step;
    let cz = (cam[2] / step).floor() * step;
    let half = 240.0;
    let mut x = cx - half;
    while x < cx + half {
        let mut z = cz - half;
        while z < cz + half {
            let p00 = [x, -0.45 + y_off, z];
            let p10 = [x + step, -0.45 + y_off, z];
            let p01 = [x, -0.45 + y_off, z + step];
            let p11 = [x + step, -0.45 + y_off, z + step];
            r.push_tri_smooth(p00, p01, p10, n, n, n, col, col, col, [u0, v0], [u0, v1], [u1, v0], 5.0, 1.0, 1.0, 1.0, 0.0);
            r.push_tri_smooth(p10, p01, p11, n, n, n, col, col, col, [u1, v0], [u0, v1], [u1, v1], 5.0, 1.0, 1.0, 1.0, 0.0);
            z += step;
        }
        x += step;
    }
}

pub fn draw_terrain(r: &mut Renderer, world: &WorldState, cam: [f32; 3], step_i: usize) {
    let step = (step_i.max(2) as f32) * 1.5;
    let (u0, v0, u1, v1) = Renderer::tile_uv(0);

    let sample = |x: f32, z: f32| -> ([f32; 3], [f32; 3], [f32; 3], f32, f32) {
        let h = world.terrain_height(x, z);
        let hx = world.terrain_height(x + 1.8, z) - world.terrain_height(x - 1.8, z);
        let hz = world.terrain_height(x, z + 1.8) - world.terrain_height(x, z - 1.8);
        let n = norm3([-hx, 3.6, -hz]);
        let slope = 1.0 - n[1];

        let wet_sand = [0.68, 0.58, 0.36];
        let dry_sand = [0.95, 0.85, 0.56];
        let meadow = [0.34, 0.66, 0.22];
        let jungle = [0.19, 0.48, 0.16];
        let canyon_red = [0.74, 0.36, 0.22];
        let cliff_rock = [0.42, 0.40, 0.42];
        let volcano_rock = [0.24, 0.22, 0.26];

        let mut col = if h < 0.08 {
            wet_sand
        } else if h < 1.35 {
            lerp3(wet_sand, dry_sand, (h - 0.08) / 1.27)
        } else if h < 2.9 {
            lerp3(dry_sand, meadow, (h - 1.35) / 1.55)
        } else if h < 11.5 {
            lerp3(meadow, jungle, (h - 2.9) / 8.6)
        } else if h < 22.0 {
            lerp3(jungle, cliff_rock, (h - 11.5) / 10.5)
        } else {
            lerp3(cliff_rock, volcano_rock, (h - 22.0) / 14.0)
        };

        // Eastern Red Canyon biome tint
        if x > 72.0 && x < 148.0 && z > -115.0 && z < 115.0 && h > 0.6 {
            col = lerp3(col, canyon_red, 0.68);
        }
        // Steep slopes show exposed chiseled rock
        if slope > 0.15 {
            let rock_tint = if z < -70.0 { volcano_rock } else { cliff_rock };
            col = lerp3(col, rock_tint, ((slope - 0.15) * 3.4).clamp(0.0, 0.92));
        }

        // Glowing lava inside northern volcano caldera!
        let mut emissive = 0.0;
        let vd = (x * x + (z + 135.0) * (z + 135.0)).sqrt();
        if vd < 18.0 && h > 20.0 {
            col = [1.0, 0.36, 0.06];
            emissive = 1.6;
        }

        let base_h = WorldState::base_terrain_height(world.seed, x, z);
        let crater_ao = (1.0 - (base_h - h).max(0.0) * 0.45).clamp(0.45, 1.0);
        let ao = (0.76 + (h.clamp(-1.0, 12.0) + 1.0) * 0.02).min(1.0) * crater_ao;
        ([x, h, z], n, col, ao, emissive)
    };

    // Inner high-detail camera-centered ring
    let cx = (cam[0] / step).floor() * step;
    let cz = (cam[2] / step).floor() * step;
    let inner_r = 104.0;
    let mut fx = cx - inner_r;
    while fx < cx + inner_r {
        let mut fz = cz - inner_r;
        while fz < cz + inner_r {
            let (p00, n00, c00, a00, e00) = sample(fx, fz);
            let (p10, n10, c10, a10, _) = sample(fx + step, fz);
            let (p01, n01, c01, a01, _) = sample(fx, fz + step);
            let (p11, n11, c11, a11, _) = sample(fx + step, fz + step);
            if p00[1] < -2.6 && p10[1] < -2.6 && p01[1] < -2.6 && p11[1] < -2.6 {
                fz += step;
                continue;
            }
            r.push_tri_smooth(p00, p01, p10, n00, n01, n10, c00, c01, c10, [u0, v0], [u0, v1], [u1, v0], 0.0, a00, a01, a10, e00);
            r.push_tri_smooth(p10, p01, p11, n10, n01, n11, c10, c01, c11, [u1, v0], [u0, v1], [u1, v1], 0.0, a10, a01, a11, e00);
            fz += step;
        }
        fx += step;
    }

    // Outer LOD ring so volcano, canyons & plateaus are visible across the 10x island!
    let lstep = 18.0;
    let lcx = (cam[0] / lstep).floor() * lstep;
    let lcz = (cam[2] / lstep).floor() * lstep;
    let outer_r = 288.0;
    let mut lx = lcx - outer_r;
    while lx < lcx + outer_r {
        let mut lz = lcz - outer_r;
        while lz < lcz + outer_r {
            if (lx + lstep * 0.5 - cx).abs() < inner_r - lstep && (lz + lstep * 0.5 - cz).abs() < inner_r - lstep {
                lz += lstep;
                continue;
            }
            let (p00, n00, c00, a00, e00) = sample(lx, lz);
            let (p10, n10, c10, a10, _) = sample(lx + lstep, lz);
            let (p01, n01, c01, a01, _) = sample(lx, lz + lstep);
            let (p11, n11, c11, a11, _) = sample(lx + lstep, lz + lstep);
            if p00[1] < -2.6 && p10[1] < -2.6 && p01[1] < -2.6 && p11[1] < -2.6 {
                lz += lstep;
                continue;
            }
            r.push_tri_smooth(p00, p01, p10, n00, n01, n10, c00, c01, c10, [u0, v0], [u0, v1], [u1, v0], 0.0, a00, a01, a10, e00);
            r.push_tri_smooth(p10, p01, p11, n10, n01, n11, c10, c01, c11, [u1, v0], [u0, v1], [u1, v1], 0.0, a10, a01, a11, e00);
            lz += lstep;
        }
        lx += lstep;
    }
}

// Permanent iconic beached Shipwreck Galleon offshore (real CC0 GLB ship mesh!)
pub fn draw_beached_galleon(r: &mut Renderer, meshes: &MeshLib) {
    let pos = [-34.0, -0.35, 222.0];
    let yaw = 0.55;
    if meshes.draw(r, "ship", pos, yaw, 1.0, [1.0, 0.96, 0.90], 2.0, 0.0) {
        return;
    }
    let pitch = 0.08;
    let roll = -0.22;
    let hull = [0.42, 0.25, 0.13];
    let trim = [0.64, 0.46, 0.24];
    r.push_ellipsoid(pos, [2.6, 1.5, 6.2], yaw, pitch, roll, 10, 6, hull, 7, 2.0, 0.95, 0.0);
    r.push_oriented_box_mat(xf(pos, yaw, [0.0, 1.3, 3.0]), [1.9, 1.0, 1.8], yaw, pitch, roll, trim, 7, 2.0, 0.95, 0.0);
    // Leaning broken masts + rigging crossbar
    r.push_tapered_limb(xf(pos, yaw, [0.0, 1.0, -1.0]), xf(pos, yaw, [-1.4, 8.2, -1.2]), 0.22, 0.12, 6, trim, 2, 2.0, 1.0, 0.0);
    r.push_tapered_limb(xf(pos, yaw, [-2.8, 5.4, -1.1]), xf(pos, yaw, [0.8, 6.2, -1.1]), 0.10, 0.08, 5, trim, 2, 2.0, 1.0, 0.0);
    r.push_tapered_limb(xf(pos, yaw, [0.0, 1.0, 1.8]), xf(pos, yaw, [-0.8, 5.2, 2.0]), 0.18, 0.10, 6, trim, 2, 2.0, 1.0, 0.0);
}

// ============================================================
// NATURE: CURVED PALM TREES, BOULDERS, ORE, BUSHES, TIKI SHRINES
// ============================================================
pub fn draw_resource_node(r: &mut Renderer, meshes: &MeshLib, node: &ResourceNode, time_sec: f32, dense: bool) {
    match node.kind {
        ResourceKind::Tree => {
            let yaw = (node.id as f32) * 1.618;
            let scale = 0.92 + ((node.id % 5) as f32) * 0.08;
            if meshes.draw(r, "palm", node.pos, yaw, scale, [1.0, 1.0, 1.0], 1.0, 0.0) {
                r.push_blob_shadow(node.pos[0], node.pos[1], node.pos[2], 1.8);
                return;
            }
            draw_palm_tree(r, node, time_sec, dense)
        }
        ResourceKind::Rock => {
            let yaw = (node.id as f32) * 0.9;
            let scale = 0.85 + ((node.id % 4) as f32) * 0.18;
            if meshes.draw(r, "rock", node.pos, yaw, scale, [0.95, 0.95, 0.98], 0.0, 0.0) {
                r.push_blob_shadow(node.pos[0], node.pos[1], node.pos[2], 1.0);
                return;
            }
            r.push_faceted_rock([node.pos[0], node.pos[1] + 0.55, node.pos[2]], [0.95, 0.72, 0.88], node.id, [0.50, 0.50, 0.54], 4, 0.0);
            r.push_faceted_rock([node.pos[0] + 0.55, node.pos[1] + 0.30, node.pos[2] + 0.35], [0.52, 0.42, 0.48], node.id + 7, [0.44, 0.45, 0.48], 4, 0.0);
            r.push_blob_shadow(node.pos[0], node.pos[1], node.pos[2], 1.0);
        }
        ResourceKind::IronNode | ResourceKind::CopperNode => {
            let vein_col = if node.kind == ResourceKind::IronNode { [0.76, 0.54, 0.44] } else { [0.92, 0.54, 0.24] };
            let yaw = (node.id as f32) * 1.1;
            if !meshes.draw(r, "rock", node.pos, yaw, 1.05, [0.85, 0.82, 0.86], 0.0, 0.0) {
                r.push_faceted_rock([node.pos[0], node.pos[1] + 0.58, node.pos[2]], [0.92, 0.76, 0.85], node.id, [0.42, 0.41, 0.45], 4, 0.0);
            }
            // Gleaming metallic crystal veins protruding from boulder
            for k in 0..3 {
                let a = (k as f32) * 2.1 + (node.id as f32);
                let p0 = [node.pos[0] + a.cos() * 0.35, node.pos[1] + 0.55, node.pos[2] + a.sin() * 0.35];
                let p1 = [p0[0] + a.cos() * 0.42, p0[1] + 0.55, p0[2] + a.sin() * 0.42];
                r.push_tapered_limb(p0, p1, 0.20, 0.04, 5, vein_col, 8, 4.0, 1.0, 0.08);
            }
            r.push_blob_shadow(node.pos[0], node.pos[1], node.pos[2], 1.0);
        }
        ResourceKind::ScrapPile => {
            r.push_oriented_box_mat([node.pos[0], node.pos[1] + 0.28, node.pos[2]], [0.75, 0.16, 0.55], 0.4, 0.2, 0.15, [0.48, 0.54, 0.60], 8, 4.0, 0.9, 0.0);
            r.push_oriented_box_mat([node.pos[0] + 0.2, node.pos[1] + 0.48, node.pos[2] - 0.1], [0.45, 0.32, 0.35], 1.1, -0.3, 0.2, [0.58, 0.40, 0.30], 8, 4.0, 0.95, 0.0);
            r.push_tapered_limb([node.pos[0] - 0.4, node.pos[1] + 0.1, node.pos[2]], [node.pos[0] + 0.5, node.pos[1] + 0.95, node.pos[2] + 0.2], 0.08, 0.06, 6, [0.68, 0.74, 0.78], 8, 4.0, 1.0, 0.0);
        }
        ResourceKind::BerryBush => {
            let p = node.pos;
            let yaw = (node.id as f32) * 1.3;
            if meshes.draw(r, "bush", p, yaw, 1.05, [1.0, 1.0, 1.0], 1.0, 0.0) {
                r.push_blob_shadow(p[0], p[1], p[2], 0.75);
                return;
            }
            r.push_ellipsoid([p[0], p[1] + 0.45, p[2]], [0.72, 0.52, 0.72], 0.0, 0.0, 0.0, 7, 5, [0.16, 0.48, 0.18], 5, 1.0, 0.9, 0.0);
            r.push_ellipsoid([p[0] + 0.36, p[1] + 0.38, p[2] + 0.22], [0.46, 0.38, 0.46], 0.0, 0.0, 0.0, 6, 4, [0.20, 0.54, 0.20], 5, 1.0, 0.95, 0.0);
            // Glossy colorful berries
            let bcol = if node.id % 2 == 0 { [0.96, 0.20, 0.24] } else { [0.98, 0.76, 0.16] };
            for k in 0..5 {
                let a = (k as f32) * 1.25 + (node.id as f32);
                r.push_ellipsoid([p[0] + a.cos() * 0.55, p[1] + 0.52 + (k % 2) as f32 * 0.18, p[2] + a.sin() * 0.55], [0.10, 0.10, 0.10], 0.0, 0.0, 0.0, 5, 4, bcol, 15, 3.0, 1.0, 0.15);
            }
            r.push_blob_shadow(p[0], p[1], p[2], 0.75);
        }
        ResourceKind::Shrine => draw_shrine(r, node, time_sec),
    }
}

fn draw_palm_tree(r: &mut Renderer, node: &ResourceNode, time_sec: f32, dense: bool) {
    let base = node.pos;
    let lean_ang = (node.id as f32) * 1.618;
    let lean_x = lean_ang.cos();
    let lean_z = lean_ang.sin();
    let sway = (time_sec * 1.6 + (node.id as f32) * 0.7).sin();

    // 4-segment gracefully curving ringed palm trunk
    let pts = [
        [base[0], base[1] - 0.15, base[2]],
        [base[0] + lean_x * 0.28, base[1] + 1.15, base[2] + lean_z * 0.28],
        [base[0] + lean_x * 0.72, base[1] + 2.45, base[2] + lean_z * 0.72],
        [base[0] + lean_x * 1.18 + sway * 0.06, base[1] + 3.75, base[2] + lean_z * 1.18],
        [base[0] + lean_x * 1.48 + sway * 0.12, base[1] + 4.85, base[2] + lean_z * 1.48],
    ];
    let rads = [0.34, 0.26, 0.22, 0.18, 0.15];
    let bark = [0.46, 0.31, 0.18];
    for i in 0..4 {
        r.push_tapered_limb(pts[i], pts[i + 1], rads[i], rads[i + 1], 7, bark, 2, 2.0, 0.85 + 0.04 * i as f32, 0.0);
    }

    let crown = pts[4];
    // Cluster of 3 tropical coconuts under the fronds
    for k in 0..3 {
        let a = (k as f32) * 2.09 + lean_ang;
        r.push_ellipsoid(
            [crown[0] + a.cos() * 0.25, crown[1] - 0.24, crown[2] + a.sin() * 0.25],
            [0.16, 0.18, 0.16], 0.0, 0.0, 0.0, 6, 4,
            [0.36, 0.22, 0.11], 2, 2.0, 0.85, 0.0,
        );
    }

    // 7 arching wind-swaying tropical palm fronds (9 in dense mode!)
    let frond_count = if dense { 8 } else { 6 };
    for k in 0..frond_count {
        let yaw = (k as f32) * (std::f32::consts::TAU / frond_count as f32) + lean_ang;
        let droop = 0.85 + (k % 2) as f32 * 0.35;
        let len = 2.35 + (k % 3) as f32 * 0.28;
        r.push_curved_frond(crown, yaw, droop, len, 0.42, sway, [0.16, 0.56, 0.18], 3);
    }

    r.push_blob_shadow(base[0] + lean_x * 0.8, base[1], base[2] + lean_z * 0.8, 1.8);
}

fn draw_shrine(r: &mut Renderer, node: &ResourceNode, time_sec: f32) {
    let p = node.pos;
    // Stepped basalt temple plinth
    r.push_box_mat([p[0], p[1] - 0.9, p[2]], [2.2, 0.35, 2.2], [0.32, 0.31, 0.36], 4, 0.0, 0.8, 0.0);
    r.push_box_mat([p[0], p[1] - 0.35, p[2]], [1.55, 0.3, 1.55], [0.38, 0.36, 0.42], 4, 0.0, 0.9, 0.0);
    // Carved Tiki Totem monolith
    r.push_box_mat([p[0], p[1] + 1.15, p[2]], [0.82, 1.35, 0.72], [0.42, 0.34, 0.48], 6, 0.0, 0.95, if node.activated { 0.35 } else { 0.05 });
    // Sculpted brow & glowing HDR Tiki eyes
    let eye_col = if node.activated { [0.95, 0.35, 1.0] } else { [0.30, 0.85, 0.95] };
    let em = if node.activated { 2.4 } else { 1.1 };
    r.push_ellipsoid([p[0] - 0.30, p[1] + 1.55, p[2] + 0.70], [0.16, 0.12, 0.10], 0.0, 0.0, 0.0, 6, 4, eye_col, 15, 7.0, 1.0, em);
    r.push_ellipsoid([p[0] + 0.30, p[1] + 1.55, p[2] + 0.70], [0.16, 0.12, 0.10], 0.0, 0.0, 0.0, 6, 4, eye_col, 15, 7.0, 1.0, em);
    // Carved crown crest
    r.push_tapered_limb([p[0], p[1] + 2.4, p[2]], [p[0], p[1] + 3.4, p[2]], 0.65, 0.12, 6, [0.46, 0.38, 0.54], 6, 0.0, 1.0, 0.1);

    if node.activated {
        // Orbiting glowing relic shards + volumetric HDR light pillar
        for k in 0..3 {
            let a = time_sec * 1.8 + (k as f32) * 2.09;
            let bob = (time_sec * 3.0 + k as f32).sin() * 0.25;
            r.push_ellipsoid([p[0] + a.cos() * 1.65, p[1] + 2.2 + bob, p[2] + a.sin() * 1.65], [0.16, 0.34, 0.16], a, 0.2, 0.0, 5, 4, [0.95, 0.42, 1.0], 15, 7.0, 1.0, 2.2);
        }
        r.push_tapered_limb([p[0], p[1] + 3.2, p[2]], [p[0], p[1] + 28.0, p[2]], 0.26, 0.06, 6, [0.85, 0.35, 1.0], 15, 7.0, 1.0, 2.6);
    }
}

// ============================================================
// ARTICULATED STUDIO-ACCURATE WILDLIFE & ISLANDERS
// ============================================================
pub fn draw_entity(r: &mut Renderer, meshes: &MeshLib, e: &Entity, time_sec: f32) {
    let speed = (e.vel[0] * e.vel[0] + e.vel[2] * e.vel[2]).sqrt();
    let yaw = if speed > 0.15 {
        e.vel[0].atan2(e.vel[2])
    } else {
        (e.id as f32) * 1.37
    };
    let gait = (time_sec * (4.0 + speed * 1.6) + (e.id as f32)).sin();
    let hit_tint = if e.hurt_timer > 0.0 { [1.45, 0.45, 0.40] } else { [1.0, 1.0, 1.0] };
    let hop = if speed > 0.2 && !matches!(e.kind, EntityKind::Shark | EntityKind::Fish | EntityKind::Seagull) {
        gait.abs() * 0.14
    } else {
        0.0
    };
    let mpos = [e.pos[0], e.pos[1] + hop, e.pos[2]];

    let drew_glb = match e.kind {
        EntityKind::Deer => meshes.draw(r, "stag", mpos, yaw, 1.0, hit_tint, 2.0, 0.0),
        EntityKind::Wolf => {
            let key = if e.id % 4 == 0 { "fox" } else { "wolf" };
            meshes.draw(r, key, mpos, yaw, 1.05, hit_tint, 2.0, 0.0)
        }
        EntityKind::Boar => meshes.draw(r, "bull", mpos, yaw, 0.92, [0.85 * hit_tint[0], 0.72 * hit_tint[1], 0.62 * hit_tint[2]], 2.0, 0.0),
        EntityKind::Shark => meshes.draw(r, "shark", mpos, yaw, 1.35, hit_tint, 3.0, 0.0),
        EntityKind::Fish => meshes.draw(r, "fish", mpos, yaw, 1.0, hit_tint, 3.0, 0.06),
        _ => false,
    };

    if !drew_glb {
        match e.kind {
            EntityKind::Boar => draw_boar(r, e, yaw, gait, time_sec),
            EntityKind::Crab => draw_crab(r, e, yaw, gait, time_sec),
            EntityKind::Seagull => draw_seagull(r, e, yaw, time_sec),
            EntityKind::Shark => draw_shark(r, e, yaw, time_sec),
            EntityKind::Fish => draw_fish(r, e, yaw, time_sec),
            EntityKind::Deer => draw_deer(r, e, yaw, gait),
            EntityKind::Wolf => draw_wolf(r, e, yaw, gait),
            EntityKind::Bear => draw_bear(r, e, yaw, gait),
            EntityKind::IslanderWarrior | EntityKind::IslanderArcher | EntityKind::IslanderBlowgunner | EntityKind::IslanderWarlord => {
                draw_islander(r, e, yaw, gait)
            }
            EntityKind::MegaCrabzilla => draw_crabzilla(r, e, yaw, gait, time_sec),
            EntityKind::VolcanoTitan => draw_volcano_titan(r, e, yaw, gait, time_sec),
        }
    }

    // Floating 3D Health Bar above damaged wildlife or Boss!
    let is_boss = matches!(e.kind, EntityKind::MegaCrabzilla | EntityKind::VolcanoTitan | EntityKind::IslanderWarlord);
    if e.hp < e.max_hp || is_boss {
        let ratio = (e.hp / e.max_hp.max(1.0)).clamp(0.0, 1.0);
        let bar_y = match e.kind {
            EntityKind::VolcanoTitan => e.pos[1] + 5.2,
            EntityKind::MegaCrabzilla => e.pos[1] + 3.4,
            EntityKind::IslanderWarlord => e.pos[1] + 3.0,
            EntityKind::Bear => e.pos[1] + 2.6,
            EntityKind::Deer | EntityKind::IslanderWarrior | EntityKind::IslanderArcher | EntityKind::IslanderBlowgunner => e.pos[1] + 2.35,
            _ => e.pos[1] + 1.55,
        };
        let half_w = if is_boss { 1.45 } else { 0.62 };
        // Dark backing bar
        r.push_box_mat([e.pos[0], bar_y, e.pos[2]], [half_w + 0.04, 0.09, 0.06], [0.08, 0.08, 0.10], 15, 7.0, 1.0, 0.2);
        // Active HP fill (green -> gold -> red)
        let fill_col = if ratio > 0.55 {
            [0.24, 0.94, 0.36]
        } else if ratio > 0.25 {
            [1.0, 0.78, 0.14]
        } else {
            [1.0, 0.20, 0.20]
        };
        let fill_w = (half_w * ratio).max(0.03);
        let off_x = -(half_w - fill_w);
        r.push_box_mat([e.pos[0] + off_x, bar_y, e.pos[2] + 0.01], [fill_w, 0.065, 0.07], fill_col, 15, 7.0, 1.0, 1.5);
    }

    if e.pos[1] > -0.15 {
        let sr = match e.kind {
            EntityKind::VolcanoTitan => 2.2,
            EntityKind::MegaCrabzilla => 1.8,
            EntityKind::IslanderWarlord | EntityKind::Bear => 1.15,
            EntityKind::Deer | EntityKind::Boar | EntityKind::Wolf => 0.72,
            _ => 0.52,
        };
        r.push_blob_shadow(e.pos[0], e.pos[1], e.pos[2], sr);
    }
}

fn draw_boar(r: &mut Renderer, e: &Entity, yaw: f32, gait: f32, time_sec: f32) {
    let p = e.pos;
    let tripped = e.funny_state == 3;
    let roll = if tripped { 1.45 } else { 0.0 };
    let y_base = if tripped { p[1] + 0.42 } else { p[1] + 0.56 };
    let fur = if e.hurt_timer > 0.0 { [1.0, 0.42, 0.36] } else { [0.38, 0.23, 0.15] };
    let dark = [0.20, 0.12, 0.08];

    // Stocky barrel torso + bristled dorsal ridge + wild boar shoulder stripe
    r.push_ellipsoid([p[0], y_base, p[2]], [0.40, 0.35, 0.64], yaw, 0.0, roll, 8, 6, fur, 9, 2.0, 0.95, 0.0);
    r.push_ellipsoid(xf([p[0], y_base + 0.04, p[2]], yaw, [0.0, 0.0, 0.20]), [0.41, 0.28, 0.16], yaw, 0.0, roll, 7, 4, [0.54, 0.36, 0.24], 9, 2.0, 0.95, 0.0);
    r.push_ellipsoid(xf([p[0], y_base + 0.26, p[2]], yaw, [0.0, 0.0, 0.1]), [0.12, 0.15, 0.46], yaw, 0.0, roll, 6, 4, dark, 9, 2.0, 0.9, 0.0);

    // Sculpted head + snout + pink nose disc
    let head = xf([p[0], y_base + 0.08, p[2]], yaw, [0.0, 0.0, 0.58]);
    r.push_ellipsoid(head, [0.26, 0.24, 0.30], yaw, 0.12, roll, 7, 5, fur, 9, 2.0, 1.0, 0.0);
    let snout = xf([p[0], y_base + 0.01, p[2]], yaw, [0.0, 0.0, 0.84]);
    r.push_ellipsoid(snout, [0.16, 0.13, 0.14], yaw, 0.0, roll, 6, 4, [0.76, 0.48, 0.46], 15, 3.0, 1.0, 0.0);

    // 2 curved white ivory tusks!
    for side in [-1.0f32, 1.0] {
        let t0 = xf([p[0], y_base - 0.02, p[2]], yaw, [side * 0.14, 0.0, 0.74]);
        let t1 = xf([p[0], y_base + 0.14, p[2]], yaw, [side * 0.24, 0.0, 0.92]);
        r.push_tapered_limb(t0, t1, 0.045, 0.01, 5, [0.96, 0.94, 0.86], 15, 3.0, 1.0, 0.0);
        // Pointed ears
        let e0 = xf([p[0], y_base + 0.24, p[2]], yaw, [side * 0.16, 0.0, 0.52]);
        let e1 = xf([p[0], y_base + 0.40, p[2]], yaw, [side * 0.24, 0.0, 0.48]);
        r.push_tapered_limb(e0, e1, 0.07, 0.02, 5, dark, 9, 2.0, 0.95, 0.0);
        // Eyes
        r.push_ellipsoid(xf([p[0], y_base + 0.16, p[2]], yaw, [side * 0.19, 0.0, 0.68]), [0.04, 0.04, 0.04], yaw, 0.0, 0.0, 4, 3, [0.06, 0.05, 0.05], 15, 3.0, 1.0, 0.0);
    }

    // 4 animated trotting legs with dark hooves
    let legs = [(-0.22, 0.34, 1.0), (0.22, 0.34, -1.0), (-0.22, -0.34, -1.0), (0.22, -0.34, 1.0)];
    for (lx, lz, ph) in legs {
        let sw = gait * ph * 0.16;
        let hip = xf([p[0], y_base - 0.12, p[2]], yaw, [lx, 0.0, lz]);
        let foot = xf([p[0], p[1] + 0.03, p[2]], yaw, [lx, 0.0, lz + sw]);
        r.push_tapered_limb(hip, foot, 0.09, 0.06, 5, dark, 9, 2.0, 0.8, 0.0);
    }
    // Wagging curly tail
    let tail0 = xf([p[0], y_base + 0.06, p[2]], yaw, [0.0, 0.0, -0.58]);
    let tail1 = xf([p[0], y_base + 0.18, p[2]], yaw, [(time_sec * 8.0).sin() * 0.1, 0.0, -0.78]);
    r.push_tapered_limb(tail0, tail1, 0.04, 0.015, 4, dark, 9, 2.0, 0.9, 0.0);
}

fn draw_crab(r: &mut Renderer, e: &Entity, yaw: f32, gait: f32, time_sec: f32) {
    let p = e.pos;
    let rave = e.funny_state == 2;
    let shell = [0.88, 0.22, 0.14];
    let belly = [0.95, 0.56, 0.32];
    let y = p[1] + 0.24;

    // Wide flattened domed glossy carapace
    r.push_ellipsoid([p[0], y, p[2]], [0.46, 0.19, 0.34], yaw, 0.0, 0.0, 9, 6, shell, 15, 3.0, 1.0, 0.0);
    r.push_ellipsoid([p[0], y - 0.08, p[2]], [0.36, 0.10, 0.26], yaw, 0.0, 0.0, 7, 4, belly, 15, 3.0, 0.75, 0.0);

    // 2 eye stalks + glossy black eyeballs
    for side in [-1.0f32, 1.0] {
        let s0 = xf([p[0], y + 0.10, p[2]], yaw, [side * 0.14, 0.0, 0.24]);
        let s1 = xf([p[0], y + 0.28, p[2]], yaw, [side * 0.18, 0.0, 0.30]);
        r.push_tapered_limb(s0, s1, 0.025, 0.02, 4, shell, 15, 3.0, 1.0, 0.0);
        r.push_ellipsoid(s1, [0.05, 0.05, 0.05], yaw, 0.0, 0.0, 5, 4, [0.05, 0.05, 0.06], 15, 3.0, 1.0, 0.0);

        // Oversized articulated pincer claws (raised & snapping in Crab Rave!)
        let lift = if rave { 0.42 + (time_sec * 14.0 + side).sin().abs() * 0.24 } else { 0.08 };
        let sh = xf([p[0], y, p[2]], yaw, [side * 0.34, 0.0, 0.22]);
        let elb = xf([p[0], y + lift * 0.5, p[2]], yaw, [side * 0.56, 0.0, 0.38]);
        let claw = xf([p[0], y + lift, p[2]], yaw, [side * 0.46, 0.0, 0.56]);
        r.push_tapered_limb(sh, elb, 0.06, 0.05, 5, shell, 15, 3.0, 0.9, 0.0);
        r.push_tapered_limb(elb, claw, 0.06, 0.10, 5, shell, 15, 3.0, 1.0, 0.0);
        r.push_ellipsoid(claw, [0.13, 0.10, 0.18], yaw + side * 0.4, 0.0, 0.0, 6, 4, [0.95, 0.28, 0.16], 15, 3.0, 1.0, 0.0);

        // 3 pairs of segmented scuttling legs per side
        for k in 0..3 {
            let z_off = 0.06 - (k as f32) * 0.14;
            let wave = (gait + (k as f32) * 1.4 + side).sin() * 0.09;
            let l0 = xf([p[0], y - 0.02, p[2]], yaw, [side * 0.38, 0.0, z_off]);
            let l1 = xf([p[0], y + 0.08 + wave * 0.4, p[2]], yaw, [side * 0.62, 0.0, z_off]);
            let l2 = xf([p[0], p[1] + 0.02, p[2]], yaw, [side * 0.74, 0.0, z_off + wave]);
            r.push_tapered_limb(l0, l1, 0.035, 0.028, 4, shell, 15, 3.0, 0.9, 0.0);
            r.push_tapered_limb(l1, l2, 0.028, 0.015, 4, belly, 15, 3.0, 0.85, 0.0);
        }
    }
}

fn draw_crabzilla(r: &mut Renderer, e: &Entity, yaw: f32, gait: f32, time_sec: f32) {
    let p = e.pos;
    let shell = [0.96, 0.14, 0.10];
    let gold = [1.0, 0.84, 0.14];
    let y = p[1] + 0.85;
    // Massive 3.4x Boss Carapace + Royal Golden Crown!
    r.push_ellipsoid([p[0], y, p[2]], [1.65, 0.72, 1.25], yaw, 0.0, 0.0, 10, 6, shell, 15, 3.0, 1.0, 0.12);
    r.push_tapered_limb([p[0], y + 0.65, p[2]], [p[0], y + 1.35, p[2]], 0.52, 0.68, 6, gold, 8, 7.0, 1.0, 1.4);
    for side in [-1.0f32, 1.0] {
        // Glowing boss eyes
        let s0 = xf([p[0], y + 0.35, p[2]], yaw, [side * 0.45, 0.0, 0.85]);
        let s1 = xf([p[0], y + 1.05, p[2]], yaw, [side * 0.58, 0.0, 1.05]);
        r.push_tapered_limb(s0, s1, 0.09, 0.08, 5, shell, 15, 3.0, 1.0, 0.0);
        r.push_ellipsoid(s1, [0.16, 0.16, 0.16], yaw, 0.0, 0.0, 5, 4, [1.0, 0.92, 0.15], 15, 7.0, 1.0, 2.2);
        // Giant snapping boss claws!
        let lift = 1.1 + (time_sec * 8.0 + side).sin().abs() * 0.65;
        let sh = xf([p[0], y, p[2]], yaw, [side * 1.15, 0.0, 0.75]);
        let claw = xf([p[0], y + lift, p[2]], yaw, [side * 1.75, 0.0, 1.95]);
        r.push_tapered_limb(sh, claw, 0.24, 0.32, 6, shell, 15, 3.0, 1.0, 0.0);
        r.push_ellipsoid(claw, [0.46, 0.36, 0.64], yaw + side * 0.35, 0.0, 0.0, 7, 5, [1.0, 0.24, 0.12], 15, 3.0, 1.0, 0.2);
        // Heavy armored legs
        for k in 0..3 {
            let z_off = 0.25 - (k as f32) * 0.48;
            let wave = (gait + (k as f32) * 1.3 + side).sin() * 0.26;
            r.push_tapered_limb(
                xf([p[0], y - 0.1, p[2]], yaw, [side * 1.35, 0.0, z_off]),
                xf([p[0], p[1] + 0.05, p[2]], yaw, [side * 2.45, 0.0, z_off + wave]),
                0.15, 0.08, 5, shell, 15, 3.0, 0.9, 0.0,
            );
        }
    }
}

fn draw_volcano_titan(r: &mut Renderer, e: &Entity, yaw: f32, gait: f32, time_sec: f32) {
    let p = e.pos;
    let obsidian = if e.hurt_timer > 0.0 { [0.85, 0.32, 0.24] } else { [0.16, 0.14, 0.18] };
    let magma = [1.0, 0.36, 0.06];
    let core_pulse = 2.0 + (time_sec * 6.0).sin().abs() * 1.1;

    // Massive obsidian legs
    for side in [-1.0f32, 1.0] {
        let sw = gait * side * 0.48;
        r.push_tapered_limb(
            xf([p[0], p[1] + 1.7, p[2]], yaw, [side * 0.68, 0.0, 0.0]),
            xf([p[0], p[1] + 0.08, p[2]], yaw, [side * 0.76, 0.0, sw]),
            0.46, 0.38, 6, obsidian, 4, 0.0, 0.85, 0.0,
        );
    }
    // Towering volcanic torso + glowing molten magma core + shoulder spikes
    r.push_ellipsoid([p[0], p[1] + 2.65, p[2]], [1.35, 1.38, 0.96], yaw, 0.0, 0.0, 9, 6, obsidian, 4, 0.0, 0.9, 0.05);
    r.push_ellipsoid(xf([p[0], p[1] + 2.65, p[2]], yaw, [0.0, 0.0, 0.68]), [0.56, 0.62, 0.38], yaw, 0.0, 0.0, 7, 5, magma, 10, 7.0, 1.0, core_pulse);
    for side in [-1.0f32, 1.0] {
        // Jagged obsidian shoulder pauldrons + magma vents
        let sh = xf([p[0], p[1] + 3.45, p[2]], yaw, [side * 1.45, 0.0, 0.0]);
        r.push_tapered_limb(sh, xf([p[0], p[1] + 4.45, p[2]], yaw, [side * 1.85, 0.0, -0.15]), 0.48, 0.08, 5, obsidian, 4, 0.0, 0.95, 0.0);
        // Giant slamming lava-veined fists
        let slam = (time_sec * 3.5 + side).sin() * 0.45;
        let fist = xf([p[0], p[1] + 1.55 + slam, p[2]], yaw, [side * 1.85, 0.0, 0.85]);
        r.push_tapered_limb(sh, fist, 0.38, 0.44, 6, obsidian, 4, 0.0, 0.9, 0.0);
        r.push_ellipsoid(fist, [0.52, 0.52, 0.52], yaw, 0.0, 0.0, 6, 4, magma, 10, 7.0, 1.0, 1.6);
    }
    // Horned volcanic head + burning eyes
    let head = [p[0], p[1] + 4.18, p[2]];
    r.push_ellipsoid(head, [0.64, 0.58, 0.62], yaw, 0.0, 0.0, 7, 5, obsidian, 4, 0.0, 1.0, 0.0);
    for side in [-1.0f32, 1.0] {
        r.push_ellipsoid(xf(head, yaw, [side * 0.24, 0.08, 0.55]), [0.14, 0.08, 0.08], yaw, 0.0, 0.0, 5, 4, [1.0, 0.86, 0.18], 15, 7.0, 1.0, 2.8);
        r.push_tapered_limb(xf(head, yaw, [side * 0.38, 0.32, 0.0]), xf(head, yaw, [side * 0.88, 1.05, 0.25]), 0.16, 0.03, 5, magma, 10, 7.0, 1.0, 1.4);
    }
}

pub fn draw_treasure_chest(r: &mut Renderer, ch: &TreasureChest, time_sec: f32) {
    let p = ch.pos;
    let wood = [0.46, 0.26, 0.12];
    let gold = [1.0, 0.82, 0.16];
    let shimmer = if ch.opened { 0.1 } else { 1.2 + (time_sec * 5.0).sin().abs() * 0.9 };
    // Lower chest box + golden corner straps
    r.push_box_mat([p[0], p[1] + 0.02, p[2]], [0.64, 0.34, 0.44], wood, 7, 2.0, 0.92, 0.0);
    r.push_box_mat([p[0] - 0.56, p[1] + 0.02, p[2]], [0.09, 0.36, 0.46], gold, 8, 4.0, 1.0, 0.2);
    r.push_box_mat([p[0] + 0.56, p[1] + 0.02, p[2]], [0.09, 0.36, 0.46], gold, 8, 4.0, 1.0, 0.2);
    // Lid (flipped open if looted, closed with glowing gold lock + beacon sparkle if unopened!)
    if ch.opened {
        r.push_oriented_box_mat([p[0], p[1] + 0.56, p[2] - 0.48], [0.64, 0.16, 0.42], 0.0, -1.15, 0.0, wood, 7, 2.0, 0.9, 0.0);
    } else {
        r.push_box_mat([p[0], p[1] + 0.44, p[2]], [0.66, 0.16, 0.46], wood, 7, 2.0, 0.98, 0.0);
        r.push_box_mat([p[0], p[1] + 0.32, p[2] + 0.46], [0.14, 0.14, 0.05], gold, 8, 7.0, 1.0, shimmer);
        // Subtle vertical golden treasure glint beam so explorers can spot it nearby
        r.push_tapered_limb([p[0], p[1] + 0.62, p[2]], [p[0], p[1] + 4.2, p[2]], 0.10, 0.02, 5, gold, 15, 7.0, 1.0, shimmer);
    }
    r.push_blob_shadow(p[0], p[1] - 0.34, p[2], 0.72);
}

pub fn draw_world_landmarks(r: &mut Renderer, world: &WorldState, time_sec: f32) {
    // 1. Crashed Cargo Plane Wreckage on the Western Jungle Plateau (-122, y, 28)
    let px = -122.0f32;
    let pz = 28.0f32;
    if r.in_range([px, 12.0, pz]) {
        let py = world.terrain_height(px, pz);
        let hull = [0.76, 0.78, 0.80];
        let stripe = [0.88, 0.26, 0.18];
        let yaw = 0.62;
        // Broken main fuselage tilted into the jungle dirt
        r.push_ellipsoid([px, py + 1.5, pz], [1.65, 1.55, 6.2], yaw, 0.12, -0.22, 10, 6, hull, 8, 4.0, 0.95, 0.0);
        r.push_ellipsoid(xf([px, py + 1.65, pz], yaw, [0.0, 0.0, -4.6]), [1.2, 1.0, 1.8], yaw, 0.14, -0.22, 8, 5, [0.16, 0.34, 0.48], 15, 6.0, 1.0, 0.0);
        // Tilted snapped wings + red tail stabilizer
        r.push_oriented_box_mat(xf([px, py + 1.35, pz], yaw, [4.6, 0.4, 0.2]), [3.8, 0.18, 1.45], yaw, 0.08, -0.35, hull, 8, 4.0, 0.92, 0.0);
        r.push_oriented_box_mat(xf([px, py + 0.85, pz], yaw, [-4.2, -0.2, 0.8]), [3.2, 0.18, 1.35], yaw + 0.25, -0.12, 0.28, stripe, 8, 4.0, 0.90, 0.0);
        r.push_oriented_box_mat(xf([px, py + 3.2, pz], yaw, [0.0, 0.0, 5.2]), [0.18, 2.2, 1.4], yaw, 0.1, -0.22, stripe, 8, 4.0, 1.0, 0.0);
        // Glowing emergency distress beacon on plane tail!
        let blink = if (time_sec * 3.2).sin() > 0.2 { 2.6 } else { 0.2 };
        r.push_ellipsoid(xf([px, py + 5.2, pz], yaw, [0.0, 0.0, 5.2]), [0.22, 0.22, 0.22], 0.0, 0.0, 0.0, 5, 4, [1.0, 0.22, 0.14], 15, 7.0, 1.0, blink);
    }

    // 2. Colorful Tropical Coral Reef Clusters in the Southern Turquoise Lagoon
    let corals: [([f32; 2], [f32; 3]); 10] = [
        ([-14.0, 204.0], [0.98, 0.36, 0.56]),
        ([4.0, 212.0], [0.98, 0.62, 0.18]),
        ([24.0, 208.0], [0.68, 0.32, 0.96]),
        ([-26.0, 214.0], [0.22, 0.92, 0.72]),
        ([36.0, 202.0], [0.98, 0.42, 0.32]),
        ([-6.0, 218.0], [0.96, 0.82, 0.20]),
        ([18.0, 218.0], [0.96, 0.30, 0.66]),
        ([-38.0, 205.0], [0.34, 0.86, 0.96]),
        ([44.0, 212.0], [0.96, 0.52, 0.22]),
        ([10.0, 224.0], [0.76, 0.38, 0.98]),
    ];
    for (i, ([cx, cz], col)) in corals.iter().enumerate() {
        let cy = world.terrain_height(*cx, *cz).min(-0.65);
        if !r.in_range([*cx, cy, *cz]) {
            continue;
        }
        for b in 0..3 {
            let a = (i as f32) * 1.1 + (b as f32) * 2.1;
            let p0 = [*cx, cy - 0.2, *cz];
            let p1 = [*cx + a.cos() * 0.75, cy + 0.85 + (b as f32) * 0.18, *cz + a.sin() * 0.75];
            r.push_tapered_limb(p0, p1, 0.22, 0.12, 5, *col, 15, 1.0, 0.95, 0.18);
        }
    }

    // 3. Ancient Carved Stone Ruin Arches at Oasis Overlook & Volcano Gateway
    let arches: [([f32; 2], f32); 3] = [
        ([-32.0, 144.0], 0.42),
        ([38.0, 138.0], -0.35),
        ([0.0, -76.0], 0.0),
    ];
    for ([ax, az], yaw) in arches {
        let ay = world.terrain_height(ax, az);
        if !r.in_range([ax, ay, az]) {
            continue;
        }
        let stone = [0.46, 0.45, 0.48];
        let moss = [0.24, 0.54, 0.22];
        // Left & right weathered stone pillars + carved lintel crossbar
        r.push_oriented_box_mat(xf([ax, ay + 2.4, az], yaw, [-2.4, 0.0, 0.0]), [0.55, 2.6, 0.55], yaw, 0.0, 0.04, stone, 4, 0.0, 0.9, 0.0);
        r.push_oriented_box_mat(xf([ax, ay + 2.4, az], yaw, [2.4, 0.0, 0.0]), [0.55, 2.6, 0.55], yaw, 0.0, -0.04, stone, 4, 0.0, 0.9, 0.0);
        r.push_oriented_box_mat(xf([ax, ay + 5.1, az], yaw, [0.0, 0.0, 0.0]), [3.2, 0.52, 0.68], yaw, 0.0, 0.0, stone, 6, 0.0, 0.96, 0.08);
        r.push_oriented_box_mat(xf([ax, ay + 5.65, az], yaw, [0.4, 0.0, 0.0]), [1.8, 0.16, 0.62], yaw, 0.0, 0.0, moss, 5, 1.0, 0.95, 0.0);
    }
}

pub fn draw_paraglider_canopy(r: &mut Renderer, cam: [f32; 3], yaw: f32, pitch: f32) {
    let (sy, cy) = yaw.sin_cos();
    let fwd = [sy, 0.0, -cy];
    let right = [cy, 0.0, sy];
    let top = [cam[0] + fwd[0] * 0.55, cam[1] + 1.15 - pitch * 0.25, cam[2] + fwd[2] * 0.55];
    let leaf = [0.22, 0.66, 0.22];
    let rib = [0.58, 0.40, 0.18];
    // Twin arched woven palm-leaf wing sails overhead!
    r.push_oriented_box_mat([top[0] - right[0] * 0.85, top[1], top[2] - right[2] * 0.85], [0.95, 0.05, 0.68], yaw, -0.12, 0.18, leaf, 3, 1.0, 1.0, 0.05);
    r.push_oriented_box_mat([top[0] + right[0] * 0.85, top[1], top[2] + right[2] * 0.85], [0.95, 0.05, 0.68], yaw, -0.12, -0.18, leaf, 3, 1.0, 1.0, 0.05);
    // Bamboo crossbar + hand grips
    r.push_tapered_limb([top[0] - right[0] * 1.65, top[1] - 0.08, top[2] - right[2] * 1.65], [top[0] + right[0] * 1.65, top[1] - 0.08, top[2] + right[2] * 1.65], 0.04, 0.04, 5, rib, 2, 2.0, 1.0, 0.0);
    r.push_tapered_limb([top[0] - right[0] * 0.5, top[1] - 0.08, top[2] - right[2] * 0.5], [cam[0] - right[0] * 0.35 + fwd[0] * 0.45, cam[1] + 0.18, cam[2] - right[2] * 0.35 + fwd[2] * 0.45], 0.025, 0.025, 4, rib, 2, 2.0, 1.0, 0.0);
    r.push_tapered_limb([top[0] + right[0] * 0.5, top[1] - 0.08, top[2] + right[2] * 0.5], [cam[0] + right[0] * 0.35 + fwd[0] * 0.45, cam[1] + 0.18, cam[2] + right[2] * 0.35 + fwd[2] * 0.45], 0.025, 0.025, 4, rib, 2, 2.0, 1.0, 0.0);
}

pub fn draw_supply_drop(r: &mut Renderer, sd: &SupplyDrop, time_sec: f32) {
    let p = sd.pos;
    // Golden reinforced supply crate
    r.push_box_mat(p, [0.75, 0.65, 0.75], [0.95, 0.74, 0.16], 8, 4.0, 1.0, 0.25);
    r.push_box_mat([p[0], p[1] + 0.68, p[2]], [0.42, 0.08, 0.42], [1.0, 0.92, 0.35], 15, 7.0, 1.0, 2.0);
    if !sd.landed {
        // Billowing Parachute canopy + cords!
        let sway = (time_sec * 2.5).sin() * 0.25;
        let ch = [p[0] + sway, p[1] + 4.4, p[2]];
        r.push_ellipsoid(ch, [2.1, 0.85, 2.1], 0.0, 0.0, sway * 0.15, 9, 5, [0.98, 0.32, 0.22], 15, 2.0, 1.0, 0.0);
        for (cx, cz) in [(-1.4, -1.4), (1.4, -1.4), (-1.4, 1.4), (1.4, 1.4)] {
            r.push_tapered_limb([p[0] + cx * 0.35, p[1] + 0.6, p[2] + cz * 0.35], [ch[0] + cx, ch[1] - 0.2, ch[2] + cz], 0.025, 0.025, 4, [0.92, 0.92, 0.92], 15, 2.0, 1.0, 0.0);
        }
    } else {
        // Tall glowing golden beacon flare pillar so you can spot it across the 10x island!
        r.push_tapered_limb([p[0], p[1] + 0.7, p[2]], [p[0], p[1] + 28.0, p[2]], 0.22, 0.06, 6, [1.0, 0.82, 0.18], 15, 7.0, 1.0, 2.4);
    }
}

fn draw_seagull(r: &mut Renderer, e: &Entity, yaw: f32, time_sec: f32) {
    let p = e.pos;
    let diving = e.funny_state == 3;
    let flap = if diving { -0.45 } else { (time_sec * 9.0 + (e.id as f32)).sin() * 0.65 };
    let white = [0.96, 0.96, 0.98];
    let wing_grey = [0.64, 0.68, 0.74];

    // Teardrop body + head + yellow beak with red tip
    r.push_ellipsoid(p, [0.18, 0.16, 0.38], yaw, if diving { 0.45 } else { 0.0 }, 0.0, 7, 5, white, 15, 2.0, 1.0, 0.0);
    let head = xf(p, yaw, [0.0, 0.12, 0.36]);
    r.push_ellipsoid(head, [0.12, 0.12, 0.14], yaw, 0.0, 0.0, 6, 4, white, 15, 2.0, 1.0, 0.0);
    let beak_tip = xf(p, yaw, [0.0, 0.09, 0.60]);
    r.push_tapered_limb(xf(p, yaw, [0.0, 0.11, 0.46]), beak_tip, 0.045, 0.01, 5, [0.98, 0.76, 0.14], 15, 3.0, 1.0, 0.0);
    // Fanned tail
    r.push_oriented_box_mat(xf(p, yaw, [0.0, 0.02, -0.42]), [0.18, 0.03, 0.16], yaw, 0.1, 0.0, white, 15, 2.0, 0.95, 0.0);

    // 2-segment articulated flapping wings!
    for side in [-1.0f32, 1.0] {
        let w0 = xf(p, yaw, [side * 0.14, 0.05, 0.04]);
        let w1 = xf(p, yaw, [side * 0.68, 0.05 + flap * 0.38, -0.02]);
        let w2 = xf(p, yaw, [side * 1.18, 0.05 + flap * 0.58 - 0.10, -0.14]);
        r.push_tapered_limb(w0, w1, 0.09, 0.07, 5, wing_grey, 15, 2.0, 1.0, 0.0);
        r.push_tapered_limb(w1, w2, 0.07, 0.02, 4, [0.22, 0.24, 0.28], 15, 2.0, 0.95, 0.0);
    }
}

fn draw_shark(r: &mut Renderer, e: &Entity, yaw: f32, time_sec: f32) {
    let p = e.pos;
    let wag = (time_sec * 6.5 + (e.id as f32)).sin() * 0.32;
    let top = [0.34, 0.42, 0.52];
    let belly = [0.84, 0.88, 0.92];

    // Hydrodynamic tapered fuselage + pale underbelly
    r.push_ellipsoid(p, [0.44, 0.36, 1.38], yaw, 0.0, 0.0, 10, 6, top, 15, 3.0, 1.0, 0.0);
    r.push_ellipsoid([p[0], p[1] - 0.12, p[2]], [0.36, 0.22, 1.12], yaw, 0.0, 0.0, 8, 5, belly, 15, 3.0, 0.85, 0.0);
    // Pointed snout + dark predatory eyes
    r.push_tapered_limb(xf(p, yaw, [0.0, 0.0, 1.0]), xf(p, yaw, [0.0, -0.04, 1.72]), 0.34, 0.06, 7, top, 15, 3.0, 1.0, 0.0);
    for side in [-1.0f32, 1.0] {
        r.push_ellipsoid(xf(p, yaw, [side * 0.28, 0.06, 1.05]), [0.05, 0.05, 0.05], yaw, 0.0, 0.0, 4, 3, [0.04, 0.04, 0.05], 15, 3.0, 1.0, 0.0);
        // Sweeping pectoral fins
        let f0 = xf(p, yaw, [side * 0.34, -0.08, 0.30]);
        let f1 = xf(p, yaw, [side * 1.05, -0.22, -0.25]);
        r.push_tapered_limb(f0, f1, 0.16, 0.03, 5, top, 15, 3.0, 0.95, 0.0);
    }
    // Iconic curved dorsal fin slicing the waves!
    r.push_tapered_limb(xf(p, yaw, [0.0, 0.28, 0.15]), xf(p, yaw, [0.0, 1.05, -0.35]), 0.26, 0.03, 5, [0.28, 0.36, 0.46], 15, 3.0, 1.0, 0.0);
    // Sweeping crescent caudal tail fin
    let t_base = xf(p, yaw, [0.0, 0.0, -1.15]);
    let t_mid = xf(p, yaw, [wag * 0.6, 0.0, -1.78]);
    r.push_tapered_limb(t_base, t_mid, 0.22, 0.10, 6, top, 15, 3.0, 0.95, 0.0);
    r.push_tapered_limb(t_mid, xf(p, yaw, [wag * 1.1, 0.56, -2.28]), 0.14, 0.02, 4, top, 15, 3.0, 1.0, 0.0);
    r.push_tapered_limb(t_mid, xf(p, yaw, [wag * 1.1, -0.38, -2.16]), 0.11, 0.02, 4, top, 15, 3.0, 0.95, 0.0);
}

fn draw_fish(r: &mut Renderer, e: &Entity, yaw: f32, time_sec: f32) {
    let p = e.pos;
    let wag = (time_sec * 12.0 + (e.id as f32)).sin() * 0.14;
    let palette = [
        [0.18, 0.82, 0.96],
        [0.98, 0.64, 0.16],
        [0.96, 0.34, 0.42],
        [0.96, 0.88, 0.20],
    ];
    let col = palette[(e.id as usize) % palette.len()];
    r.push_ellipsoid(p, [0.12, 0.22, 0.40], yaw, 0.0, 0.0, 7, 5, col, 15, 3.0, 1.0, 0.08);
    r.push_tapered_limb(xf(p, yaw, [0.0, 0.14, 0.0]), xf(p, yaw, [0.0, 0.34, -0.18]), 0.08, 0.02, 4, [0.98, 0.92, 0.55], 15, 3.0, 1.0, 0.0);
    let tb = xf(p, yaw, [0.0, 0.0, -0.36]);
    r.push_tapered_limb(tb, xf(p, yaw, [wag, 0.16, -0.62]), 0.08, 0.02, 4, col, 15, 3.0, 1.0, 0.0);
    r.push_tapered_limb(tb, xf(p, yaw, [wag, -0.16, -0.62]), 0.08, 0.02, 4, col, 15, 3.0, 1.0, 0.0);
}

fn draw_deer(r: &mut Renderer, e: &Entity, yaw: f32, gait: f32) {
    let p = e.pos;
    let y = p[1] + 0.98;
    let coat = if e.hurt_timer > 0.0 { [1.0, 0.48, 0.42] } else { [0.70, 0.48, 0.28] };
    let cream = [0.94, 0.88, 0.76];
    let antler = [0.86, 0.80, 0.66];

    // Slender torso + cream underbelly + white fawn spots + white bobtail
    r.push_ellipsoid([p[0], y, p[2]], [0.28, 0.30, 0.68], yaw, 0.0, 0.0, 8, 6, coat, 9, 2.0, 1.0, 0.0);
    for (sx, sz) in [(-0.22, 0.12), (0.22, 0.12), (-0.21, -0.18), (0.21, -0.18)] {
        r.push_ellipsoid(xf([p[0], y + 0.14, p[2]], yaw, [sx, 0.0, sz]), [0.06, 0.05, 0.07], yaw, 0.0, 0.0, 4, 3, cream, 15, 2.0, 1.0, 0.0);
    }
    r.push_ellipsoid([p[0], y - 0.14, p[2]], [0.22, 0.16, 0.54], yaw, 0.0, 0.0, 6, 4, cream, 9, 2.0, 0.85, 0.0);
    r.push_ellipsoid(xf([p[0], y + 0.10, p[2]], yaw, [0.0, 0.0, -0.68]), [0.10, 0.14, 0.10], yaw, -0.3, 0.0, 5, 4, [0.96, 0.95, 0.92], 15, 2.0, 1.0, 0.0);

    // Graceful angled neck + sculpted head + nose + ears
    let n0 = xf([p[0], y + 0.12, p[2]], yaw, [0.0, 0.0, 0.48]);
    let head = xf([p[0], y + 0.72, p[2]], yaw, [0.0, 0.0, 0.72]);
    r.push_tapered_limb(n0, head, 0.16, 0.12, 6, coat, 9, 2.0, 1.0, 0.0);
    r.push_ellipsoid(head, [0.16, 0.15, 0.26], yaw, 0.14, 0.0, 7, 5, coat, 9, 2.0, 1.0, 0.0);
    r.push_ellipsoid(xf(head, yaw, [0.0, -0.04, 0.25]), [0.07, 0.06, 0.06], yaw, 0.0, 0.0, 5, 4, [0.10, 0.08, 0.08], 15, 3.0, 1.0, 0.0);

    // Branching multi-tine antlers + ears
    for side in [-1.0f32, 1.0] {
        let a0 = xf(head, yaw, [side * 0.08, 0.12, -0.02]);
        let a1 = xf(head, yaw, [side * 0.28, 0.42, -0.08]);
        let a2 = xf(head, yaw, [side * 0.42, 0.68, 0.06]);
        let tine = xf(head, yaw, [side * 0.26, 0.60, 0.14]);
        r.push_tapered_limb(a0, a1, 0.032, 0.024, 4, antler, 15, 2.0, 1.0, 0.0);
        r.push_tapered_limb(a1, a2, 0.024, 0.010, 4, antler, 15, 2.0, 1.0, 0.0);
        r.push_tapered_limb(a1, tine, 0.020, 0.008, 4, antler, 15, 2.0, 1.0, 0.0);
        // Alert ears
        r.push_tapered_limb(xf(head, yaw, [side * 0.12, 0.08, -0.08]), xf(head, yaw, [side * 0.28, 0.20, -0.14]), 0.06, 0.02, 4, coat, 9, 2.0, 0.95, 0.0);
    }

    // 4 slender bounding legs
    let legs = [(-0.17, 0.42, 1.0), (0.17, 0.42, -1.0), (-0.17, -0.42, -1.0), (0.17, -0.42, 1.0)];
    for (lx, lz, ph) in legs {
        let sw = gait * ph * 0.24;
        let hip = xf([p[0], y - 0.15, p[2]], yaw, [lx, 0.0, lz]);
        let knee = xf([p[0], p[1] + 0.46, p[2]], yaw, [lx, 0.0, lz + sw * 0.5]);
        let hoof = xf([p[0], p[1] + 0.02, p[2]], yaw, [lx, 0.0, lz + sw]);
        r.push_tapered_limb(hip, knee, 0.075, 0.052, 5, coat, 9, 2.0, 0.9, 0.0);
        r.push_tapered_limb(knee, hoof, 0.052, 0.036, 5, [0.38, 0.26, 0.16], 9, 2.0, 0.85, 0.0);
    }
}

fn draw_wolf(r: &mut Renderer, e: &Entity, yaw: f32, gait: f32) {
    let p = e.pos;
    let y = p[1] + 0.68;
    let coat = [0.46, 0.48, 0.52];
    let ruff = [0.66, 0.68, 0.72];

    r.push_ellipsoid([p[0], y, p[2]], [0.26, 0.26, 0.60], yaw, 0.0, 0.0, 8, 6, coat, 9, 2.0, 0.95, 0.0);
    // Shaggy neck ruff + pointed muzzle
    let ruff_p = xf([p[0], y + 0.10, p[2]], yaw, [0.0, 0.0, 0.46]);
    r.push_ellipsoid(ruff_p, [0.24, 0.24, 0.22], yaw, 0.0, 0.0, 7, 5, ruff, 9, 2.0, 1.0, 0.0);
    let head = xf([p[0], y + 0.20, p[2]], yaw, [0.0, 0.0, 0.68]);
    r.push_ellipsoid(head, [0.18, 0.17, 0.22], yaw, 0.08, 0.0, 6, 5, coat, 9, 2.0, 1.0, 0.0);
    r.push_tapered_limb(xf(head, yaw, [0.0, -0.02, 0.14]), xf(head, yaw, [0.0, -0.05, 0.40]), 0.10, 0.04, 5, ruff, 9, 2.0, 1.0, 0.0);
    for side in [-1.0f32, 1.0] {
        r.push_tapered_limb(xf(head, yaw, [side * 0.11, 0.12, -0.02]), xf(head, yaw, [side * 0.15, 0.30, -0.04]), 0.06, 0.015, 4, coat, 9, 2.0, 1.0, 0.0);
        // Glowing predatory amber eyes
        r.push_ellipsoid(xf(head, yaw, [side * 0.10, 0.05, 0.16]), [0.035, 0.035, 0.035], yaw, 0.0, 0.0, 4, 3, [1.0, 0.72, 0.14], 15, 7.0, 1.0, 1.2);
    }
    // Bushy wolf tail
    r.push_tapered_limb(xf([p[0], y + 0.04, p[2]], yaw, [0.0, 0.0, -0.52]), xf([p[0], y - 0.12, p[2]], yaw, [gait * 0.12, 0.0, -1.04]), 0.10, 0.04, 5, ruff, 9, 2.0, 0.9, 0.0);

    let legs = [(-0.16, 0.36, 1.0), (0.16, 0.36, -1.0), (-0.16, -0.36, -1.0), (0.16, -0.36, 1.0)];
    for (lx, lz, ph) in legs {
        let sw = gait * ph * 0.24;
        r.push_tapered_limb(
            xf([p[0], y - 0.12, p[2]], yaw, [lx, 0.0, lz]),
            xf([p[0], p[1] + 0.02, p[2]], yaw, [lx, 0.0, lz + sw]),
            0.075, 0.048, 5, coat, 9, 2.0, 0.85, 0.0,
        );
    }
}

fn draw_bear(r: &mut Renderer, e: &Entity, yaw: f32, gait: f32) {
    let p = e.pos;
    let rearing = e.funny_state == 2;
    let fur = if e.hurt_timer > 0.0 { [1.0, 0.42, 0.36] } else { [0.30, 0.19, 0.11] };
    let muzzle = [0.50, 0.36, 0.25];

    if rearing {
        // Towering roaring bear on hind legs!
        let torso = [p[0], p[1] + 1.25, p[2]];
        r.push_ellipsoid(torso, [0.56, 0.78, 0.48], yaw, -0.15, 0.0, 9, 6, fur, 9, 2.0, 0.95, 0.0);
        let head = xf([p[0], p[1] + 2.15, p[2]], yaw, [0.0, 0.0, 0.18]);
        r.push_ellipsoid(head, [0.34, 0.32, 0.34], yaw, 0.0, 0.0, 7, 5, fur, 9, 2.0, 1.0, 0.0);
        r.push_ellipsoid(xf(head, yaw, [0.0, -0.06, 0.30]), [0.16, 0.14, 0.18], yaw, 0.0, 0.0, 6, 4, muzzle, 9, 2.0, 1.0, 0.0);
        for side in [-1.0f32, 1.0] {
            r.push_ellipsoid(xf(head, yaw, [side * 0.24, 0.24, -0.04]), [0.10, 0.10, 0.07], yaw, 0.0, 0.0, 5, 4, fur, 9, 2.0, 1.0, 0.0);
            // Slashing raised front arms
            r.push_tapered_limb(xf([p[0], p[1] + 1.65, p[2]], yaw, [side * 0.46, 0.0, 0.15]), xf([p[0], p[1] + 1.85, p[2]], yaw, [side * 0.95, 0.0, 0.58]), 0.18, 0.13, 6, fur, 9, 2.0, 0.95, 0.0);
            // Hind legs
            r.push_tapered_limb(xf([p[0], p[1] + 0.65, p[2]], yaw, [side * 0.32, 0.0, 0.0]), xf([p[0], p[1] + 0.04, p[2]], yaw, [side * 0.36, 0.0, 0.06]), 0.20, 0.15, 6, fur, 9, 2.0, 0.85, 0.0);
        }
    } else {
        let y = p[1] + 0.86;
        r.push_ellipsoid([p[0], y, p[2]], [0.54, 0.50, 0.88], yaw, 0.0, 0.0, 9, 6, fur, 9, 2.0, 0.95, 0.0);
        // Shoulder hump
        r.push_ellipsoid(xf([p[0], y + 0.34, p[2]], yaw, [0.0, 0.0, 0.32]), [0.38, 0.26, 0.36], yaw, 0.0, 0.0, 7, 5, fur, 9, 2.0, 1.0, 0.0);
        let head = xf([p[0], y + 0.14, p[2]], yaw, [0.0, 0.0, 0.96]);
        r.push_ellipsoid(head, [0.32, 0.30, 0.34], yaw, 0.08, 0.0, 7, 5, fur, 9, 2.0, 1.0, 0.0);
        r.push_ellipsoid(xf(head, yaw, [0.0, -0.06, 0.28]), [0.16, 0.13, 0.16], yaw, 0.0, 0.0, 6, 4, muzzle, 9, 2.0, 1.0, 0.0);
        for side in [-1.0f32, 1.0] {
            r.push_ellipsoid(xf(head, yaw, [side * 0.22, 0.24, -0.04]), [0.10, 0.10, 0.07], yaw, 0.0, 0.0, 5, 4, fur, 9, 2.0, 1.0, 0.0);
        }
        let legs = [(-0.34, 0.52, 1.0), (0.34, 0.52, -1.0), (-0.34, -0.52, -1.0), (0.34, -0.52, 1.0)];
        for (lx, lz, ph) in legs {
            let sw = gait * ph * 0.22;
            r.push_tapered_limb(xf([p[0], y - 0.18, p[2]], yaw, [lx, 0.0, lz]), xf([p[0], p[1] + 0.04, p[2]], yaw, [lx, 0.0, lz + sw]), 0.18, 0.14, 6, fur, 9, 2.0, 0.85, 0.0);
        }
    }
}

fn draw_islander(r: &mut Renderer, e: &Entity, yaw: f32, gait: f32) {
    let p = e.pos;
    let is_warlord = e.kind == EntityKind::IslanderWarlord;
    let s = if is_warlord { 1.38 } else { 1.0 };
    let skin = if e.hurt_timer > 0.0 { [1.0, 0.42, 0.36] } else { [0.56, 0.36, 0.22] };
    let paint = match e.kind {
        EntityKind::IslanderWarlord => [1.0, 0.80, 0.14],
        EntityKind::IslanderWarrior => [0.92, 0.20, 0.58],
        EntityKind::IslanderArcher => [0.96, 0.52, 0.14],
        _ => [0.22, 0.86, 0.38],
    };
    // Legs
    for side in [-1.0f32, 1.0] {
        let sw = gait * side * 0.26 * s;
        r.push_tapered_limb(xf([p[0], p[1] + 0.82 * s, p[2]], yaw, [side * 0.15 * s, 0.0, 0.0]), xf([p[0], p[1] + 0.04, p[2]], yaw, [side * 0.15 * s, 0.0, sw]), 0.11 * s, 0.08 * s, 6, skin, 9, 3.0, 0.9, 0.0);
    }
    // Tribal skirt + muscular torso
    r.push_tapered_limb([p[0], p[1] + 0.88 * s, p[2]], [p[0], p[1] + 0.52 * s, p[2]], 0.24 * s, 0.32 * s, 7, paint, 7, 2.0, 0.9, 0.0);
    r.push_ellipsoid([p[0], p[1] + 1.18 * s, p[2]], [0.28 * s, 0.34 * s, 0.20 * s], yaw, 0.0, 0.0, 7, 5, skin, 9, 3.0, 1.0, 0.0);
    // Painted Tiki Mask + glowing eyes + feathered headdress!
    let head = [p[0], p[1] + 1.66 * s, p[2]];
    r.push_ellipsoid(head, [0.20 * s, 0.22 * s, 0.20 * s], yaw, 0.0, 0.0, 7, 5, skin, 9, 3.0, 1.0, 0.0);
    r.push_oriented_box_mat(xf(head, yaw, [0.0, 0.02 * s, 0.18 * s]), [0.22 * s, 0.28 * s, 0.06 * s], yaw, 0.0, 0.0, if is_warlord { [0.95, 0.72, 0.12] } else { [0.36, 0.22, 0.12] }, 6, 2.0, 1.0, if is_warlord { 0.35 } else { 0.0 });
    for side in [-1.0f32, 1.0] {
        r.push_ellipsoid(xf(head, yaw, [side * 0.08 * s, 0.06 * s, 0.23 * s]), [0.04 * s, 0.03 * s, 0.02 * s], yaw, 0.0, 0.0, 4, 3, paint, 15, 7.0, 1.0, 2.0);
        if is_warlord {
            r.push_tapered_limb(xf(head, yaw, [side * 0.18 * s, 0.22 * s, 0.0]), xf(head, yaw, [side * 0.45 * s, 0.62 * s, 0.12 * s]), 0.07 * s, 0.02, 5, [1.0, 0.84, 0.18], 8, 7.0, 1.0, 1.2);
        }
    }
    // Colorful headdress feathers
    for k in -2..=2 {
        let fk = k as f32;
        r.push_tapered_limb(xf(head, yaw, [fk * 0.06 * s, 0.22 * s, 0.05 * s]), xf(head, yaw, [fk * 0.18 * s, (0.56 - fk.abs() * 0.05) * s, -0.05 * s]), 0.045 * s, 0.015 * s, 4, paint, 15, 1.0, 1.0, 0.0);
    }
    // Arms + Weapon (Spear / Bow / Blowgun / Warlord Relic Trident)
    let r_hand = xf([p[0], p[1] + 1.15 * s, p[2]], yaw, [0.36 * s, 0.0, 0.34 * s]);
    let l_hand = xf([p[0], p[1] + 1.10 * s, p[2]], yaw, [-0.34 * s, 0.0, 0.24 * s]);
    r.push_tapered_limb(xf([p[0], p[1] + 1.38 * s, p[2]], yaw, [0.30 * s, 0.0, 0.0]), r_hand, 0.09 * s, 0.07 * s, 5, skin, 9, 3.0, 0.95, 0.0);
    r.push_tapered_limb(xf([p[0], p[1] + 1.38 * s, p[2]], yaw, [-0.30 * s, 0.0, 0.0]), l_hand, 0.09 * s, 0.07 * s, 5, skin, 9, 3.0, 0.95, 0.0);

    match e.kind {
        EntityKind::IslanderWarlord => {
            r.push_tapered_limb(xf(r_hand, yaw, [0.0, -0.6, -0.5]), xf(r_hand, yaw, [0.0, 0.85, 1.35]), 0.05, 0.04, 6, [1.0, 0.82, 0.18], 8, 4.0, 1.0, 0.4);
            r.push_ellipsoid(xf(r_hand, yaw, [0.0, 0.95, 1.55]), [0.16, 0.16, 0.26], yaw, 0.0, 0.0, 6, 4, [0.95, 0.28, 1.0], 15, 7.0, 1.0, 2.4);
        }
        EntityKind::IslanderWarrior => {
            r.push_tapered_limb(xf(r_hand, yaw, [0.0, -0.5, -0.4]), xf(r_hand, yaw, [0.0, 0.55, 0.95]), 0.035, 0.03, 5, [0.48, 0.30, 0.14], 2, 2.0, 1.0, 0.0);
            r.push_tapered_limb(xf(r_hand, yaw, [0.0, 0.55, 0.95]), xf(r_hand, yaw, [0.0, 0.72, 1.24]), 0.06, 0.01, 4, [0.94, 0.92, 0.86], 15, 3.0, 1.0, 0.0);
        }
        EntityKind::IslanderArcher => {
            r.push_tapered_limb(xf(l_hand, yaw, [0.0, 0.45, 0.12]), xf(l_hand, yaw, [0.0, 0.0, 0.28]), 0.03, 0.03, 4, [0.55, 0.34, 0.16], 2, 2.0, 1.0, 0.0);
            r.push_tapered_limb(xf(l_hand, yaw, [0.0, 0.0, 0.28]), xf(l_hand, yaw, [0.0, -0.45, 0.12]), 0.03, 0.03, 4, [0.55, 0.34, 0.16], 2, 2.0, 1.0, 0.0);
        }
        _ => {
            r.push_tapered_limb(xf(head, yaw, [0.0, -0.06, 0.18]), xf(head, yaw, [0.0, -0.10, 1.15]), 0.032, 0.028, 5, [0.56, 0.72, 0.30], 2, 2.0, 1.0, 0.0);
        }
    }
}

// ============================================================
// CASTAWAYS & CO-OP PEERS (ARTICULATED + FULL EMOTES)
// ============================================================
pub fn draw_humanoid(r: &mut Renderer, pos: [f32; 3], yaw: f32, shirt: [f32; 3], emote: u8, time_sec: f32) {
    let bob = if emote == 1 || emote == 3 { (time_sec * 10.0).sin().abs() * 0.22 } else { (time_sec * 2.5).sin().abs() * 0.04 };
    let flip = if emote == 5 { time_sec * 7.5 } else { 0.0 };
    let base = [pos[0], pos[1] + bob, pos[2]];
    let skin = [0.92, 0.74, 0.58];
    let shorts = [0.22, 0.30, 0.44];

    // Boots & legs
    for side in [-1.0f32, 1.0] {
        let step = if emote == 1 { (time_sec * 10.0 + side).sin() * 0.18 } else { 0.0 };
        r.push_tapered_limb(xf(base, yaw, [side * 0.14, 0.78, 0.0]), xf(base, yaw, [side * 0.14, 0.04, step]), 0.11, 0.085, 6, shorts, 9, 2.0, 0.9, 0.0);
    }
    // Torso + survivor backpack
    r.push_ellipsoid(xf(base, yaw, [0.0, 1.12, 0.0]), [0.26, 0.34, 0.19], yaw, flip, 0.0, 7, 5, shirt, 9, 2.0, 1.0, 0.0);
    r.push_oriented_box_mat(xf(base, yaw, [0.0, 1.14, -0.22]), [0.18, 0.24, 0.10], yaw, flip, 0.0, [0.46, 0.32, 0.18], 7, 2.0, 0.88, 0.0);

    // Head + bandana + eyes
    let head = xf(base, yaw, [0.0, 1.60, 0.0]);
    r.push_ellipsoid(head, [0.20, 0.21, 0.20], yaw, 0.0, 0.0, 7, 5, skin, 15, 3.0, 1.0, 0.0);
    r.push_ellipsoid(xf(head, yaw, [0.0, 0.08, -0.02]), [0.21, 0.11, 0.21], yaw, 0.0, 0.0, 7, 4, [0.18, 0.14, 0.12], 9, 2.0, 0.95, 0.0);
    for side in [-1.0f32, 1.0] {
        r.push_ellipsoid(xf(head, yaw, [side * 0.07, 0.02, 0.18]), [0.03, 0.03, 0.02], yaw, 0.0, 0.0, 4, 3, [0.06, 0.06, 0.08], 15, 3.0, 1.0, 0.0);
        // Animated arms for Dance / Wave / Crab Rave / Air Guitar
        let arm_y = match emote {
            1 => 1.55 + (time_sec * 10.0 + side).sin() * 0.25,
            2 if side > 0.0 => 1.72 + (time_sec * 10.0).sin() * 0.16,
            3 => 1.62 + (time_sec * 14.0).sin().abs() * 0.22,
            4 => 1.12 + (time_sec * 16.0 * side).sin() * 0.12,
            _ => 0.88,
        };
        let arm_x = if emote == 3 { side * 0.56 } else { side * 0.38 };
        let arm_z = if emote == 4 { 0.32 } else { 0.08 };
        r.push_tapered_limb(xf(base, yaw, [side * 0.28, 1.34, 0.0]), xf(base, yaw, [arm_x, arm_y, arm_z]), 0.085, 0.065, 5, skin, 15, 3.0, 0.95, 0.0);
    }
    r.push_blob_shadow(pos[0], pos[1], pos[2], 0.55);
}

// ============================================================
// STUDIO BUILDINGS, VEHICLES, CANOES & CUTSCENE GALLEON
// ============================================================
pub fn draw_building(r: &mut Renderer, meshes: &MeshLib, b: &PlacedBuilding, time_sec: f32) {
    let p = b.pos;
    if b.is_campfire {
        if !meshes.draw(r, "bonfire", [p[0], p[1] - 0.08, p[2]], b.yaw, 1.25, [1.0, 1.0, 1.0], 2.0, 0.25) {
            // Ring of 8 rounded river stones
            for k in 0..8 {
                let a = (k as f32) * (std::f32::consts::TAU / 8.0);
                r.push_ellipsoid([p[0] + a.cos() * 0.76, p[1] + 0.08, p[2] + a.sin() * 0.76], [0.22, 0.16, 0.20], a, 0.0, 0.0, 6, 4, [0.48, 0.48, 0.52], 4, 0.0, 0.85, 0.0);
            }
            for k in 0..3 {
                let a = (k as f32) * 1.05;
                r.push_tapered_limb([p[0] - a.cos() * 0.55, p[1] + 0.06, p[2] - a.sin() * 0.55], [p[0] + a.cos() * 0.55, p[1] + 0.36, p[2] + a.sin() * 0.55], 0.10, 0.08, 6, [0.32, 0.20, 0.12], 2, 2.0, 0.8, 0.0);
            }
        }
        // Layered flickering HDR emissive flames (triggers real HDR Bloom!)
        let fl = 0.72 + (time_sec * 13.0).sin().abs() * 0.32;
        let sway = (time_sec * 9.0).cos() * 0.08;
        r.push_tapered_limb([p[0], p[1] + 0.15, p[2]], [p[0] + sway, p[1] + 0.25 + fl, p[2]], 0.36, 0.02, 7, [1.0, 0.42, 0.08], 10, 7.0, 1.0, 2.4);
        r.push_tapered_limb([p[0], p[1] + 0.18, p[2]], [p[0] - sway * 0.7, p[1] + 0.20 + fl * 0.7, p[2]], 0.22, 0.01, 6, [1.0, 0.88, 0.32], 10, 7.0, 1.0, 2.8);
    } else if b.is_deer_blind {
        // 4 full-height timber corner posts (ground -> roof!) + diagonal cross-bracing + front ladder
        let corners = [(-1.05, -1.05), (1.05, -1.05), (-1.05, 1.05), (1.05, 1.05)];
        for (cx, cz) in corners {
            r.push_tapered_limb([p[0] + cx, p[1] - 0.2, p[2] + cz], [p[0] + cx, p[1] + 4.85, p[2] + cz], 0.14, 0.11, 6, [0.46, 0.30, 0.14], 2, 2.0, 0.9, 0.0);
        }
        // X-bracing on stilts
        r.push_tapered_limb([p[0] - 1.05, p[1] + 0.2, p[2] - 1.05], [p[0] + 1.05, p[1] + 2.9, p[2] - 1.05], 0.07, 0.07, 5, [0.46, 0.30, 0.16], 2, 2.0, 0.9, 0.0);
        r.push_tapered_limb([p[0] + 1.05, p[1] + 0.2, p[2] - 1.05], [p[0] - 1.05, p[1] + 2.9, p[2] - 1.05], 0.07, 0.07, 5, [0.46, 0.30, 0.16], 2, 2.0, 0.9, 0.0);
        // Front climbable wooden ladder (rails + 6 rungs)
        for lx in [-0.32f32, 0.32] {
            r.push_tapered_limb([p[0] + lx, p[1] - 0.1, p[2] + 1.48], [p[0] + lx, p[1] + 3.25, p[2] + 1.18], 0.055, 0.055, 5, [0.54, 0.36, 0.18], 2, 2.0, 0.95, 0.0);
        }
        for rung in 0..6 {
            let ry = p[1] + 0.45 + (rung as f32) * 0.48;
            let rz = p[2] + 1.45 - (rung as f32) * 0.05;
            r.push_tapered_limb([p[0] - 0.32, ry, rz], [p[0] + 0.32, ry, rz], 0.04, 0.04, 4, [0.62, 0.44, 0.22], 2, 2.0, 1.0, 0.0);
        }
        // Deck + wooden sniper railing + warm golden pitched thatch roof
        r.push_box_mat([p[0], p[1] + 3.15, p[2]], [1.45, 0.16, 1.45], [0.60, 0.42, 0.22], 7, 2.0, 0.95, 0.0);
        r.push_box_mat([p[0], p[1] + 3.72, p[2] - 1.25], [1.35, 0.52, 0.12], [0.52, 0.36, 0.18], 7, 2.0, 0.92, 0.0);
        r.push_box_mat([p[0] - 1.25, p[1] + 3.72, p[2]], [0.12, 0.52, 1.25], [0.52, 0.36, 0.18], 7, 2.0, 0.92, 0.0);
        r.push_box_mat([p[0] + 1.25, p[1] + 3.72, p[2]], [0.12, 0.52, 1.25], [0.52, 0.36, 0.18], 7, 2.0, 0.92, 0.0);
        r.push_tapered_limb([p[0], p[1] + 4.72, p[2]], [p[0], p[1] + 5.75, p[2]], 2.15, 0.14, 4, [0.96, 0.80, 0.36], 7, 2.0, 1.0, 0.05);
    } else if b.is_turret {
        // Armored tripod + rotating gun housing + twin barrels + HDR cyan optic
        for k in 0..3 {
            let a = (k as f32) * 2.09;
            r.push_tapered_limb([p[0] + a.cos() * 0.85, p[1] - 0.1, p[2] + a.sin() * 0.85], [p[0], p[1] + 0.95, p[2]], 0.10, 0.08, 5, [0.34, 0.38, 0.44], 8, 4.0, 0.85, 0.0);
        }
        let tyaw = time_sec * 1.4;
        r.push_oriented_box_mat([p[0], p[1] + 1.22, p[2]], [0.42, 0.32, 0.56], tyaw, 0.0, 0.0, [0.38, 0.46, 0.54], 8, 4.0, 1.0, 0.0);
        for side in [-0.14f32, 0.14] {
            let b0 = xf([p[0], p[1] + 1.22, p[2]], tyaw, [side, 0.0, 0.50]);
            let b1 = xf([p[0], p[1] + 1.22, p[2]], tyaw, [side, 0.0, 1.38]);
            r.push_tapered_limb(b0, b1, 0.055, 0.048, 6, [0.22, 0.26, 0.30], 8, 4.0, 1.0, 0.0);
        }
        r.push_ellipsoid(xf([p[0], p[1] + 1.38, p[2]], tyaw, [0.0, 0.0, 0.56]), [0.09, 0.09, 0.08], tyaw, 0.0, 0.0, 6, 4, [0.18, 0.96, 1.0], 15, 7.0, 1.0, 2.2);
    } else if b.is_radar {
        // Steel lattice tower + spinning parabolic radar dish + blinking red HDR beacon
        for (cx, cz) in [(-0.55, -0.55), (0.55, -0.55), (-0.55, 0.55), (0.55, 0.55)] {
            r.push_tapered_limb([p[0] + cx, p[1] - 0.1, p[2] + cz], [p[0] + cx * 0.45, p[1] + 3.4, p[2] + cz * 0.45], 0.09, 0.06, 5, [0.58, 0.62, 0.68], 8, 4.0, 0.9, 0.0);
        }
        let dyaw = time_sec * 2.1;
        r.push_ellipsoid([p[0], p[1] + 3.85, p[2]], [1.35, 0.85, 0.22], dyaw, 0.25, 0.0, 9, 5, [0.84, 0.88, 0.92], 8, 4.0, 1.0, 0.0);
        let blink = if (time_sec * 4.0).sin() > 0.0 { 2.6 } else { 0.3 };
        r.push_ellipsoid([p[0], p[1] + 4.85, p[2]], [0.14, 0.14, 0.14], 0.0, 0.0, 0.0, 5, 4, [1.0, 0.18, 0.18], 15, 7.0, 1.0, blink);
    } else if b.item_key.contains("jump_pad") {
        // 🚀 Volcanic Bounce Pad with pulsing neon-cyan HDR launch ring!
        let pulse = 1.6 + (time_sec * 8.0).sin().abs() * 1.2;
        r.push_box_mat(xf(p, b.yaw, [0.0, 0.16, 0.0]), [1.35, 0.16, 1.35], [0.24, 0.28, 0.34], 8, 4.0, 0.95, 0.0);
        r.push_ellipsoid(xf(p, b.yaw, [0.0, 0.34, 0.0]), [1.05, 0.10, 1.05], b.yaw, 0.0, 0.0, 10, 4, [0.16, 0.96, 1.0], 15, 7.0, 1.0, pulse);
    } else if b.item_key.contains("tiki_disco") {
        // 🪩 Tiki Disco Totem — rainbow pulsing HDR laser crystal!
        let r_c = 0.55 + 0.45 * (time_sec * 4.5).sin();
        let g_c = 0.55 + 0.45 * (time_sec * 4.5 + 2.09).sin();
        let b_c = 0.55 + 0.45 * (time_sec * 4.5 + 4.18).sin();
        r.push_box_mat([p[0], p[1] + 1.25, p[2]], [0.68, 1.25, 0.68], [0.42, 0.30, 0.22], 6, 2.0, 0.95, 0.1);
        r.push_ellipsoid([p[0], p[1] + 3.0, p[2]], [0.62, 0.62, 0.62], time_sec * 3.0, time_sec * 1.4, 0.0, 8, 6, [r_c, g_c, b_c], 15, 7.0, 1.0, 2.6);
        r.push_tapered_limb([p[0], p[1] + 3.4, p[2]], [p[0], p[1] + 18.0, p[2]], 0.18, 0.04, 6, [r_c, g_c, b_c], 15, 7.0, 1.0, 2.2);
    } else if b.item_key.contains("cannon") {
        // 💣 Pirate Coconut Mortar on heavy timber carriage!
        r.push_oriented_box_mat(xf(p, b.yaw, [0.0, 0.35, 0.0]), [0.72, 0.32, 0.95], b.yaw, 0.0, 0.0, [0.48, 0.30, 0.14], 7, 2.0, 0.9, 0.0);
        let b0 = xf(p, b.yaw, [0.0, 0.65, 0.45]);
        let b1 = xf(p, b.yaw, [0.0, 1.35, -1.25]);
        r.push_tapered_limb(b0, b1, 0.34, 0.24, 8, [0.22, 0.24, 0.28], 8, 4.0, 1.0, 0.0);
    } else if b.item_key.contains("pier") || b.item_key.contains("dock") {
        // Walkable Wooden Pier / Dock on heavy timber stilts + mooring bollards!
        let plank = [0.64, 0.44, 0.24];
        let piling = [0.38, 0.24, 0.12];
        r.push_oriented_box_mat(xf(p, b.yaw, [0.0, 0.48, 0.0]), [1.65, 0.14, 2.85], b.yaw, 0.0, 0.0, plank, 7, 2.0, 0.96, 0.0);
        // Side trim rails + 4 timber stilts driven into seabed + mooring posts
        for (sx, sz) in [(-1.45, -2.4), (1.45, -2.4), (-1.45, 2.4), (1.45, 2.4)] {
            let bot = xf(p, b.yaw, [sx, -3.2, sz]);
            let top = xf(p, b.yaw, [sx, 1.15, sz]);
            r.push_tapered_limb(bot, top, 0.16, 0.14, 6, piling, 2, 2.0, 0.85, 0.0);
        }
    } else if b.item_key == "build_thatch_foundation" {
        // Iconic Island Thatch Hut (timber walls + dark doorway + pitched golden straw roof!)
        let wall = [0.56, 0.40, 0.22];
        let thatch = [0.88, 0.74, 0.34];
        r.push_oriented_box_mat(xf(p, b.yaw, [0.0, 1.05, 0.0]), [1.55, 1.05, 1.55], b.yaw, 0.0, 0.0, wall, 7, 2.0, 0.92, 0.0);
        // Dark doorway cutout
        r.push_oriented_box_mat(xf(p, b.yaw, [0.0, 0.80, 1.56]), [0.46, 0.78, 0.05], b.yaw, 0.0, 0.0, [0.10, 0.07, 0.05], 15, 0.0, 0.5, 0.0);
        // Pitched golden thatch pyramid roof
        r.push_tapered_limb(xf(p, b.yaw, [0.0, 2.05, 0.0]), xf(p, b.yaw, [0.0, 3.65, 0.0]), 2.45, 0.12, 4, thatch, 7, 2.0, 1.0, 0.0);
    } else {
        let (tile, mat, col) = if b.item_key.contains("bunker") {
            (11, 0.0, [0.60, 0.62, 0.58])
        } else if b.item_key.contains("metal") || b.item_key.contains("tech") {
            (8, 4.0, [0.68, 0.74, 0.80])
        } else if b.item_key.contains("stone") {
            (4, 0.0, [0.54, 0.54, 0.58])
        } else {
            (7, 2.0, [0.74, 0.58, 0.36])
        };
        r.push_oriented_box_mat(xf(p, b.yaw, [0.0, 0.82, 0.0]), [1.15, 0.85, 1.15], b.yaw, 0.0, 0.0, col, tile, mat, 0.95, 0.0);
        for (cx, cz) in [(-1.08, -1.08), (1.08, -1.08), (-1.08, 1.08), (1.08, 1.08)] {
            r.push_oriented_box_mat(xf(p, b.yaw, [cx, 0.85, cz]), [0.12, 0.92, 0.12], b.yaw, 0.0, 0.0, [col[0] * 0.72, col[1] * 0.72, col[2] * 0.72], 2, mat, 0.85, 0.0);
        }
    }
}

pub fn draw_canoe(r: &mut Renderer, meshes: &MeshLib, c: &Canoe) {
    let yaw = (c.target_x - c.pos[0]).atan2(c.target_z - c.pos[2]);
    if meshes.draw(r, "boat", [c.pos[0], c.pos[1] - 0.1, c.pos[2]], yaw, 1.35, [1.0, 1.0, 1.0], 2.0, 0.0) {
        return;
    }
    let hull = [0.46, 0.28, 0.14];
    r.push_ellipsoid(c.pos, [0.62, 0.30, 2.25], yaw, 0.0, 0.0, 8, 5, hull, 13, 2.0, 0.95, 0.0);
    r.push_tapered_limb(xf(c.pos, yaw, [0.0, 0.05, 1.75]), xf(c.pos, yaw, [0.0, 0.42, 2.65]), 0.36, 0.05, 5, [0.56, 0.32, 0.16], 13, 2.0, 1.0, 0.0);
    r.push_tapered_limb(xf(c.pos, yaw, [0.0, 0.05, -1.75]), xf(c.pos, yaw, [0.0, 0.36, -2.55]), 0.34, 0.05, 5, [0.56, 0.32, 0.16], 13, 2.0, 1.0, 0.0);
}

pub fn draw_vehicle(r: &mut Renderer, v: &Vehicle, time_sec: f32) {
    let p = v.pos;
    match v.kind {
        VehicleKind::FighterJet | VehicleKind::BananaJet => {
            let body = if v.kind == VehicleKind::BananaJet { [0.98, 0.84, 0.14] } else { [0.76, 0.80, 0.86] };
            let accent = if v.kind == VehicleKind::BananaJet { [0.36, 0.24, 0.08] } else { [0.92, 0.24, 0.18] };
            // Sleek tapered metallic clearcoat fuselage & pointed nosecone
            r.push_ellipsoid(p, [0.72, 0.48, 2.65], v.yaw, v.pitch, v.roll, 10, 6, body, 8, 4.0, 1.0, 0.0);
            r.push_tapered_limb(xf(p, v.yaw, [0.0, 0.0, -2.0]), xf(p, v.yaw, [0.0, -0.05, -3.7]), 0.56, 0.06, 8, accent, 8, 4.0, 1.0, 0.0);
            // Glossy tinted clearcoat glass canopy
            r.push_ellipsoid(xf(p, v.yaw, [0.0, 0.42, -0.65]), [0.42, 0.32, 1.15], v.yaw, v.pitch, v.roll, 8, 5, [0.14, 0.32, 0.46], 15, 6.0, 1.0, 0.0);
            // Swept delta wings + twin canted vertical tail stabilizers
            r.push_oriented_box_mat(xf(p, v.yaw, [0.0, -0.04, 0.35]), [3.45, 0.08, 1.05], v.yaw, v.pitch, v.roll, body, 8, 4.0, 0.95, 0.0);
            r.push_oriented_box_mat(xf(p, v.yaw, [-0.62, 0.56, 1.85]), [0.08, 0.68, 0.65], v.yaw, v.pitch, v.roll - 0.28, accent, 8, 4.0, 1.0, 0.0);
            r.push_oriented_box_mat(xf(p, v.yaw, [0.62, 0.56, 1.85]), [0.08, 0.68, 0.65], v.yaw, v.pitch, v.roll + 0.28, accent, 8, 4.0, 1.0, 0.0);
            // Underwing missiles
            for side in [-1.8f32, 1.8] {
                r.push_tapered_limb(xf(p, v.yaw, [side, -0.22, 0.6]), xf(p, v.yaw, [side, -0.22, -0.75]), 0.09, 0.04, 6, [0.95, 0.95, 0.95], 8, 4.0, 1.0, 0.0);
            }
            // Glowing HDR afterburner exhaust cone!
            let pulse = 1.1 + (time_sec * 24.0).sin().abs() * 0.45;
            r.push_tapered_limb(xf(p, v.yaw, [0.0, 0.0, 2.35]), xf(p, v.yaw, [0.0, 0.0, 2.35 + pulse]), 0.36, 0.04, 8, [0.35, 0.72, 1.0], 10, 7.0, 1.0, 2.8);
        }
        VehicleKind::Helicopter => {
            r.push_ellipsoid(p, [0.88, 0.72, 1.55], v.yaw, v.pitch, v.roll, 9, 6, [0.24, 0.34, 0.42], 8, 4.0, 1.0, 0.0);
            r.push_ellipsoid(xf(p, v.yaw, [0.0, 0.10, -0.95]), [0.68, 0.48, 0.65], v.yaw, v.pitch, v.roll, 8, 5, [0.16, 0.36, 0.52], 15, 6.0, 1.0, 0.0);
            // Tail boom + spinning tail rotor + main rotor
            r.push_tapered_limb(xf(p, v.yaw, [0.0, 0.15, 1.2]), xf(p, v.yaw, [0.0, 0.25, 3.6]), 0.24, 0.10, 6, [0.28, 0.38, 0.46], 8, 4.0, 0.95, 0.0);
            r.push_oriented_box_mat([p[0], p[1] + 1.08, p[2]], [3.4, 0.05, 0.18], time_sec * 22.0, 0.0, 0.0, [0.14, 0.16, 0.20], 8, 4.0, 1.0, 0.0);
            r.push_oriented_box_mat([p[0], p[1] + 1.08, p[2]], [0.18, 0.05, 3.4], time_sec * 22.0, 0.0, 0.0, [0.14, 0.16, 0.20], 8, 4.0, 1.0, 0.0);
        }
        _ => {
            // Raft / Sailboat / Motorboat / Hovercraft
            let hull = match v.kind {
                VehicleKind::Motorboat => [0.86, 0.88, 0.92],
                VehicleKind::Hovercraft => [0.28, 0.68, 0.42],
                _ => [0.58, 0.38, 0.20],
            };
            let mat = if matches!(v.kind, VehicleKind::Motorboat | VehicleKind::Hovercraft) { 4.0 } else { 2.0 };
            r.push_ellipsoid(p, [1.05, 0.36, 2.2], v.yaw, v.pitch, v.roll, 9, 5, hull, 7, mat, 0.95, 0.0);
            if v.kind == VehicleKind::Sailboat {
                r.push_tapered_limb(p, [p[0], p[1] + 3.4, p[2]], 0.09, 0.06, 6, [0.46, 0.30, 0.14], 2, 2.0, 1.0, 0.0);
                r.push_oriented_box_mat([p[0], p[1] + 1.9, p[2] - 0.15], [1.45, 1.15, 0.06], v.yaw, 0.0, 0.0, [0.96, 0.94, 0.88], 15, 2.0, 1.0, 0.0);
            }
        }
    }
}

pub fn draw_galleon(r: &mut Renderer, ct: f32, ship_z: f32, storm_flash: f32) {
    let hull = [0.42, 0.25, 0.13];
    let trim = [0.64, 0.46, 0.24];
    let sail = [0.92, 0.88, 0.78];

    if ct < 4.0 {
        let roll = (ct * 2.5).sin() * 0.20;
        let pitch = (ct * 1.8).cos() * 0.13;
        r.push_ellipsoid([0.0, 1.1, ship_z], [2.25, 1.35, 5.4], 0.0, pitch, roll, 10, 6, hull, 7, 2.0, 0.95, 0.0);
        // Stern cabin with warm HDR lantern windows!
        r.push_oriented_box_mat([0.0, 2.3, ship_z + 2.6], [1.75, 0.95, 1.65], 0.0, pitch, roll, trim, 7, 2.0, 0.95, 0.0);
        r.push_oriented_box_mat([0.0, 2.4, ship_z + 4.28], [1.15, 0.35, 0.08], 0.0, pitch, roll, [1.0, 0.78, 0.32], 15, 7.0, 1.0, 2.2);
        // Bowsprit + 2 masts + billowing sails
        r.push_tapered_limb([0.0, 1.8, ship_z - 4.4], [0.0, 2.8, ship_z - 7.4], 0.18, 0.06, 6, trim, 2, 2.0, 1.0, 0.0);
        for mz in [-1.2f32, 1.6] {
            r.push_tapered_limb([0.0, 1.8, ship_z + mz], [0.0, 6.8, ship_z + mz], 0.18, 0.11, 6, trim, 2, 2.0, 1.0, 0.0);
            r.push_oriented_box_mat([0.0, 4.7, ship_z + mz - 0.3], [2.2, 1.75, 0.10], 0.0, pitch, roll, sail, 15, 2.0, 1.0, 0.0);
        }
    } else if ct < 9.5 {
        let s = (ct - 4.0) * 0.85;
        // Dramatic split: bow & stern halves pitch apart and sink!
        r.push_ellipsoid([-s * 0.95, 0.95 - s * 0.55, ship_z - 2.6], [2.05, 1.15, 2.75], 0.25, -s * 0.24, s * 0.20, 9, 5, hull, 7, 2.0, 0.9, 0.0);
        r.push_ellipsoid([s * 1.05, 1.0 - s * 0.45, ship_z + 2.6], [2.05, 1.15, 2.75], -0.28, s * 0.25, -s * 0.22, 9, 5, hull, 7, 2.0, 0.9, 0.0);
        r.push_oriented_box_mat([s * 1.05, 2.1 - s * 0.45, ship_z + 3.4], [1.45, 0.75, 1.35], -0.28, s * 0.25, -s * 0.22, trim, 7, 2.0, 0.9, 0.0);
        if storm_flash > 0.2 {
            // Jagged HDR lightning strike bolt
            r.push_tapered_limb([0.6, 26.0, ship_z], [-0.4, 13.0, ship_z], 0.28, 0.18, 5, [0.92, 0.96, 1.0], 14, 7.0, 1.0, 3.0);
            r.push_tapered_limb([-0.4, 13.0, ship_z], [0.2, 0.5, ship_z], 0.22, 0.12, 5, [0.92, 0.96, 1.0], 14, 7.0, 1.0, 3.0);
        }
    }
}

// ============================================================
// FIRST-PERSON HELD TOOL / WEAPON VIEWMODEL (SWINGS ON ATTACK!)
// ============================================================
pub fn draw_first_person_weapon(
    r: &mut Renderer,
    cam: [f32; 3],
    yaw: f32,
    pitch: f32,
    swing: f32,
    weapon_key: &str,
) {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let fwd = [sy * cp, sp, -cy * cp];
    let right = [cy, 0.0, sy];
    let up = [
        right[1] * fwd[2] - right[2] * fwd[1],
        right[2] * fwd[0] - right[0] * fwd[2],
        right[0] * fwd[1] - right[1] * fwd[0],
    ];
    let sw = (swing * std::f32::consts::PI).sin();
    let hand = [
        cam[0] + fwd[0] * (0.72 + sw * 0.22) + right[0] * (0.36 - sw * 0.14) - up[0] * (0.30 + sw * 0.14),
        cam[1] + fwd[1] * (0.72 + sw * 0.22) + right[1] * (0.36 - sw * 0.14) - up[1] * (0.30 + sw * 0.14),
        cam[2] + fwd[2] * (0.72 + sw * 0.22) + right[2] * (0.36 - sw * 0.14) - up[2] * (0.30 + sw * 0.14),
    ];

    if weapon_key.contains("tiki") || weapon_key.contains("staff") {
        let tip = [hand[0] + fwd[0] * 0.45 + up[0] * 0.42, hand[1] + fwd[1] * 0.45 + up[1] * 0.42, hand[2] + fwd[2] * 0.45 + up[2] * 0.42];
        r.push_tapered_limb(hand, tip, 0.032, 0.026, 6, [0.46, 0.28, 0.14], 2, 2.0, 1.0, 0.0);
        r.push_ellipsoid(tip, [0.09, 0.11, 0.09], yaw, 0.0, 0.0, 6, 4, [0.82, 0.28, 1.0], 15, 7.0, 1.0, 2.4);
    } else if weapon_key.contains("launcher") || weapon_key.contains("rifle") || weapon_key.contains("cannon") || weapon_key.contains("minigun") {
        let barrel_col = if weapon_key.contains("banana") { [0.98, 0.84, 0.14] } else { [0.28, 0.32, 0.38] };
        let muzzle = [hand[0] + fwd[0] * 0.65, hand[1] + fwd[1] * 0.65, hand[2] + fwd[2] * 0.65];
        r.push_tapered_limb(hand, muzzle, 0.065, 0.052, 7, barrel_col, 8, 4.0, 1.0, 0.0);
        r.push_oriented_box_mat(
            [hand[0] + fwd[0] * 0.22 + up[0] * 0.09, hand[1] + fwd[1] * 0.22 + up[1] * 0.09, hand[2] + fwd[2] * 0.22 + up[2] * 0.09],
            [0.03, 0.03, 0.14], yaw, pitch, 0.0, [0.16, 0.18, 0.22], 8, 4.0, 1.0, 0.0,
        );
    } else {
        // Classic Survival Axe / Hatchet (wooden shaft + gleaming steel blade!)
        let head = [
            hand[0] + fwd[0] * (0.25 + sw * 0.30) + up[0] * (0.36 - sw * 0.24),
            hand[1] + fwd[1] * (0.25 + sw * 0.30) + up[1] * (0.36 - sw * 0.24),
            hand[2] + fwd[2] * (0.25 + sw * 0.30) + up[2] * (0.36 - sw * 0.24),
        ];
        r.push_tapered_limb(hand, head, 0.028, 0.025, 6, [0.54, 0.34, 0.16], 2, 2.0, 1.0, 0.0);
        r.push_oriented_box_mat(
            [head[0] + fwd[0] * 0.08, head[1] + fwd[1] * 0.08, head[2] + fwd[2] * 0.08],
            [0.022, 0.10, 0.13], yaw, pitch - sw * 0.9, 0.0, [0.76, 0.80, 0.86], 8, 4.0, 1.0, 0.0,
        );
    }
}
