#![recursion_limit = "256"]

mod items;
mod mesh_lib;
mod models;
mod renderer;
mod world;

use items::ItemRegistry;
use mesh_lib::MeshLib;
use renderer::{GraphicsPreset, Renderer};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{HtmlCanvasElement, KeyboardEvent, MouseEvent, WebGl2RenderingContext};
use world::{
    EntityKind, FishingState, PlacedBuilding, Projectile, ResourceKind, Vehicle, VehicleKind,
    Weather, WorldState,
};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = window)]
    fn shiprekd_on_hud_update(json: &str);
    #[wasm_bindgen(js_namespace = window)]
    fn shiprekd_on_cutscene_end();
    #[wasm_bindgen(js_namespace = window)]
    fn shiprekd_play_sfx(name: &str);
}

const BUILD_CYCLE: &[&str] = &[
    "build_thatch_foundation",
    "build_wood_wall",
    "build_wood_pier",
    "build_wood_deer_blind",
    "build_thatch_campfire",
    "build_bunker_wall",
    "build_metal_auto_turret",
    "build_metal_radar_tower",
    "build_tech_jump_pad",
    "build_tech_cannon",
    "build_tech_tiki_disco",
];

pub struct PeerPlayer {
    pub pos: [f32; 3],
    pub yaw: f32,
    pub emote: u8,
}

pub struct InputState {
    pub keys: [bool; 256],
    pub move_x: f32,
    pub move_y: f32,
    pub look_dx: f32,
    pub look_dy: f32,
    pub jump_pressed: bool,
    pub attack_pressed: bool,
    pub interact_pressed: bool,
    pub build_mode: bool,
    pub build_snap: bool,
    pub build_rot_offset: f32,
    pub build_idx: usize,
    pub selected_build_key: String,
    pub throttle: f32,
    pub touch_attack_cd: f32,
    pub jump_held: bool,
    pub gliding: bool,
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            keys: [false; 256],
            move_x: 0.0,
            move_y: 0.0,
            look_dx: 0.0,
            look_dy: 0.0,
            jump_pressed: false,
            attack_pressed: false,
            interact_pressed: false,
            build_mode: false,
            build_snap: true,
            build_rot_offset: 0.0,
            build_idx: 0,
            selected_build_key: BUILD_CYCLE[0].into(),
            throttle: 0.0,
            touch_attack_cd: 0.0,
            jump_held: false,
            gliding: false,
        }
    }
}

#[derive(PartialEq, Eq)]
pub enum GameMode {
    Lobby,
    Cutscene,
    Playing,
}

pub struct Engine {
    canvas: HtmlCanvasElement,
    canvas_w: u32,
    canvas_h: u32,
    renderer: Renderer,
    meshes: MeshLib,
    registry: ItemRegistry,
    world: WorldState,
    input: InputState,
    peers: HashMap<String, PeerPlayer>,
    mode: GameMode,
    cutscene_time: f32,
    vy: f32,
    on_ground: bool,
    last_time_ms: f64,
    hud_accum: f32,
    fps_accum: f32,
    fps_frames: u32,
    fps: f32,
    swing_timer: f32,
    hitmarker_timer: f32,
}

thread_local! {
    static ENGINE: RefCell<Option<Rc<RefCell<Engine>>>> = RefCell::new(None);
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let doc = window.document().ok_or("no doc")?;
    let canvas: HtmlCanvasElement = doc
        .get_element_by_id("game-canvas")
        .ok_or("no canvas")?
        .dyn_into()?;

    let gl: WebGl2RenderingContext = canvas
        .get_context("webgl2")?
        .ok_or("webgl2 unsupported")?
        .dyn_into()?;

    let dpr = window.device_pixel_ratio().min(2.0).max(1.0);
    let w = ((canvas.client_width().max(320) as f64) * dpr) as u32;
    let h = ((canvas.client_height().max(240) as f64) * dpr) as u32;
    canvas.set_width(w);
    canvas.set_height(h);

    let renderer = Renderer::new(gl, w, h)?;
    let registry = ItemRegistry::new();
    let mut world = WorldState::new("default-oasis".into(), 42069);

    // Starter survival kit
    world.inventory.insert(registry.id_of("wood"), 16);
    world.inventory.insert(registry.id_of("stone"), 10);
    world.inventory.insert(registry.id_of("thatch"), 12);
    world.inventory.insert(registry.id_of("fiber"), 8);
    world.inventory.insert(registry.id_of("fresh_coconut"), 4);
    world.inventory.insert(registry.id_of("crude_wood_axe"), 1);

    // Starter Driftwood Raft at the pier + Fighter Jet parked on the far beach!
    world.vehicles.push(Vehicle {
        id: 1,
        kind: VehicleKind::Raft,
        pos: [18.0, 0.1, 202.0],
        vel: [0.0; 3],
        yaw: 0.2,
        pitch: 0.0,
        roll: 0.0,
        hp: 150.0,
    });
    let jet_y = world.terrain_height(34.0, 178.0).max(0.5) + 0.9;
    world.vehicles.push(Vehicle {
        id: 2,
        kind: VehicleKind::FighterJet,
        pos: [34.0, jet_y, 178.0],
        vel: [0.0; 3],
        yaw: -0.6,
        pitch: 0.0,
        roll: 0.0,
        hp: 400.0,
    });

    let engine = Rc::new(RefCell::new(Engine {
        canvas: canvas.clone(),
        canvas_w: w,
        canvas_h: h,
        renderer,
        meshes: MeshLib::empty(),
        registry,
        world,
        input: InputState::default(),
        peers: HashMap::new(),
        mode: GameMode::Lobby,
        cutscene_time: 0.0,
        vy: 0.0,
        on_ground: true,
        last_time_ms: 0.0,
        hud_accum: 0.0,
        fps_accum: 0.0,
        fps_frames: 0,
        fps: 60.0,
        swing_timer: 0.0,
        hitmarker_timer: 0.0,
    }));

    ENGINE.with(|e| *e.borrow_mut() = Some(engine.clone()));
    attach_events(&window, &canvas, engine.clone())?;

    // Start RAF loop
    let f: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let g = f.clone();
    let eng_loop = engine;
    *g.borrow_mut() = Some(Closure::wrap(Box::new(move |now_ms: f64| {
        if let Ok(mut eng) = eng_loop.try_borrow_mut() {
            eng.tick(now_ms);
        }
        if let Some(win) = web_sys::window() {
            let _ = win.request_animation_frame(
                f.borrow().as_ref().unwrap().as_ref().unchecked_ref(),
            );
        }
    }) as Box<dyn FnMut(f64)>));

    window.request_animation_frame(g.borrow().as_ref().unwrap().as_ref().unchecked_ref())?;
    Ok(())
}

impl Engine {
    fn sync_canvas_size(&mut self) {
        let Some(win) = web_sys::window() else { return };
        let dpr = win.device_pixel_ratio().min(2.0).max(1.0);
        let cw = ((self.canvas.client_width().max(320) as f64) * dpr) as u32;
        let ch = ((self.canvas.client_height().max(240) as f64) * dpr) as u32;
        if cw != self.canvas_w || ch != self.canvas_h {
            self.canvas_w = cw;
            self.canvas_h = ch;
            self.canvas.set_width(cw);
            self.canvas.set_height(ch);
            self.renderer.resize(cw, ch);
        }
    }

    fn tick(&mut self, now_ms: f64) {
        let dt_raw = if self.last_time_ms == 0.0 {
            0.016
        } else {
            ((now_ms - self.last_time_ms) / 1000.0) as f32
        };
        let min_frame = 1.0 / self.renderer.preset.fps_cap() as f32;
        if dt_raw < min_frame * 0.85 {
            return;
        }
        self.last_time_ms = now_ms;
        let dt = dt_raw.min(0.05);
        let time_sec = (now_ms * 0.001) as f32;

        self.fps_accum += dt_raw;
        self.fps_frames += 1;
        if self.fps_accum >= 0.5 {
            self.fps = (self.fps_frames as f32) / self.fps_accum.max(0.01);
            self.fps_accum = 0.0;
            self.fps_frames = 0;
        }

        if self.input.touch_attack_cd > 0.0 {
            self.input.touch_attack_cd -= dt;
        }
        if self.swing_timer > 0.0 {
            self.swing_timer = (self.swing_timer - dt * 3.8).max(0.0);
        }
        if self.hitmarker_timer > 0.0 {
            self.hitmarker_timer = (self.hitmarker_timer - dt).max(0.0);
        }

        match self.mode {
            GameMode::Lobby => {
                self.world.time_of_day = 0.26;
                let t = (now_ms * 0.00028) as f32;
                let cam = [t.sin() * 14.0 + 2.0, 6.2, 188.0 + t.cos() * 4.0];
                let target = [0.0, 2.4, 168.0];
                self.render_scene(cam, target, time_sec, false);
            }
            GameMode::Cutscene => {
                self.cutscene_time += dt;
                self.render_cutscene(time_sec);
                if self.cutscene_time >= 12.0 {
                    self.world.cutscene_seen = true;
                    self.mode = GameMode::Playing;
                    self.world.push_toast("🏝️ Washed ashore! Survive & build!");
                    shiprekd_on_cutscene_end();
                    self.emit_hud();
                }
            }
            GameMode::Playing => {
                self.update_player(dt);
                let max_p = self.renderer.preset.max_particles();
                self.world.step(dt, &self.registry, max_p);
                for sfx in self.world.drain_sfx() {
                    shiprekd_play_sfx(sfx);
                }
                let (cam, target) = self.compute_camera(time_sec);
                self.render_scene(cam, target, time_sec, false);

                self.hud_accum += dt;
                if self.hud_accum >= 0.14 {
                    self.hud_accum = 0.0;
                    self.emit_hud();
                }
            }
        }
    }

    fn update_player(&mut self, dt: f32) {
        if self.world.player_dead {
            self.input.jump_pressed = false;
            self.input.attack_pressed = false;
            self.input.interact_pressed = false;
            return;
        }
        self.world.player_yaw += self.input.look_dx * 0.0035;
        self.world.player_pitch =
            (self.world.player_pitch - self.input.look_dy * 0.0035).clamp(-1.3, 1.3);
        self.input.look_dx = 0.0;
        self.input.look_dy = 0.0;

        let mut mx = self.input.move_x;
        let mut mz = self.input.move_y;
        if self.input.keys[87] { mz -= 1.0; } // W (forward)
        if self.input.keys[83] { mz += 1.0; } // S (back)
        if self.input.keys[65] { mx -= 1.0; } // A (left)
        if self.input.keys[68] { mx += 1.0; } // D (right)

        let mut fwd_in = -mz;
        let mut right_in = mx;
        let mag = (fwd_in * fwd_in + right_in * right_in).sqrt();
        if mag > 1.0 {
            fwd_in /= mag;
            right_in /= mag;
        }

        // Camera forward = (sin_y, -cos_y), camera right = (cos_y, sin_y)
        let (sin_y, cos_y) = self.world.player_yaw.sin_cos();
        let wx = sin_y * fwd_in + cos_y * right_in;
        let wz = -cos_y * fwd_in + sin_y * right_in;

        if let Some(vid) = self.world.active_vehicle {
            let max_p = self.renderer.preset.max_particles();
            let mut spawned_missile = None;
            let mut exhaust_pos = None;
            if let Some(v) = self.world.vehicles.iter_mut().find(|v| v.id == vid) {
                let target_roll = (-mx * 0.45).clamp(-0.6, 0.6);
                v.roll += (target_roll - v.roll) * dt * 6.0;
                v.yaw = self.world.player_yaw;
                v.pitch = self.world.player_pitch;
                let speed = match v.kind {
                    VehicleKind::FighterJet | VehicleKind::BananaJet => 38.0,
                    VehicleKind::Helicopter => 22.0,
                    VehicleKind::Hovercraft => 17.0,
                    VehicleKind::Motorboat => 15.0,
                    VehicleKind::Sailboat => 10.0,
                    VehicleKind::Raft => 7.5,
                };
                let thrust = (-mz + self.input.throttle).clamp(-0.5, 1.6);
                v.pos[0] += v.yaw.sin() * thrust * speed * dt;
                v.pos[2] -= v.yaw.cos() * thrust * speed * dt;
                match v.kind {
                    VehicleKind::FighterJet | VehicleKind::BananaJet | VehicleKind::Helicopter => {
                        let lift = if self.input.keys[32] || self.input.jump_pressed {
                            8.0 * dt
                        } else {
                            v.pitch * thrust * speed * 0.65 * dt
                        };
                        v.pos[1] = (v.pos[1] + lift).clamp(2.2, 85.0);
                        if thrust > 0.3 {
                            exhaust_pos = Some([
                                v.pos[0] - v.yaw.sin() * 2.2,
                                v.pos[1],
                                v.pos[2] + v.yaw.cos() * 2.2,
                            ]);
                        }
                    }
                    _ => {
                        v.pos[1] = 0.12;
                    }
                }
                self.world.player_pos = [v.pos[0], v.pos[1] + 1.5, v.pos[2]];

                if self.input.attack_pressed
                    && matches!(v.kind, VehicleKind::FighterJet | VehicleKind::BananaJet | VehicleKind::Helicopter)
                {
                    let col = if v.kind == VehicleKind::BananaJet {
                        [1.0, 0.88, 0.15]
                    } else {
                        [1.0, 0.42, 0.1]
                    };
                    spawned_missile = Some(Projectile {
                        pos: [v.pos[0] + v.yaw.sin() * 2.2, v.pos[1] - 0.1, v.pos[2] - v.yaw.cos() * 2.2],
                        vel: [
                            v.yaw.sin() * 68.0,
                            v.pitch * 42.0,
                            -v.yaw.cos() * 68.0,
                        ],
                        damage: 110.0,
                        from_player: true,
                        explosive: true,
                        life: 3.2,
                        col,
                    });
                }
            }
            if let Some(ep) = exhaust_pos {
                self.world.spawn_particles(ep, [1.0, 0.6, 0.15], 1, 1.8, max_p);
            }
            if let Some(m) = spawned_missile {
                self.world.projectiles.push(m);
                self.world.play_sfx("explosion");
            }
        } else {
            let max_p = self.renderer.preset.max_particles();
            let wants_glide = !self.on_ground && self.vy < -0.6 && (self.input.keys[32] || self.input.jump_held);
            self.input.gliding = wants_glide;
            let spd_mult = self.world.speed_mult();
            let spd = if wants_glide {
                19.5 * spd_mult.min(1.4)
            } else if self.input.keys[16] {
                13.5 * spd_mult
            } else {
                8.6 * spd_mult
            };
            let prev_y = self.world.player_pos[1];
            self.world.player_pos[0] = (self.world.player_pos[0] + wx * spd * dt).clamp(-360.0, 360.0);
            self.world.player_pos[2] = (self.world.player_pos[2] + wz * spd * dt).clamp(-360.0, 360.0);

            let mut p = self.world.player_pos;
            let ground = self.world.resolve_player_collisions(&mut p, prev_y);
            self.world.player_pos = p;

            if self.world.check_jump_pad_launch() && self.vy <= 2.0 {
                self.vy = 26.5;
                self.on_ground = false;
                self.world.play_sfx("launch");
                self.world.spawn_particles(self.world.player_pos, [0.16, 0.96, 1.0], 14, 7.5, max_p);
                self.world.push_toast("🚀 BOUNCE LAUNCH! Hold JUMP to Paraglide!");
            } else if (self.input.jump_pressed || self.input.keys[32]) && self.on_ground {
                self.vy = 8.4 + (self.world.spd_upgrade as f32) * 0.4;
                self.on_ground = false;
                self.world.play_sfx("jump");
            }
            if wants_glide {
                self.vy = (self.vy - 4.5 * dt).max(-3.2); // Smooth Tropical Paraglider descent!
            } else {
                self.vy -= 19.0 * dt;
            }
            self.world.player_pos[1] += self.vy * dt;
            if self.world.player_pos[1] <= ground {
                self.world.player_pos[1] = ground;
                self.vy = 0.0;
                self.on_ground = true;
                self.input.gliding = false;
            }
        }

        if self.input.attack_pressed {
            if self.input.build_mode {
                self.handle_interact(); // Way simpler building: ATK/Click places immediately!
            } else {
                self.handle_attack();
            }
        }
        if self.input.interact_pressed {
            self.handle_interact();
        }
        self.input.jump_pressed = false;
        self.input.attack_pressed = false;
        self.input.interact_pressed = false;
    }

    fn equipped_weapon_damage(&self) -> (f32, Option<String>) {
        if let Some(id) = self.world.equipped_weapon {
            if let Some(def) = self.registry.items.get(id as usize) {
                return (def.damage.max(22.0), Some(def.key.clone()));
            }
        }
        (22.0, None)
    }

    fn handle_attack(&mut self) {
        if self.world.active_vehicle.is_some() || self.world.player_dead {
            return;
        }
        self.swing_timer = 1.0;
        let max_p = self.renderer.preset.max_particles();
        let (mut dmg, wep_key) = self.equipped_weapon_damage();
        dmg *= self.world.level_damage_mult();
        let stealthed = self.world.is_player_stealthed();
        if stealthed {
            dmg *= 2.5;
        }

        // Special ranged weapons & launchers fire real projectiles
        let key_str = wep_key.as_deref().unwrap_or("");
        let is_ranged = key_str.contains("bow")
            || key_str.contains("flintlock")
            || key_str.contains("rifle")
            || key_str.contains("launcher")
            || key_str.contains("cannon")
            || key_str.contains("staff")
            || key_str.contains("minigun");

        if is_ranged {
            let yaw = self.world.player_yaw;
            let pitch = self.world.player_pitch;
            let dir = [
                yaw.sin() * pitch.cos(),
                pitch.sin(),
                -yaw.cos() * pitch.cos(),
            ];
            let explosive = key_str.contains("launcher") || key_str.contains("cannon");
            let spd = if key_str.contains("rifle") || key_str.contains("minigun") {
                64.0
            } else {
                42.0
            };
            let col = if key_str.contains("banana") {
                [1.0, 0.9, 0.15]
            } else if key_str.contains("tiki") {
                [0.8, 0.3, 1.0]
            } else if key_str.contains("coconut") {
                [0.58, 0.38, 0.18]
            } else {
                [1.0, 0.72, 0.22]
            };
            self.world.projectiles.push(Projectile {
                pos: [
                    self.world.player_pos[0] + dir[0] * 1.1,
                    self.world.player_pos[1] - 0.15 + dir[1] * 0.6,
                    self.world.player_pos[2] + dir[2] * 1.1,
                ],
                vel: [dir[0] * spd, dir[1] * spd, dir[2] * spd],
                damage: dmg,
                from_player: true,
                explosive,
                life: 2.8,
                col,
            });
            self.world.play_sfx(if explosive { "explosion" } else { "shoot" });
            if stealthed {
                self.world.push_toast("🎯 2.5× STEALTH SHOT!");
            }
            return;
        }

        let px = self.world.player_pos[0];
        let pz = self.world.player_pos[2];

        // Melee entity hit (with knockback, hit-flash & hitmarker!)
        let mut killed = None;
        let mut hit_pos = None;
        for (i, e) in self.world.entities.iter_mut().enumerate() {
            let dx = e.pos[0] - px;
            let dz = e.pos[2] - pz;
            let d2 = dx * dx + dz * dz;
            if d2 < 24.0 {
                e.hp -= dmg;
                e.hostile = true;
                e.hurt_timer = 0.18;
                let dist = d2.sqrt().max(0.1);
                e.pos[0] += (dx / dist) * 0.85;
                e.pos[2] += (dz / dist) * 0.85;
                hit_pos = Some(e.pos);
                self.hitmarker_timer = 0.22;
                if e.hp <= 0.0 {
                    killed = Some(i);
                }
                break;
            }
        }
        if let Some(hp) = hit_pos {
            self.world.play_sfx("hit");
            self.world.screen_shake = self.world.screen_shake.max(0.08);
            self.world.spawn_particles(hp, [0.95, 0.3, 0.25], 6, 3.8, max_p);
            if stealthed {
                self.world.push_toast("🎯 2.5× STEALTH CRIT!");
            }
        }
        if let Some(i) = killed {
            let e = self.world.entities.remove(i);
            self.world.grant_entity_loot(e.kind, &self.registry);
            self.world.push_toast(format!("Defeated {:?}!", e.kind));
            return;
        }

        // Gather resource
        let mut depleted = None;
        let mut res_hit = None;
        let mut shrine_awakened = false;
        let mut spawn_burst: Option<([f32; 3], [f32; 3])> = None;
        for (i, r) in self.world.resources.iter_mut().enumerate() {
            let d2 = (r.pos[0] - px).powi(2) + (r.pos[2] - pz).powi(2);
            if d2 < 16.0 {
                res_hit = Some((r.kind, r.pos));
                if r.kind == ResourceKind::Shrine {
                    if !r.activated {
                        r.activated = true;
                        self.world.shrines_activated += 1;
                        self.world.smoke_signal_active = true;
                        self.world.islander_alert = (self.world.islander_alert + 0.35).min(1.0);
                        shrine_awakened = true;
                    }
                    let id = self.registry.id_of("relic_shard");
                    *self.world.inventory.entry(id).or_insert(0) += 2;
                    break;
                }
                r.hp -= 22.0;
                let (key, col) = match r.kind {
                    ResourceKind::Tree => ("wood", [0.55, 0.36, 0.18]),
                    ResourceKind::Rock => ("stone", [0.55, 0.56, 0.58]),
                    ResourceKind::IronNode => ("iron_ore", [0.72, 0.5, 0.42]),
                    ResourceKind::CopperNode => ("copper_ore", [0.85, 0.52, 0.25]),
                    ResourceKind::ScrapPile => ("scrap", [0.48, 0.55, 0.6]),
                    ResourceKind::BerryBush => ("fresh_sunberry", [0.95, 0.72, 0.2]),
                    ResourceKind::Shrine => ("relic_shard", [0.75, 0.3, 0.95]),
                };
                let id = self.registry.id_of(key);
                *self.world.inventory.entry(id).or_insert(0) += 2;
                if r.kind == ResourceKind::Tree {
                    let fid = self.registry.id_of("fiber");
                    *self.world.inventory.entry(fid).or_insert(0) += 1;
                }
                if r.kind == ResourceKind::Rock {
                    let sid = self.registry.id_of("sand");
                    *self.world.inventory.entry(sid).or_insert(0) += 1;
                }
                spawn_burst = Some((r.pos, col));
                if r.hp <= 0.0 {
                    depleted = Some(i);
                }
                break;
            }
        }
        if shrine_awakened {
            self.world.grant_xp(120);
            self.world.gold += 90;
            self.world.advance_quest(6, 1, &self.registry);
            self.world.play_sfx("quest");
            self.world.push_toast("🗿 Shrine awakened! +120 XP, +90g & Islanders alerted!");
            self.world.spawn_canoe_raid();
        }
        if let Some((rk, _)) = res_hit {
            if rk != ResourceKind::Shrine {
                self.world.grant_xp(12);
                self.world.play_sfx(if rk == ResourceKind::Tree || rk == ResourceKind::BerryBush { "chop" } else { "mine" });
                if rk == ResourceKind::Tree {
                    self.world.advance_quest(0, 2, &self.registry);
                }
            }
        }
        if let Some((bpos, bcol)) = spawn_burst {
            self.world.spawn_particles(bpos, bcol, 5, 3.0, max_p);
        }
        if res_hit.is_none() {
            // Maybe trying to cast/reel fishing line near water
            let look_x = px + self.world.player_yaw.sin() * 8.0;
            let look_z = pz - self.world.player_yaw.cos() * 8.0;
            if self.world.terrain_height(look_x, look_z) <= 0.4 || self.world.fishing_state != FishingState::Idle {
                self.world.fishing_action(&self.registry, max_p);
            }
        }
        if let Some(i) = depleted {
            self.world.resources.remove(i);
        }
    }

    fn compute_build_placement(&self) -> ([f32; 3], f32, bool) {
        let is_dock = self.input.selected_build_key.contains("dock") || self.input.selected_build_key.contains("pier");
        let dist = if is_dock { 5.8 } else { 4.8 };
        let bx = self.world.player_pos[0] + self.world.player_yaw.sin() * dist;
        let bz = self.world.player_pos[2] - self.world.player_yaw.cos() * dist;
        let mut yaw = if self.input.build_snap {
            ((self.world.player_yaw + self.input.build_rot_offset) / std::f32::consts::FRAC_PI_4).round()
                * std::f32::consts::FRAC_PI_4
        } else {
            self.world.player_yaw + self.input.build_rot_offset
        };
        let mut gx = if self.input.build_snap { (bx / 2.0).round() * 2.0 } else { bx };
        let mut gz = if self.input.build_snap { (bz / 2.0).round() * 2.0 } else { bz };
        let th = self.world.terrain_height(gx, gz);
        let mut gy = if is_dock { -0.05 } else { th.max(-0.2) };

        // Smart Piece-to-Piece Edge & Stack Snapping!
        if self.input.build_snap {
            let mut best_d2 = if is_dock { 42.0 } else { 18.0 };
            for b in &self.world.buildings {
                let d2 = (b.pos[0] - bx).powi(2) + (b.pos[2] - bz).powi(2);
                if d2 < best_d2 {
                    let b_is_dock = b.item_key.contains("pier") || b.item_key.contains("dock");
                    if is_dock && b_is_dock {
                        // Snap pier cleanly end-to-end!
                        let dx = bx - b.pos[0];
                        let dz = bz - b.pos[2];
                        let (sy, cy) = (-b.yaw).sin_cos();
                        let lz = -dx * sy + dz * cy;
                        let dir = if lz >= 0.0 { 5.6 } else { -5.6 };
                        let (ws, wc) = b.yaw.sin_cos();
                        gx = b.pos[0] + dir * ws;
                        gz = b.pos[2] + dir * wc;
                        gy = b.pos[1];
                        yaw = b.yaw;
                        best_d2 = d2;
                    } else if !is_dock && !b_is_dock && !b.is_campfire {
                        // Stack upward if looking up, else snap edge-to-edge!
                        if self.world.player_pitch > 0.28 {
                            gx = b.pos[0];
                            gz = b.pos[2];
                            gy = b.pos[1] + 1.68;
                            yaw = b.yaw;
                        } else {
                            let dx = bx - b.pos[0];
                            let dz = bz - b.pos[2];
                            if dx.abs() > dz.abs() {
                                gx = b.pos[0] + if dx >= 0.0 { 2.3 } else { -2.3 };
                                gz = b.pos[2];
                            } else {
                                gx = b.pos[0];
                                gz = b.pos[2] + if dz >= 0.0 { 2.3 } else { -2.3 };
                            }
                            gy = b.pos[1];
                            yaw = b.yaw;
                        }
                        best_d2 = d2;
                    }
                }
            }
        }

        let valid_height = is_dock || self.world.terrain_height(gx, gz) > -0.15 || gy > 0.5;
        let overlaps = self.world.buildings.iter().any(|b| {
            (b.pos[0] - gx).abs() < 1.1 && (b.pos[2] - gz).abs() < 1.1 && (b.pos[1] - gy).abs() < 1.1
        });
        ([gx, gy, gz], yaw, valid_height && !overlaps)
    }

    fn demolish_targeted_building(&mut self) {
        let max_p = self.renderer.preset.max_particles();
        let bx = self.world.player_pos[0] + self.world.player_yaw.sin() * 4.5;
        let bz = self.world.player_pos[2] - self.world.player_yaw.cos() * 4.5;
        let mut target_idx = None;
        let mut best = 16.0;
        for (i, b) in self.world.buildings.iter().enumerate() {
            let d2 = (b.pos[0] - bx).powi(2) + (b.pos[2] - bz).powi(2);
            if d2 < best {
                best = d2;
                target_idx = Some(i);
            }
        }
        if let Some(i) = target_idx {
            let b = self.world.buildings.remove(i);
            let wid = self.registry.id_of("wood");
            *self.world.inventory.entry(wid).or_insert(0) += 4;
            self.world.play_sfx("demolish");
            self.world.spawn_particles(b.pos, [0.75, 0.52, 0.24], 12, 5.2, max_p);
            self.world.push_toast("💥 Demolished! (+4 Driftwood)");
        }
    }

    fn handle_interact(&mut self) {
        let max_p = self.renderer.preset.max_particles();
        if self.input.build_mode {
            let (pos, yaw, valid) = self.compute_build_placement();
            if !valid {
                self.world.push_toast("Cannot build there!");
                return;
            }
            let key = self.input.selected_build_key.clone();
            let id = (self.world.buildings.len() as u32) + 1;
            let is_blind = key.contains("deer_blind");
            let is_turret = key.contains("turret");
            let is_radar = key.contains("radar");
            let is_campfire = key.contains("campfire");
            self.world.buildings.push(PlacedBuilding {
                id,
                item_key: key.clone(),
                pos,
                yaw,
                hp: 200.0,
                is_deer_blind: is_blind,
                is_turret,
                is_radar,
                is_campfire,
                turret_cd: 0.0,
            });
            if self.world.buildings.len() >= 10 && self.world.islander_alert < 0.2 {
                self.world.islander_alert = 0.25;
                self.world.push_toast("⚠️ Base grew! Smoke spotted by Islanders!");
            }
            self.world.grant_xp(25);
            self.world.play_sfx("build");
            self.world.advance_quest(2, 1, &self.registry);
            self.world.spawn_particles(pos, [0.9, 0.85, 0.45], 6, 2.8, max_p);
            if is_blind {
                self.world.push_toast("🦌 Deer Blind built! Climb ladder for Stealth!");
            } else if is_turret {
                self.world.push_toast("🤖 Auto-Turret online!");
            } else if is_radar {
                self.world.push_toast("📡 Radar Tower online! Minimap active!");
            } else if key.contains("jump_pad") {
                self.world.push_toast("🚀 Bounce Pad placed! Step on it to launch!");
            } else if key.contains("tiki_disco") {
                self.world.push_toast("🪩 Tiki Disco online! Permanent CRAB RAVE!");
            } else if key.contains("cannon") {
                self.world.push_toast("💣 Coconut Mortar ready! Exit build & press E to fire!");
            }
            return;
        }

        // Open nearby Hidden Pirate Treasure Chest!
        let px = self.world.player_pos[0];
        let pz = self.world.player_pos[2];
        if let Some(chest) = self.world.chests.iter_mut().find(|ch| {
            !ch.opened && (ch.pos[0] - px).powi(2) + (ch.pos[2] - pz).powi(2) < 16.0
        }) {
            chest.opened = true;
            let cpos = chest.pos;
            self.world.gold += 120;
            for (k, c) in [("titanium", 5), ("fuel", 5), ("relic_shard", 3), ("electronics", 4)] {
                let id = self.registry.id_of(k);
                *self.world.inventory.entry(id).or_insert(0) += c;
            }
            self.world.grant_xp(100);
            self.world.advance_quest(3, 1, &self.registry);
            self.world.play_sfx("quest");
            self.world.spawn_particles(cpos, [1.0, 0.86, 0.18], 20, 7.5, max_p);
            self.world.push_toast("🏴‍☠️ PIRATE CHEST! +120 Gold, +100 XP & Rare Tech!");
            return;
        }

        // Open nearby Golden Supply Drop Crate!
        if let Some(idx) = self.world.supply_drops.iter().position(|sd| {
            sd.landed && (sd.pos[0] - px).powi(2) + (sd.pos[2] - pz).powi(2) < 16.0
        }) {
            let sd = self.world.supply_drops.remove(idx);
            self.world.gold += 100;
            for (k, c) in [("titanium", 6), ("fuel", 6), ("electronics", 6), ("relic_shard", 3), ("special_banana_launcher", 1)] {
                let id = self.registry.id_of(k);
                *self.world.inventory.entry(id).or_insert(0) += c;
            }
            self.world.equipped_weapon = Some(self.registry.id_of("special_banana_launcher"));
            self.world.grant_xp(80);
            self.world.advance_quest(4, 1, &self.registry);
            self.world.play_sfx("quest");
            self.world.spawn_particles(sd.pos, [1.0, 0.86, 0.20], 18, 7.5, max_p);
            self.world.push_toast("🎁 SUPPLY DROP! +100g + Tactical Banana Launcher!");
            return;
        }

        // Fire nearby Pirate Coconut Mortar!
        if let Some(cannon) = self.world.buildings.iter().find(|b| {
            b.item_key.contains("cannon") && (b.pos[0] - px).powi(2) + (b.pos[2] - pz).powi(2) < 16.0
        }).cloned() {
            for spread in [-0.14f32, 0.0, 0.14] {
                let yaw = self.world.player_yaw + spread;
                self.world.projectiles.push(Projectile {
                    pos: [cannon.pos[0], cannon.pos[1] + 1.5, cannon.pos[2]],
                    vel: [yaw.sin() * 52.0, 14.0, -yaw.cos() * 52.0],
                    damage: 145.0,
                    from_player: true,
                    explosive: true,
                    life: 3.5,
                    col: [1.0, 0.62, 0.12],
                });
            }
            self.world.play_sfx("explosion");
            self.world.screen_shake = self.world.screen_shake.max(0.24);
            self.world.spawn_particles([cannon.pos[0], cannon.pos[1] + 1.4, cannon.pos[2]], [1.0, 0.55, 0.12], 14, 6.0, max_p);
            self.world.push_toast("💣 BOOM! Triple Coconut Mortar Barrage!");
            return;
        }

        // Toggle fishing reel if line is out
        if self.world.fishing_state != FishingState::Idle {
            self.world.fishing_action(&self.registry, max_p);
            return;
        }

        // Toggle vehicle if nearby
        if self.world.active_vehicle.is_some() {
            self.world.active_vehicle = None;
            self.world.push_toast("Exited vehicle");
            return;
        } else {
            let px = self.world.player_pos[0];
            let pz = self.world.player_pos[2];
            if let Some(v) = self.world.vehicles.iter().find(|v| {
                (v.pos[0] - px).powi(2) + (v.pos[2] - pz).powi(2) < 20.0
            }) {
                self.world.active_vehicle = Some(v.id);
                self.world.push_toast(format!("Piloting {:?}!", v.kind));
                return;
            }
        }

        // Otherwise try fishing if looking toward shoreline
        let look_x = self.world.player_pos[0] + self.world.player_yaw.sin() * 8.0;
        let look_z = self.world.player_pos[2] - self.world.player_yaw.cos() * 8.0;
        if self.world.terrain_height(look_x, look_z) <= 0.55 {
            self.world.fishing_action(&self.registry, max_p);
        }
    }

    fn compute_camera(&self, time_sec: f32) -> ([f32; 3], [f32; 3]) {
        let mut p = self.world.player_pos;
        if self.world.screen_shake > 0.005 {
            let amp = self.world.screen_shake * 0.42;
            p[0] += (time_sec * 47.0).sin() * amp;
            p[1] += (time_sec * 61.0).cos() * amp;
            p[2] += (time_sec * 53.0).sin() * amp;
        }
        let yaw = self.world.player_yaw;
        let pitch = self.world.player_pitch;
        if self.world.active_vehicle.is_some() {
            // Pull camera slightly behind vehicle for cinematic piloting
            let eye = [
                p[0] - yaw.sin() * 9.0,
                p[1] + 3.4 - pitch * 2.5,
                p[2] + yaw.cos() * 9.0,
            ];
            let target = [
                p[0] + yaw.sin() * 14.0,
                p[1] + pitch * 12.0,
                p[2] - yaw.cos() * 14.0,
            ];
            return (eye, target);
        }
        let target = [
            p[0] + yaw.sin() * pitch.cos() * 10.0,
            p[1] + pitch.sin() * 10.0,
            p[2] - yaw.cos() * pitch.cos() * 10.0,
        ];
        (p, target)
    }

    fn render_cutscene(&mut self, time_sec: f32) {
        let ct = self.cutscene_time;
        let storm_flash = if (ct > 3.8 && ct < 4.25) || (ct > 5.4 && ct < 5.65) {
            0.78
        } else {
            0.0
        };
        let aspect = self.renderer.fbo_w as f32 / self.renderer.fbo_h.max(1) as f32;
        let proj = perspective(70.0_f32.to_radians(), aspect, 0.2, 340.0);

        let (cam, target, sky_top, sky_hor) = if ct < 8.0 {
            let cam = [(ct * 0.55).sin() * 14.0, 5.2 + (ct * 1.4).sin() * 0.6, 248.0 - ct * 3.0];
            let target = [0.0, 1.8, 224.0 - ct * 2.2];
            (cam, target, [0.06, 0.08, 0.14], [0.16, 0.22, 0.30])
        } else {
            let u = (ct - 8.0) / 4.0;
            let cam = [6.0 * (1.0 - u), 2.8 + (1.0 - u) * 2.0, 206.0 - u * 26.0];
            let target = [0.0, 2.4, 168.0];
            (
                cam,
                target,
                [0.18 * (1.0 - u) + 0.25 * u, 0.28 * (1.0 - u) + 0.56 * u, 0.42 * (1.0 - u) + 0.88 * u],
                [0.65 * (1.0 - u) + 0.58 * u, 0.45 * (1.0 - u) + 0.78 * u, 0.38 * (1.0 - u) + 0.94 * u],
            )
        };
        let view = look_at(cam, target, [0.0, 1.0, 0.0]);
        let mvp = mul_mat4(&proj, &view);
        let light_vp = ortho_mvp([25.0, 45.0, 200.0], [0.0, 0.0, 180.0]);

        self.renderer.begin_frame(
            cam,
            sky_top,
            sky_hor,
            &mvp,
            &light_vp,
            time_sec,
            [0.4, 0.75, 0.35],
            if ct < 8.0 { -0.2 } else { 0.35 },
            storm_flash,
        );

        // Stormy ocean
        models::draw_ocean(&mut self.renderer, cam, (ct * 3.0).sin() * 0.25);
        self.renderer.flush_batch(1, 0);

        // Smooth island terrain in distance
        models::draw_terrain(&mut self.renderer, &self.world, cam, 4);

        // Detailed Galleon splitting in half at ct == 4.0s!
        let ship_z = 224.0 - (ct.min(8.0)) * 2.2;
        models::draw_galleon(&mut self.renderer, ct, ship_z, storm_flash);

        // First-person held tool/weapon viewmodel (swings on attack!)
        if self.mode == GameMode::Playing && self.world.active_vehicle.is_none() && !self.world.player_dead && !self.input.build_mode {
            let wkey = self
                .world
                .equipped_weapon
                .and_then(|id| self.registry.items.get(id as usize))
                .map(|d| d.key.as_str())
                .unwrap_or("crude_wood_axe");
            models::draw_first_person_weapon(
                &mut self.renderer,
                cam,
                self.world.player_yaw,
                self.world.player_pitch,
                self.swing_timer,
                wkey,
            );
        }

        self.renderer.flush_batch(0, 0);
        self.renderer.end_frame(self.canvas_w as i32, self.canvas_h as i32, 0.0, 0.0, time_sec);
    }

    fn render_scene(&mut self, cam: [f32; 3], target: [f32; 3], time_sec: f32, _unused: bool) {
        let aspect = self.renderer.fbo_w as f32 / self.renderer.fbo_h.max(1) as f32;
        let proj = perspective(70.0_f32.to_radians(), aspect, 0.2, 340.0);
        let view = look_at(cam, target, [0.0, 1.0, 0.0]);
        let mvp = mul_mat4(&proj, &view);

        let day_phase = (self.world.time_of_day * std::f32::consts::TAU).sin();
        let sun_ang = self.world.time_of_day * std::f32::consts::TAU;
        let sun_dir = norm([sun_ang.cos() * 0.6, sun_ang.sin().abs().max(0.25), 0.35]);
        let light_pos = [sun_dir[0] * 48.0, sun_dir[1] * 48.0, sun_dir[2] * 48.0];
        let light_vp = ortho_mvp(light_pos, [self.world.player_pos[0], 0.0, self.world.player_pos[2]]);

        let (sky_top, sky_hor) = match self.world.weather {
            Weather::BloodMoon => ([0.14, 0.03, 0.06], [0.36, 0.09, 0.12]),
            Weather::TropicalStorm => ([0.10, 0.14, 0.22], [0.24, 0.30, 0.38]),
            Weather::Clear => {
                if day_phase > 0.15 {
                    ([0.14, 0.42, 0.82], [0.46, 0.74, 0.94])
                } else if day_phase > -0.15 {
                    ([0.22, 0.18, 0.46], [0.92, 0.52, 0.28])
                } else {
                    ([0.02, 0.04, 0.10], [0.07, 0.11, 0.22])
                }
            }
        };

        // Optional 1024x1024 Soft PCF Shadow Map Pass (CrispRetro / Overdrive — culled to 62u around player!)
        self.renderer.begin_shadow_pass(&light_vp);
        if self.renderer.shadow_ready {
            let px = self.world.player_pos[0];
            let pz = self.world.player_pos[2];
            for r in &self.world.resources {
                if (r.pos[0] - px).powi(2) + (r.pos[2] - pz).powi(2) > 62.0 * 62.0 {
                    continue;
                }
                if r.kind == ResourceKind::Tree {
                    self.renderer.push_shadow_box([r.pos[0], r.pos[1] + 2.5, r.pos[2]], [1.4, 2.5, 1.4]);
                } else {
                    self.renderer.push_shadow_box([r.pos[0], r.pos[1] + 0.6, r.pos[2]], [0.85, 0.75, 0.85]);
                }
            }
            for b in &self.world.buildings {
                if b.is_campfire || (b.pos[0] - px).powi(2) + (b.pos[2] - pz).powi(2) > 62.0 * 62.0 {
                    continue;
                }
                self.renderer.push_shadow_box(b.pos, [1.15, if b.is_deer_blind { 2.8 } else { 0.9 }, 1.15]);
            }
            for e in &self.world.entities {
                if (e.pos[0] - px).powi(2) + (e.pos[2] - pz).powi(2) > 55.0 * 55.0 {
                    continue;
                }
                self.renderer.push_shadow_box([e.pos[0], e.pos[1] + 0.6, e.pos[2]], [0.6, 0.6, 0.6]);
            }
            self.renderer.flush_shadow_batch();
        }

        self.renderer.begin_frame(
            cam,
            sky_top,
            sky_hor,
            &mvp,
            &light_vp,
            time_sec,
            sun_dir,
            day_phase,
            self.world.lightning_flash,
        );

        // Subdivided reflective PBR ocean (camera-centered across 10x island!)
        models::draw_ocean(&mut self.renderer, cam, 0.0);
        self.renderer.flush_batch(1, 0);

        // 10x Camera-centered multi-biome island terrain (Oasis, Volcano, Canyon, Plateaus, Atolls)
        let t_step = self.renderer.preset.terrain_step();
        models::draw_terrain(&mut self.renderer, &self.world, cam, t_step);

        // Iconic Beached Shipwreck Galleon offshore (real CC0 GLB mesh!) + World Landmarks
        models::draw_beached_galleon(&mut self.renderer, &self.meshes);
        models::draw_world_landmarks(&mut self.renderer, &self.world, time_sec);

        // Hidden Pirate Treasure Chests
        for ch in &self.world.chests {
            if self.renderer.in_range(ch.pos) {
                models::draw_treasure_chest(&mut self.renderer, ch, time_sec);
            }
        }

        // Organic Nature & Ancient Shrines (smart LOD cull so 1,400+ objects stay 60 FPS on iPad 9!)
        let dense = self.renderer.preset.dense_foliage();
        let prop_cull_r2 = match self.renderer.preset {
            GraphicsPreset::Potato => 58.0 * 58.0,
            GraphicsPreset::Balanced => 85.0 * 85.0,
            GraphicsPreset::CrispRetro => 115.0 * 115.0,
            GraphicsPreset::Overdrive => 145.0 * 145.0,
        };
        for r in &self.world.resources {
            let d2 = (r.pos[0] - cam[0]).powi(2) + (r.pos[2] - cam[2]).powi(2);
            if r.kind != ResourceKind::Shrine && d2 > prop_cull_r2 {
                continue;
            }
            if !self.renderer.in_range(r.pos) {
                continue;
            }
            models::draw_resource_node(&mut self.renderer, &self.meshes, r, time_sec, dense && d2 < 65.0 * 65.0);
        }

        // Studio Buildings (Campfires, Deer Blinds, Turrets, Radar, Bunkers)
        for b in &self.world.buildings {
            if !self.renderer.in_range(b.pos) {
                continue;
            }
            models::draw_building(&mut self.renderer, &self.meshes, b, time_sec);
        }

        // Live 3D Articulated Castaways around campfire on the southern oasis beach in Lobby mode
        if self.mode == GameMode::Lobby {
            let castaways: [([f32; 3], [f32; 3], f32, u8); 3] = [
                ([-0.4, self.world.terrain_height(-0.4, 171.2), 171.2], [0.92, 0.28, 0.24], 0.55, 2),
                ([4.4, self.world.terrain_height(4.4, 171.6), 171.6], [0.98, 0.52, 0.14], -0.75, 1),
                ([2.4, self.world.terrain_height(2.4, 175.2), 175.2], [0.22, 0.68, 0.94], 3.05, 3),
            ];
            for (pos, col, yaw, em) in castaways {
                models::draw_humanoid(&mut self.renderer, pos, yaw, col, em, time_sec);
            }
        }

        // Remote co-op peer players
        for (_name, peer) in &self.peers {
            models::draw_humanoid(
                &mut self.renderer,
                [peer.pos[0], peer.pos[1] - 1.65, peer.pos[2]],
                peer.yaw,
                [0.18, 0.86, 0.62],
                peer.emote,
                time_sec,
            );
        }

        // Islander Canoes
        for c in &self.world.canoes {
            models::draw_canoe(&mut self.renderer, &self.meshes, c);
        }

        // Detailed Vehicles (Fighter Jet, Banana Jet, Helicopter, Boats)
        for v in &self.world.vehicles {
            models::draw_vehicle(&mut self.renderer, v, time_sec);
        }

        // Articulated Animated Wildlife & Islanders
        for e in &self.world.entities {
            if !self.renderer.in_range(e.pos) {
                continue;
            }
            models::draw_entity(&mut self.renderer, &self.meshes, e, time_sec);
        }

        // Fishing bobber (glossy red/white float)
        if let Some(b) = self.world.fishing_bobber {
            let dip = if self.world.fishing_state == FishingState::Biting {
                -0.25 + (time_sec * 18.0).sin() * 0.18
            } else {
                (time_sec * 3.0).sin() * 0.06
            };
            self.renderer.push_ellipsoid([b[0], b[1] + dip, b[2]], [0.16, 0.20, 0.16], 0.0, 0.0, 0.0, 6, 4, [0.98, 0.20, 0.20], 15, 7.0, 1.0, 0.8);
            self.renderer.push_ellipsoid([b[0], b[1] + dip - 0.10, b[2]], [0.15, 0.10, 0.15], 0.0, 0.0, 0.0, 6, 4, [0.98, 0.98, 0.98], 15, 3.0, 1.0, 0.2);
        }

        // Golden Supply Drop Crates
        for sd in &self.world.supply_drops {
            models::draw_supply_drop(&mut self.renderer, sd, time_sec);
        }

        // Glowing HDR Projectiles & Missiles
        for p in &self.world.projectiles {
            self.renderer.push_ellipsoid(p.pos, [0.18, 0.18, 0.38], 0.0, 0.0, 0.0, 6, 4, p.col, 10, 7.0, 1.0, 2.4);
        }

        // First-person Paraglider palm-leaf canopy when gliding!
        if self.mode == GameMode::Playing && self.input.gliding && self.world.active_vehicle.is_none() && !self.world.player_dead {
            models::draw_paraglider_canopy(&mut self.renderer, cam, self.world.player_yaw, self.world.player_pitch);
        }

        // First-person held tool/weapon viewmodel (swings on attack!)
        if self.mode == GameMode::Playing && self.world.active_vehicle.is_none() && !self.world.player_dead && !self.input.build_mode {
            let wkey = self
                .world
                .equipped_weapon
                .and_then(|id| self.registry.items.get(id as usize))
                .map(|d| d.key.as_str())
                .unwrap_or("crude_wood_axe");
            models::draw_first_person_weapon(
                &mut self.renderer,
                cam,
                self.world.player_yaw,
                self.world.player_pitch,
                self.swing_timer,
                wkey,
            );
        }

        self.renderer.flush_batch(0, 0);

        // Unlit glowing particles (small crisp embers/splashes)
        for (pos, _vel, col, _life) in &self.world.particles {
            self.renderer.push_box_mat(*pos, [0.06, 0.06, 0.06], *col, 15, 7.0, 1.0, 1.4);
        }
        self.renderer.flush_batch(0, 1);

        // Build mode green/red hologram preview (with smart edge/stack snapping & rotation!)
        if self.mode == GameMode::Playing && self.input.build_mode {
            let (pos, yaw, valid) = self.compute_build_placement();
            let half = if self.input.selected_build_key.contains("deer_blind") {
                [1.48, 2.2, 1.48]
            } else if self.input.selected_build_key.contains("pier") || self.input.selected_build_key.contains("dock") {
                [1.65, 0.25, 2.85]
            } else if self.input.selected_build_key.contains("jump_pad") {
                [1.35, 0.22, 1.35]
            } else {
                [1.15, 0.85, 1.15]
            };
            let hpos = if self.input.selected_build_key.contains("pier") || self.input.selected_build_key.contains("dock") {
                [pos[0], pos[1] + 0.5, pos[2]]
            } else {
                [pos[0], pos[1] + half[1], pos[2]]
            };
            self.renderer.push_hologram_box(hpos, half, yaw, valid);
            self.renderer.flush_batch(0, 2);
        }

        let underwater = if cam[1] < -0.25 { 1.0 } else { 0.0 };
        self.renderer.end_frame(
            self.canvas_w as i32,
            self.canvas_h as i32,
            underwater,
            self.world.damage_flash,
            time_sec,
        );
    }

    fn emit_hud(&mut self) {
        let pinned = self
            .world
            .pinned_recipe
            .and_then(|rid| self.registry.recipe_view_by_id(rid, &self.world.inventory));
        let toasts = self.world.drain_toasts();
        let has_radar = self.world.has_radar_tower();
        let blips = self.world.radar_blips(); // Always-on Island Minimap!
        let (wep_name, wep_key) = self
            .world
            .equipped_weapon
            .and_then(|id| self.registry.items.get(id as usize))
            .map(|d| (Some(d.name.clone()), d.key.clone()))
            .unwrap_or((None, "crude_wood_axe".into()));
        let veh_kind = self
            .world
            .active_vehicle
            .and_then(|vid| self.world.vehicles.iter().find(|v| v.id == vid))
            .map(|v| format!("{:?}", v.kind));

        // Find nearest active World Boss for Top Boss Health Bar!
        let px = self.world.player_pos[0];
        let pz = self.world.player_pos[2];
        let boss = self
            .world
            .entities
            .iter()
            .filter(|e| matches!(e.kind, EntityKind::MegaCrabzilla | EntityKind::VolcanoTitan | EntityKind::IslanderWarlord))
            .min_by(|a, b| {
                let da = (a.pos[0] - px).powi(2) + (a.pos[2] - pz).powi(2);
                let db = (b.pos[0] - px).powi(2) + (b.pos[2] - pz).powi(2);
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|b| {
                let bname = match b.kind {
                    EntityKind::MegaCrabzilla => "🦀 MEGA CRABZILLA",
                    EntityKind::VolcanoTitan => "🌋 VOLCANO TITAN",
                    EntityKind::IslanderWarlord => "👑 ISLANDER WARLORD",
                    _ => "BOSS",
                };
                serde_json::json!({ "name": bname, "hp": b.hp.round(), "max_hp": b.max_hp.round() })
            });

        let (q_title, q_prog, q_goal) = self.world.current_quest_info();
        let food_count = self.world.count_food_items(&self.registry);
        let json = serde_json::json!({
            "world_id": self.world.world_id,
            "hp": self.world.player_hp.round(),
            "max_hp": self.world.max_player_hp().round(),
            "hunger": self.world.player_hunger.round(),
            "gold": self.world.gold,
            "dmg_upgrade": self.world.dmg_upgrade,
            "spd_upgrade": self.world.spd_upgrade,
            "hp_upgrade": self.world.hp_upgrade,
            "food_count": food_count,
            "day": self.world.day,
            "weather": format!("{:?}", self.world.weather),
            "alert": (self.world.islander_alert * 100.0).round(),
            "fps": self.fps.round(),
            "stealthed": self.world.is_player_stealthed(),
            "in_vehicle": self.world.active_vehicle.is_some(),
            "vehicle_kind": veh_kind,
            "build_mode": self.input.build_mode,
            "build_snap": self.input.build_snap,
            "build_part": self.input.selected_build_key,
            "fishing": format!("{:?}", self.world.fishing_state),
            "item_count": self.registry.items.len(),
            "weapon": wep_name,
            "weapon_key": wep_key,
            "player_yaw": self.world.player_yaw,
            "pinned": pinned,
            "toasts": toasts,
            "has_radar": has_radar,
            "blips": blips,
            "boss": boss,
            "shrines": self.world.shrines_activated,
            "crab_rave": self.world.is_crab_rave_active(),
            "preset": self.renderer.preset.as_str(),
            "dead": self.world.player_dead,
            "death_cause": self.world.death_cause,
            "deaths": self.world.deaths,
            "level": self.world.level,
            "xp": self.world.xp,
            "xp_next": self.world.xp_for_next_level(),
            "kills": self.world.total_kills,
            "best_combo": self.world.best_combo,
            "quest_title": q_title,
            "quest_prog": q_prog,
            "quest_goal": q_goal,
            "hitmarker": self.hitmarker_timer > 0.0,
        });
        shiprekd_on_hud_update(&json.to_string());
    }
}

// --- JS-callable WASM API ---
#[wasm_bindgen]
pub fn api_start_game(world_id: &str, skip_cutscene: bool) {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let mut eng = rc.borrow_mut();
            if !world_id.is_empty() && eng.world.world_id != world_id {
                eng.world.world_id = world_id.to_string();
            }
            if skip_cutscene || eng.world.cutscene_seen {
                eng.world.cutscene_seen = true;
                eng.mode = GameMode::Playing;
                shiprekd_on_cutscene_end();
                eng.emit_hud();
            } else {
                eng.cutscene_time = 0.0;
                eng.mode = GameMode::Cutscene;
            }
        }
    });
}

#[wasm_bindgen]
pub fn api_set_graphics(preset: &str, jitter: bool) {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let mut eng = rc.borrow_mut();
            eng.renderer.preset = GraphicsPreset::from_str(preset);
            eng.renderer.jitter_enabled = jitter;
            let cw = eng.canvas_w;
            let ch = eng.canvas_h;
            eng.renderer.resize(cw, ch);
        }
    });
}

#[wasm_bindgen]
pub fn api_set_pipeline_flags(bloom: bool, shadows: bool, fog: bool) {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let mut eng = rc.borrow_mut();
            eng.renderer.bloom_enabled = bloom;
            eng.renderer.shadows_enabled = shadows;
            eng.renderer.fog_enabled = fog;
        }
    });
}

#[wasm_bindgen]
pub fn api_get_craftables(search: &str, category: &str) -> String {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let eng = rc.borrow();
            let views = eng.registry.build_craftable_views(
                &eng.world.inventory,
                eng.world.pinned_recipe,
                search,
                Some(category),
            );
            return serde_json::to_string(&views[..views.len().min(80)]).unwrap_or("[]".into());
        }
        "[]".into()
    })
}

#[wasm_bindgen]
pub fn api_craft_recipe(recipe_id: u32) -> bool {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let mut eng = rc.borrow_mut();
            let recipe = eng.registry.recipes.get(recipe_id as usize).cloned();
            if let Some(r) = recipe {
                for ing in &r.ingredients {
                    if *eng.world.inventory.get(&ing.item_id).unwrap_or(&0) < ing.count {
                        return false;
                    }
                }
                for ing in &r.ingredients {
                    if let Some(c) = eng.world.inventory.get_mut(&ing.item_id) {
                        *c -= ing.count;
                    }
                }
                *eng.world.inventory.entry(r.output_id).or_insert(0) += r.output_count;
                let out_def = eng.registry.items[r.output_id as usize].clone();
                eng.world.push_toast(format!("Crafted {}!", out_def.name));
                if out_def.key.starts_with("vehicle_") {
                    let kind = if out_def.key.contains("banana_jet") {
                        VehicleKind::BananaJet
                    } else if out_def.key.contains("fighter_jet") {
                        VehicleKind::FighterJet
                    } else if out_def.key.contains("helicopter") {
                        VehicleKind::Helicopter
                    } else if out_def.key.contains("hovercraft") {
                        VehicleKind::Hovercraft
                    } else if out_def.key.contains("motorboat") {
                        VehicleKind::Motorboat
                    } else if out_def.key.contains("sailboat") {
                        VehicleKind::Sailboat
                    } else {
                        VehicleKind::Raft
                    };
                    let id = (eng.world.vehicles.len() as u32) + 1;
                    let pos = [
                        eng.world.player_pos[0] + eng.world.player_yaw.sin() * 5.0,
                        if matches!(kind, VehicleKind::FighterJet | VehicleKind::BananaJet | VehicleKind::Helicopter) {
                            3.0
                        } else {
                            0.2
                        },
                        eng.world.player_pos[2] - eng.world.player_yaw.cos() * 5.0,
                    ];
                    let vyaw = eng.world.player_yaw;
                    eng.world.vehicles.push(Vehicle {
                        id,
                        kind,
                        pos,
                        vel: [0.0; 3],
                        yaw: vyaw,
                        pitch: 0.0,
                        roll: 0.0,
                        hp: 350.0,
                    });
                    eng.world.push_toast(format!("🚀 {} spawned nearby!", out_def.name));
                }
                return true;
            }
        }
        false
    })
}

#[wasm_bindgen]
pub fn api_pin_recipe(recipe_id: u32) {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let mut eng = rc.borrow_mut();
            eng.world.pinned_recipe = if eng.world.pinned_recipe == Some(recipe_id) {
                None
            } else {
                Some(recipe_id)
            };
            eng.emit_hud();
        }
    });
}

#[wasm_bindgen]
pub fn api_get_inventory() -> String {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let eng = rc.borrow();
            let view = eng.registry.get_inventory_view(&eng.world.inventory);
            return serde_json::to_string(&view).unwrap_or("[]".into());
        }
        "[]".into()
    })
}

#[wasm_bindgen]
pub fn api_use_item(item_id: u32) -> String {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let mut eng = rc.borrow_mut();
            let cnt = *eng.world.inventory.get(&item_id).unwrap_or(&0);
            if cnt == 0 {
                return "None left".into();
            }
            let Some(def) = eng.registry.items.get(item_id as usize).cloned() else {
                return "Unknown item".into();
            };
            match def.category {
                items::ItemCategory::Flora | items::ItemCategory::Fish | items::ItemCategory::Meat => {
                    if let Some(c) = eng.world.inventory.get_mut(&item_id) {
                        *c -= 1;
                    }
                    let max_hp = eng.world.max_player_hp();
                    eng.world.player_hp = (eng.world.player_hp + def.heal).min(max_hp);
                    eng.world.player_hunger = (eng.world.player_hunger + def.hunger).min(100.0);
                    eng.world.play_sfx("eat");
                    let m = format!("Ate {} (+{} HP)", def.name, def.heal as i32);
                    eng.world.push_toast(m.clone());
                    return m;
                }
                items::ItemCategory::Weapon | items::ItemCategory::Tool => {
                    eng.world.equipped_weapon = Some(item_id);
                    let m = format!("Equipped {}", def.name);
                    eng.world.push_toast(m.clone());
                    return m;
                }
                items::ItemCategory::Armor => {
                    eng.world.equipped_armor = Some(item_id);
                    let m = format!("Equipped {}", def.name);
                    eng.world.push_toast(m.clone());
                    return m;
                }
                items::ItemCategory::Building => {
                    eng.input.selected_build_key = def.key.clone();
                    eng.input.build_mode = true;
                    let m = format!("Placing {}", def.name);
                    eng.world.push_toast(m.clone());
                    return m;
                }
                items::ItemCategory::Special => {
                    if def.key == "special_boombox" {
                        eng.world.boombox_timer = 20.0;
                        eng.world.trigger_emote(3);
                        return "Boombox blasting! CRAB RAVE!".into();
                    } else if def.key == "special_orbital_flare" {
                        if let Some(c) = eng.world.inventory.get_mut(&item_id) {
                            *c -= 1;
                        }
                        let fx = eng.world.player_pos[0] + eng.world.player_yaw.sin() * 14.0;
                        let fz = eng.world.player_pos[2] - eng.world.player_yaw.cos() * 14.0;
                        eng.world.projectiles.push(Projectile {
                            pos: [fx, 48.0, fz],
                            vel: [0.0, -52.0, 0.0],
                            damage: 240.0,
                            from_player: true,
                            explosive: true,
                            life: 2.0,
                            col: [1.0, 0.35, 0.8],
                        });
                        eng.world.push_toast("☄️ ORBITAL RELIC STRIKE INBOUND!");
                        return "Orbital strike launched!".into();
                    }
                    "Used!".into()
                }
                _ => "Material".into(),
            }
        } else {
            "".into()
        }
    })
}

#[wasm_bindgen]
pub fn api_toggle_build_snap() -> bool {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let mut eng = rc.borrow_mut();
            eng.input.build_snap = !eng.input.build_snap;
            return eng.input.build_snap;
        }
        true
    })
}

#[wasm_bindgen]
pub fn api_cycle_build_part() -> String {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let mut eng = rc.borrow_mut();
            eng.input.build_idx = (eng.input.build_idx + 1) % BUILD_CYCLE.len();
            eng.input.selected_build_key = BUILD_CYCLE[eng.input.build_idx].into();
            eng.input.build_mode = true;
            return eng.input.selected_build_key.clone();
        }
        "".into()
    })
}

#[wasm_bindgen]
pub fn api_set_build_mode(enabled: bool) {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let mut eng = rc.borrow_mut();
            eng.input.build_mode = enabled;
            eng.emit_hud();
        }
    });
}

#[wasm_bindgen]
pub fn api_select_build_part(key: &str) {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let mut eng = rc.borrow_mut();
            if eng.input.build_mode && eng.input.selected_build_key == key {
                eng.input.build_mode = false;
            } else {
                eng.input.selected_build_key = key.to_string();
                eng.input.build_mode = true;
            }
            eng.emit_hud();
        }
    });
}

#[wasm_bindgen]
pub fn api_rotate_build() {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let mut eng = rc.borrow_mut();
            eng.input.build_rot_offset += std::f32::consts::FRAC_PI_4;
        }
    });
}

#[wasm_bindgen]
pub fn api_demolish_building() {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            rc.borrow_mut().demolish_targeted_building();
        }
    });
}

#[wasm_bindgen]
pub fn api_quick_eat() -> bool {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let mut eng = rc.borrow_mut();
            let eng = &mut *eng;
            eng.input.build_mode = false;
            let ate = eng.world.eat_best_food(&eng.registry);
            eng.emit_hud();
            return ate;
        }
        false
    })
}

#[wasm_bindgen]
pub fn api_buy_upgrade(upgrade_id: &str) -> String {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let mut eng = rc.borrow_mut();
            let eng = &mut *eng;
            let cost = match upgrade_id {
                "dmg" => 80 + eng.world.dmg_upgrade * 45,
                "spd" => 80 + eng.world.spd_upgrade * 45,
                "hp" => 90 + eng.world.hp_upgrade * 45,
                "feast" => 50,
                "minigun" => 180,
                "launcher" => 240,
                "jet" => 350,
                "banana_jet" => 500,
                _ => return "Unknown upgrade".into(),
            };
            if eng.world.gold < cost {
                return format!("Need {}g (you have {}g)", cost, eng.world.gold);
            }
            eng.world.gold -= cost;
            let msg = match upgrade_id {
                "dmg" => {
                    eng.world.dmg_upgrade += 1;
                    format!("⚔️ Weapon Damage Lv.{} (+25% DMG)!", eng.world.dmg_upgrade)
                }
                "spd" => {
                    eng.world.spd_upgrade += 1;
                    format!("⚡ Island Speed Lv.{} (+18% SPD)!", eng.world.spd_upgrade)
                }
                "hp" => {
                    eng.world.hp_upgrade += 1;
                    let mhp = eng.world.max_player_hp();
                    eng.world.player_hp = mhp;
                    format!("❤️ Max Health Lv.{} ({} HP)!", eng.world.hp_upgrade, mhp as u32)
                }
                "feast" => {
                    let fid = eng.registry.id_of("stew_bear");
                    *eng.world.inventory.entry(fid).or_insert(0) += 4;
                    let mhp = eng.world.max_player_hp();
                    eng.world.player_hp = mhp;
                    eng.world.player_hunger = 100.0;
                    "🍖 Island Feast! Full HP + 4 Bear Stews!".into()
                }
                "minigun" => {
                    let wid = eng.registry.id_of("special_coconut_minigun");
                    *eng.world.inventory.entry(wid).or_insert(0) += 1;
                    eng.world.equipped_weapon = Some(wid);
                    "🥥 Equipped Coconut Minigun!".into()
                }
                "launcher" => {
                    let wid = eng.registry.id_of("special_shark_launcher");
                    *eng.world.inventory.entry(wid).or_insert(0) += 1;
                    eng.world.equipped_weapon = Some(wid);
                    "🦈 Equipped Shark Launcher!".into()
                }
                "jet" | "banana_jet" => {
                    let kind = if upgrade_id == "banana_jet" {
                        VehicleKind::BananaJet
                    } else {
                        VehicleKind::FighterJet
                    };
                    let id = (eng.world.vehicles.len() as u32) + 1;
                    let pos = [
                        eng.world.player_pos[0] + eng.world.player_yaw.sin() * 6.0,
                        eng.world.player_pos[1] + 1.5,
                        eng.world.player_pos[2] - eng.world.player_yaw.cos() * 6.0,
                    ];
                    eng.world.vehicles.push(Vehicle {
                        id,
                        kind,
                        pos,
                        vel: [0.0; 3],
                        yaw: eng.world.player_yaw,
                        pitch: 0.0,
                        roll: 0.0,
                        hp: 450.0,
                    });
                    if kind == VehicleKind::BananaJet {
                        "🍌✈️ Tactical Banana Jet delivered nearby!".into()
                    } else {
                        "✈️ Fighter Jet delivered nearby!".into()
                    }
                }
                _ => "Purchased!".into(),
            };
            eng.world.play_sfx("quest");
            eng.world.advance_quest(5, 1, &eng.registry);
            eng.world.push_toast(msg.clone());
            eng.emit_hud();
            return msg;
        }
        "".into()
    })
}

#[wasm_bindgen]
pub fn api_trigger_chaos(kind: &str) {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let mut eng = rc.borrow_mut();
            let max_p = eng.renderer.preset.max_particles();
            match kind {
                "firework" => {
                    eng.world.launch_firework(max_p);
                    eng.world.play_sfx("firework");
                }
                "supply_drop" => {
                    eng.world.spawn_supply_drop();
                    eng.world.play_sfx("quest");
                }
                "crabzilla" => {
                    eng.world.spawn_crabzilla();
                    eng.world.play_sfx("explosion");
                }
                "titan" => {
                    eng.world.spawn_volcano_titan();
                    eng.world.play_sfx("explosion");
                }
                _ => {}
            }
            eng.emit_hud();
        }
    });
}

#[wasm_bindgen]
pub fn api_load_meshes_bin(bytes: &[u8]) -> u32 {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            return rc.borrow_mut().meshes.load_from_bin(bytes);
        }
        0
    })
}

#[wasm_bindgen]
pub fn api_respawn() {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let mut eng = rc.borrow_mut();
            eng.world.respawn_player();
            eng.vy = 0.0;
            eng.on_ground = true;
            eng.emit_hud();
        }
    });
}

#[wasm_bindgen]
pub fn api_trigger_emote(emote_id: u8) {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            rc.borrow_mut().world.trigger_emote(emote_id);
        }
    });
}

#[wasm_bindgen]
pub fn api_fish_action() -> String {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let mut eng = rc.borrow_mut();
            let eng = &mut *eng;
            let max_p = eng.renderer.preset.max_particles();
            return eng.world.fishing_action(&eng.registry, max_p);
        }
        "".into()
    })
}

#[wasm_bindgen]
pub fn api_save_world_json() -> String {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            return serde_json::to_string(&rc.borrow().world).unwrap_or_default();
        }
        String::new()
    })
}

#[wasm_bindgen]
pub fn api_load_world_json(json: &str) -> bool {
    if let Ok(mut w) = serde_json::from_str::<WorldState>(json) {
        w.cutscene_seen = true;
        ENGINE.with(|e| {
            if let Some(rc) = e.borrow().as_ref() {
                let mut eng = rc.borrow_mut();
                eng.world = w;
                eng.mode = GameMode::Playing;
                shiprekd_on_cutscene_end();
                eng.emit_hud();
            }
        });
        return true;
    }
    false
}

#[wasm_bindgen]
pub fn api_update_peer(name: &str, x: f32, y: f32, z: f32, yaw: f32, emote: u8) {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            rc.borrow_mut().peers.insert(
                name.to_string(),
                PeerPlayer { pos: [x, y, z], yaw, emote },
            );
        }
    });
}

#[wasm_bindgen]
pub fn api_remove_peer(name: &str) {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            rc.borrow_mut().peers.remove(name);
        }
    });
}

#[wasm_bindgen]
pub fn api_get_local_sync_state() -> String {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let eng = rc.borrow();
            let p = eng.world.player_pos;
            return serde_json::json!({
                "x": p[0], "y": p[1], "z": p[2],
                "yaw": eng.world.player_yaw,
                "emote": eng.world.active_emote,
            })
            .to_string();
        }
        "{}".into()
    })
}

#[wasm_bindgen]
pub fn api_touch_input(
    mx: f32,
    my: f32,
    ldx: f32,
    ldy: f32,
    jump: bool,
    atk: bool,
    interact: bool,
    build: bool,
    throttle: f32,
) {
    ENGINE.with(|e| {
        if let Some(rc) = e.borrow().as_ref() {
            let mut eng = rc.borrow_mut();
            eng.input.move_x = mx;
            eng.input.move_y = my;
            eng.input.look_dx += ldx;
            eng.input.look_dy += ldy;
            eng.input.throttle = throttle;
            if jump { eng.input.jump_pressed = true; }
            eng.input.jump_held = jump;
            if atk { eng.input.attack_pressed = true; }
            if interact { eng.input.interact_pressed = true; }
            let _ = build; // authoritative build_mode managed by api_set_build_mode / api_select_build_part / B key
        }
    });
}

fn attach_events(
    window: &web_sys::Window,
    canvas: &HtmlCanvasElement,
    engine: Rc<RefCell<Engine>>,
) -> Result<(), JsValue> {
    let eng_rz = engine.clone();
    let rz = Closure::wrap(Box::new(move || {
        if let Ok(mut eng) = eng_rz.try_borrow_mut() {
            eng.sync_canvas_size();
        }
    }) as Box<dyn FnMut()>);
    window.add_event_listener_with_callback("resize", rz.as_ref().unchecked_ref())?;
    rz.forget();

    let eng_kd = engine.clone();
    let kd = Closure::wrap(Box::new(move |ev: KeyboardEvent| {
        let code = ev.key_code() as usize;
        if let Ok(mut eng) = eng_kd.try_borrow_mut() {
            if code < 256 { eng.input.keys[code] = true; }
            if eng.mode != GameMode::Playing { return; }
            match code {
                66 => {
                    eng.input.build_mode = !eng.input.build_mode;
                    eng.emit_hud();
                } // B
                27 => {
                    if eng.input.build_mode {
                        eng.input.build_mode = false;
                        eng.emit_hud();
                    }
                } // Esc cleanly exits build mode
                71 => { eng.input.build_snap = !eng.input.build_snap; eng.emit_hud(); } // G snap toggle
                81 => { eng.input.build_rot_offset += std::f32::consts::FRAC_PI_4; } // Q rotate build
                88 => { if eng.input.build_mode { eng.demolish_targeted_building(); } } // X demolish
                69 | 70 => eng.input.interact_pressed = true, // E / F
                82 => {
                    let eng = &mut *eng;
                    let max_p = eng.renderer.preset.max_particles();
                    eng.world.fishing_action(&eng.registry, max_p);
                } // R fish
                _ => {}
            }
        }
    }) as Box<dyn FnMut(_)>);
    window.add_event_listener_with_callback("keydown", kd.as_ref().unchecked_ref())?;
    kd.forget();

    let eng_ku = engine.clone();
    let ku = Closure::wrap(Box::new(move |ev: KeyboardEvent| {
        let code = ev.key_code() as usize;
        if let Ok(mut eng) = eng_ku.try_borrow_mut() {
            if code < 256 { eng.input.keys[code] = false; }
        }
    }) as Box<dyn FnMut(_)>);
    window.add_event_listener_with_callback("keyup", ku.as_ref().unchecked_ref())?;
    ku.forget();

    let eng_mm = engine.clone();
    let mm = Closure::wrap(Box::new(move |ev: MouseEvent| {
        if let Ok(mut eng) = eng_mm.try_borrow_mut() {
            if eng.mode == GameMode::Playing {
                eng.input.look_dx += ev.movement_x() as f32;
                eng.input.look_dy += ev.movement_y() as f32;
            }
        }
    }) as Box<dyn FnMut(_)>);
    canvas.add_event_listener_with_callback("mousemove", mm.as_ref().unchecked_ref())?;
    mm.forget();

    let eng_md = engine;
    let canvas_pl = canvas.clone();
    let md = Closure::wrap(Box::new(move |_ev: MouseEvent| {
        if let Ok(mut eng) = eng_md.try_borrow_mut() {
            if eng.mode == GameMode::Playing {
                eng.input.attack_pressed = true;
                canvas_pl.request_pointer_lock();
            }
        }
    }) as Box<dyn FnMut(_)>);
    canvas.add_event_listener_with_callback("mousedown", md.as_ref().unchecked_ref())?;
    md.forget();

    Ok(())
}

// --- Minimal 3D Math ---
fn perspective(fovy: f32, aspect: f32, near: f32, far: f32) -> [f32; 16] {
    let f = 1.0 / (fovy * 0.5).tan();
    let nf = 1.0 / (near - far);
    [
        f / aspect, 0.0, 0.0, 0.0,
        0.0, f, 0.0, 0.0,
        0.0, 0.0, (far + near) * nf, -1.0,
        0.0, 0.0, 2.0 * far * near * nf, 0.0,
    ]
}

fn ortho(l: f32, r: f32, b: f32, t: f32, n: f32, f: f32) -> [f32; 16] {
    [
        2.0 / (r - l), 0.0, 0.0, 0.0,
        0.0, 2.0 / (t - b), 0.0, 0.0,
        0.0, 0.0, -2.0 / (f - n), 0.0,
        -(r + l) / (r - l), -(t + b) / (t - b), -(f + n) / (f - n), 1.0,
    ]
}

fn ortho_mvp(eye: [f32; 3], center: [f32; 3]) -> [f32; 16] {
    let proj = ortho(-55.0, 55.0, -55.0, 55.0, 1.0, 140.0);
    let view = look_at(eye, center, [0.0, 1.0, 0.0]);
    mul_mat4(&proj, &view)
}

fn look_at(eye: [f32; 3], center: [f32; 3], up: [f32; 3]) -> [f32; 16] {
    let f = norm([center[0] - eye[0], center[1] - eye[1], center[2] - eye[2]]);
    let s = norm(cross(f, up));
    let u = cross(s, f);
    [
        s[0], u[0], -f[0], 0.0,
        s[1], u[1], -f[1], 0.0,
        s[2], u[2], -f[2], 0.0,
        -dot(s, eye), -dot(u, eye), dot(f, eye), 1.0,
    ]
}

fn mul_mat4(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    let mut out = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            out[c * 4 + r] = a[r] * b[c * 4]
                + a[4 + r] * b[c * 4 + 1]
                + a[8 + r] * b[c * 4 + 2]
                + a[12 + r] * b[c * 4 + 3];
        }
    }
    out
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn norm(v: [f32; 3]) -> [f32; 3] {
    let l = dot(v, v).sqrt().max(0.0001);
    [v[0] / l, v[1] / l, v[2] / l]
}
