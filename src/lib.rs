mod items;
mod renderer;
mod world;

use items::ItemRegistry;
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
}

const BUILD_CYCLE: &[&str] = &[
    "build_thatch_foundation",
    "build_wood_wall",
    "build_wood_dock",
    "build_wood_deer_blind",
    "build_thatch_campfire",
    "build_bunker_wall",
    "build_metal_auto_turret",
    "build_metal_radar_tower",
    "build_bunker_helipad",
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
    pub build_idx: usize,
    pub selected_build_key: String,
    pub throttle: f32,
    pub touch_attack_cd: f32,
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
            build_idx: 0,
            selected_build_key: BUILD_CYCLE[0].into(),
            throttle: 0.0,
            touch_attack_cd: 0.0,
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

    // Spawn a starter Driftwood Raft near shore so players can test vehicles right away
    world.vehicles.push(Vehicle {
        id: 1,
        kind: VehicleKind::Raft,
        pos: [14.0, 0.1, 46.0],
        vel: [0.0; 3],
        yaw: 0.2,
        pitch: 0.0,
        roll: 0.0,
        hp: 150.0,
    });

    let engine = Rc::new(RefCell::new(Engine {
        canvas: canvas.clone(),
        canvas_w: w,
        canvas_h: h,
        renderer,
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

        match self.mode {
            GameMode::Lobby => {
                self.world.time_of_day = 0.28;
                let t = (now_ms * 0.00035) as f32;
                let cam = [t.cos() * 14.5 + 2.0, 5.2, t.sin() * 14.5 + 15.0];
                let target = [2.0, 1.4, 15.0];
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
                let (cam, target) = self.compute_camera();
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
        self.world.player_yaw -= self.input.look_dx * 0.0035;
        self.world.player_pitch =
            (self.world.player_pitch - self.input.look_dy * 0.0035).clamp(-1.3, 1.3);
        self.input.look_dx = 0.0;
        self.input.look_dy = 0.0;

        let mut mx = self.input.move_x;
        let mut mz = self.input.move_y;
        if self.input.keys[87] { mz -= 1.0; } // W
        if self.input.keys[83] { mz += 1.0; } // S
        if self.input.keys[65] { mx -= 1.0; } // A
        if self.input.keys[68] { mx += 1.0; } // D

        let sin_y = self.world.player_yaw.sin();
        let cos_y = self.world.player_yaw.cos();
        let wx = mx * cos_y + mz * sin_y;
        let wz = -mx * sin_y + mz * cos_y;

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
            }
        } else {
            let spd = if self.input.keys[16] { 10.5 } else { 7.6 }; // Shift sprint
            self.world.player_pos[0] = (self.world.player_pos[0] + wx * spd * dt).clamp(-90.0, 90.0);
            self.world.player_pos[2] = (self.world.player_pos[2] + wz * spd * dt).clamp(-90.0, 90.0);

            let mut ground = self
                .world
                .terrain_height(self.world.player_pos[0], self.world.player_pos[2])
                + 1.7;
            // Allow standing on Deer Blind elevated tower platform
            for b in &self.world.buildings {
                if (b.pos[0] - self.world.player_pos[0]).abs() < 1.9
                    && (b.pos[2] - self.world.player_pos[2]).abs() < 1.9
                {
                    let top = if b.is_deer_blind { b.pos[1] + 4.0 } else { b.pos[1] + 0.9 };
                    if self.world.player_pos[1] >= top - 1.2 && top > ground {
                        ground = top;
                    }
                }
            }

            if (self.input.jump_pressed || self.input.keys[32]) && self.on_ground {
                self.vy = 7.8;
                self.on_ground = false;
            }
            self.vy -= 18.5 * dt;
            self.world.player_pos[1] += self.vy * dt;
            if self.world.player_pos[1] <= ground {
                self.world.player_pos[1] = ground;
                self.vy = 0.0;
                self.on_ground = true;
            }
        }

        if self.input.attack_pressed {
            self.handle_attack();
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
        if self.world.active_vehicle.is_some() {
            return;
        }
        let max_p = self.renderer.preset.max_particles();
        let (mut dmg, wep_key) = self.equipped_weapon_damage();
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
            if stealthed {
                self.world.push_toast("🎯 2.5× STEALTH SHOT!");
            }
            return;
        }

        let px = self.world.player_pos[0];
        let pz = self.world.player_pos[2];

        // Melee entity hit
        let mut killed = None;
        let mut hit_pos = None;
        for (i, e) in self.world.entities.iter_mut().enumerate() {
            let d2 = (e.pos[0] - px).powi(2) + (e.pos[2] - pz).powi(2);
            if d2 < 20.0 {
                e.hp -= dmg;
                e.hostile = true;
                hit_pos = Some(e.pos);
                if e.hp <= 0.0 {
                    killed = Some(i);
                }
                break;
            }
        }
        if let Some(hp) = hit_pos {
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
                        self.world.push_toast("🗿 Shrine awakened! Islanders alerted!");
                        self.world.spawn_canoe_raid();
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

    fn compute_build_placement(&self) -> ([f32; 3], bool) {
        let bx = self.world.player_pos[0] + self.world.player_yaw.sin() * 4.5;
        let bz = self.world.player_pos[2] - self.world.player_yaw.cos() * 4.5;
        let gx = if self.input.build_snap { (bx / 2.0).round() * 2.0 } else { bx };
        let gz = if self.input.build_snap { (bz / 2.0).round() * 2.0 } else { bz };
        let gy = self.world.terrain_height(gx, gz).max(-0.4) + 0.5;
        let is_dock = self.input.selected_build_key.contains("dock") || self.input.selected_build_key.contains("pier");
        let valid_height = is_dock || gy > -0.1;
        let overlaps = self.world.buildings.iter().any(|b| {
            (b.pos[0] - gx).abs() < 1.2 && (b.pos[2] - gz).abs() < 1.2 && (b.pos[1] - gy).abs() < 1.2
        });
        ([gx, gy, gz], valid_height && !overlaps)
    }

    fn handle_interact(&mut self) {
        let max_p = self.renderer.preset.max_particles();
        if self.input.build_mode {
            let (pos, valid) = self.compute_build_placement();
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
                yaw: if self.input.build_snap {
                    (self.world.player_yaw / (std::f32::consts::FRAC_PI_2)).round()
                        * std::f32::consts::FRAC_PI_2
                } else {
                    self.world.player_yaw
                },
                hp: 200.0,
                is_deer_blind: is_blind,
                is_turret,
                is_radar,
                is_campfire,
                turret_cd: 0.0,
            });
            if self.world.buildings.len() >= 6 && self.world.islander_alert < 0.2 {
                self.world.islander_alert = 0.25;
                self.world.push_toast("⚠️ Base grew! Smoke spotted by Islanders!");
            }
            self.world.spawn_particles(pos, [0.9, 0.85, 0.45], 6, 2.8, max_p);
            if is_blind {
                self.world.push_toast("🦌 Deer Blind built! Climb inside for Stealth!");
            } else if is_turret {
                self.world.push_toast("🤖 Auto-Turret online!");
            } else if is_radar {
                self.world.push_toast("📡 Radar Tower online! Minimap active!");
            }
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

    fn compute_camera(&self) -> ([f32; 3], [f32; 3]) {
        let p = self.world.player_pos;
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
            let cam = [(ct * 0.55).sin() * 14.0, 5.2 + (ct * 1.4).sin() * 0.6, 56.0 - ct * 2.1];
            let target = [0.0, 1.5, 36.0 - ct * 1.6];
            (cam, target, [0.06, 0.08, 0.14], [0.16, 0.22, 0.30])
        } else {
            let u = (ct - 8.0) / 4.0;
            let cam = [6.0 * (1.0 - u), 2.4 + (1.0 - u) * 2.0, 26.0 - u * 8.0];
            let target = [0.0, 2.0, 6.0];
            (
                cam,
                target,
                [0.18 * (1.0 - u) + 0.25 * u, 0.28 * (1.0 - u) + 0.56 * u, 0.42 * (1.0 - u) + 0.88 * u],
                [0.65 * (1.0 - u) + 0.58 * u, 0.45 * (1.0 - u) + 0.78 * u, 0.38 * (1.0 - u) + 0.94 * u],
            )
        };
        let view = look_at(cam, target, [0.0, 1.0, 0.0]);
        let mvp = mul_mat4(&proj, &view);
        let light_vp = ortho_mvp([25.0, 45.0, 25.0], [0.0, 0.0, 10.0]);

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
        self.renderer.push_box([0.0, -0.5 + (ct * 3.0).sin() * 0.25, 0.0], [180.0, 0.2, 180.0], [0.08, 0.32, 0.56], 1);
        self.renderer.flush_batch(1, 0);

        // Island terrain in distance
        for gx in (-44..=44).step_by(8) {
            for gz in (-44..=44).step_by(8) {
                let h = WorldState::base_terrain_height(self.world.seed, gx as f32, gz as f32);
                let col = if h < 1.2 { [0.9, 0.82, 0.58] } else { [0.22, 0.58, 0.24] };
                self.renderer.push_box([gx as f32, h - 1.5, gz as f32], [4.05, 1.5, 4.05], col, 0);
            }
        }

        // Animated 3D Ship that splits in half at ct == 4.0s!
        let ship_z = 36.0 - (ct.min(8.0)) * 1.6;
        if ct < 4.0 {
            let roll = (ct * 2.6).sin() * 0.22;
            let pitch = (ct * 1.9).cos() * 0.14;
            self.renderer.push_oriented_box([0.0, 1.2, ship_z], [2.2, 1.2, 5.2], 0.0, pitch, roll, [0.46, 0.28, 0.14], 7);
            self.renderer.push_oriented_box([0.0, 4.2, ship_z], [0.22, 2.8, 0.22], 0.0, pitch, roll, [0.36, 0.22, 0.10], 2);
            self.renderer.push_oriented_box([0.0, 4.6, ship_z - 0.6], [2.0, 1.8, 0.12], 0.0, pitch, roll, [0.92, 0.88, 0.78], 15);
        } else if ct < 9.5 {
            let s = (ct - 4.0) * 0.9;
            // Bow half tilting forward and sinking
            self.renderer.push_oriented_box([-s * 0.9, 1.0 - s * 0.55, ship_z - 2.6], [2.1, 1.1, 2.6], 0.25, -s * 0.22, s * 0.18, [0.44, 0.26, 0.12], 7);
            // Stern half tilting back and sinking
            self.renderer.push_oriented_box([s * 1.0, 1.0 - s * 0.45, ship_z + 2.6], [2.1, 1.1, 2.6], -0.3, s * 0.24, -s * 0.2, [0.38, 0.22, 0.10], 7);
            // Lightning bolt flash in sky
            if storm_flash > 0.2 {
                self.renderer.push_box([0.0, 14.0, ship_z], [0.45, 16.0, 0.45], [0.92, 0.96, 1.0], 14);
            }
        }

        self.renderer.flush_batch(0, 0);
        self.renderer.end_frame(self.canvas_w as i32, self.canvas_h as i32);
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

        // Optional Shadow Map Pass (CrispRetro / Overdrive)
        self.renderer.begin_shadow_pass(&light_vp);
        if self.renderer.shadow_ready {
            for r in &self.world.resources {
                if r.kind == ResourceKind::Tree {
                    self.renderer.push_shadow_box([r.pos[0], r.pos[1] + 2.0, r.pos[2]], [1.1, 2.0, 1.1]);
                } else {
                    self.renderer.push_shadow_box(r.pos, [0.8, 0.8, 0.8]);
                }
            }
            for b in &self.world.buildings {
                self.renderer.push_shadow_box(b.pos, [1.1, if b.is_deer_blind { 2.8 } else { 0.9 }, 1.1]);
            }
            for e in &self.world.entities {
                self.renderer.push_shadow_box([e.pos[0], e.pos[1] + 0.5, e.pos[2]], [0.55, 0.55, 0.55]);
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

        // Ocean plane (water mode 1 = foam/caustics, Overdrive auto-upgrades to 2 = Fresnel reflections)
        self.renderer.push_box([0.0, -0.6, 0.0], [180.0, 0.2, 180.0], [0.12, 0.48, 0.76], 1);
        self.renderer.flush_batch(1, 0);

        // Terrain grid
        let step = if self.renderer.preset.dense_foliage() { 3 } else { 4 };
        let half = (step as f32) * 0.52;
        for gx in (-48..=48).step_by(step) {
            for gz in (-48..=48).step_by(step) {
                let fx = gx as f32;
                let fz = gz as f32;
                if !self.renderer.in_range([fx, 0.0, fz]) {
                    continue;
                }
                let h = self.world.terrain_height(fx, fz);
                let col = if h < 1.1 {
                    [0.92, 0.85, 0.62]
                } else if h < 4.5 {
                    [0.24, 0.62, 0.26]
                } else {
                    [0.46, 0.45, 0.48]
                };
                self.renderer.push_box([fx, h - 1.5, fz], [half, 1.5, half], col, 0);
            }
        }

        // Resources
        let dense = self.renderer.preset.dense_foliage();
        for r in &self.world.resources {
            if !self.renderer.in_range(r.pos) {
                continue;
            }
            match r.kind {
                ResourceKind::Tree => {
                    self.renderer.push_box([r.pos[0], r.pos[1] + 1.5, r.pos[2]], [0.35, 1.5, 0.35], [0.46, 0.28, 0.14], 2);
                    self.renderer.push_box([r.pos[0], r.pos[1] + 3.2, r.pos[2]], [1.35, 0.65, 1.35], [0.18, 0.62, 0.22], 3);
                    if dense {
                        self.renderer.push_oriented_box([r.pos[0] + 0.5, r.pos[1] + 3.7, r.pos[2]], [0.95, 0.35, 0.95], 0.78, 0.0, 0.0, [0.22, 0.68, 0.24], 3);
                    }
                    self.renderer.push_blob_shadow(r.pos[0], r.pos[1], r.pos[2], 1.2);
                }
                ResourceKind::Rock | ResourceKind::IronNode | ResourceKind::CopperNode | ResourceKind::ScrapPile => {
                    let (c, tile) = match r.kind {
                        ResourceKind::IronNode => ([0.62, 0.46, 0.40], 4),
                        ResourceKind::CopperNode => ([0.82, 0.50, 0.24], 4),
                        ResourceKind::ScrapPile => ([0.48, 0.56, 0.62], 8),
                        _ => ([0.52, 0.52, 0.56], 4),
                    };
                    self.renderer.push_box([r.pos[0], r.pos[1] + 0.5, r.pos[2]], [0.8, 0.6, 0.8], c, tile);
                }
                ResourceKind::BerryBush => {
                    self.renderer.push_box([r.pos[0], r.pos[1] + 0.4, r.pos[2]], [0.65, 0.45, 0.65], [0.24, 0.58, 0.24], 5);
                }
                ResourceKind::Shrine => {
                    let glow = if r.activated { [0.92, 0.42, 1.0] } else { [0.58, 0.26, 0.86] };
                    self.renderer.push_box(r.pos, [1.2, 2.2, 1.2], glow, 6);
                }
            }
        }

        // Buildings
        for b in &self.world.buildings {
            if !self.renderer.in_range(b.pos) {
                continue;
            }
            if b.is_deer_blind {
                // Elevated sniper/hunting tower!
                self.renderer.push_box([b.pos[0] - 0.9, b.pos[1] + 1.5, b.pos[2] - 0.9], [0.16, 1.6, 0.16], [0.45, 0.30, 0.16], 2);
                self.renderer.push_box([b.pos[0] + 0.9, b.pos[1] + 1.5, b.pos[2] - 0.9], [0.16, 1.6, 0.16], [0.45, 0.30, 0.16], 2);
                self.renderer.push_box([b.pos[0] - 0.9, b.pos[1] + 1.5, b.pos[2] + 0.9], [0.16, 1.6, 0.16], [0.45, 0.30, 0.16], 2);
                self.renderer.push_box([b.pos[0] + 0.9, b.pos[1] + 1.5, b.pos[2] + 0.9], [0.16, 1.6, 0.16], [0.45, 0.30, 0.16], 2);
                self.renderer.push_box([b.pos[0], b.pos[1] + 3.1, b.pos[2]], [1.3, 0.2, 1.3], [0.58, 0.42, 0.22], 7);
                self.renderer.push_box([b.pos[0], b.pos[1] + 3.7, b.pos[2] - 1.1], [1.3, 0.55, 0.15], [0.46, 0.34, 0.18], 7);
            } else if b.is_turret {
                self.renderer.push_box([b.pos[0], b.pos[1] + 0.5, b.pos[2]], [0.6, 0.5, 0.6], [0.35, 0.40, 0.46], 11);
                self.renderer.push_oriented_box([b.pos[0], b.pos[1] + 1.2, b.pos[2]], [0.35, 0.3, 0.75], time_sec * 1.4, 0.0, 0.0, [0.22, 0.85, 0.96], 8);
            } else if b.is_radar {
                self.renderer.push_box([b.pos[0], b.pos[1] + 1.6, b.pos[2]], [0.35, 1.6, 0.35], [0.55, 0.60, 0.65], 8);
                self.renderer.push_oriented_box([b.pos[0], b.pos[1] + 3.3, b.pos[2]], [1.4, 0.5, 0.15], time_sec * 2.2, 0.2, 0.0, [0.85, 0.92, 0.96], 8);
            } else if b.is_campfire {
                self.renderer.push_box([b.pos[0], b.pos[1] + 0.1, b.pos[2]], [0.7, 0.18, 0.7], [0.38, 0.24, 0.14], 2);
                let flicker = 0.42 + (time_sec * 14.0).sin().abs() * 0.25;
                self.renderer.push_box([b.pos[0], b.pos[1] + 0.45, b.pos[2]], [0.32, flicker, 0.32], [1.0, 0.56, 0.12], 10);
            } else {
                let tile = if b.item_key.contains("bunker") { 11 } else if b.item_key.contains("metal") { 8 } else { 7 };
                let col = if b.item_key.contains("bunker") { [0.62, 0.64, 0.60] } else { [0.72, 0.58, 0.36] };
                self.renderer.push_oriented_box(b.pos, [1.0, 0.8, 1.0], b.yaw, 0.0, 0.0, col, tile);
            }
        }

        // Live 3D Castaways idling around campfire in Lobby mode
        if self.mode == GameMode::Lobby {
            let castaways: [([f32; 3], [f32; 3], f32); 3] = [
                ([0.1, 1.4, 13.8], [0.95, 0.35, 0.28], 0.4),
                ([4.1, 1.4, 14.0], [0.22, 0.68, 0.95], -0.7),
                ([2.4, 1.4, 17.6], [0.98, 0.82, 0.22], 3.1),
            ];
            for (i, (pos, col, yaw)) in castaways.iter().enumerate() {
                let bob = (time_sec * 3.0 + i as f32 * 2.1).sin().abs() * 0.16;
                self.renderer.push_oriented_box([pos[0], pos[1] + bob, pos[2]], [0.38, 0.62, 0.25], *yaw, 0.0, 0.0, *col, 9);
                self.renderer.push_oriented_box([pos[0], pos[1] + 0.88 + bob, pos[2]], [0.3, 0.3, 0.3], *yaw, 0.0, 0.0, [0.95, 0.78, 0.62], 15);
            }
        }

        // Remote co-op peer players
        for (i, (_name, peer)) in self.peers.iter().enumerate() {
            let bob = if peer.emote > 0 { (time_sec * 10.0 + i as f32).sin().abs() * 0.35 } else { 0.0 };
            let spin = if peer.emote == 5 { time_sec * 8.0 } else { 0.0 };
            self.renderer.push_oriented_box([peer.pos[0], peer.pos[1] - 0.3 + bob, peer.pos[2]], [0.38, 0.62, 0.25], peer.yaw, spin, 0.0, [0.22, 0.92, 0.65], 9);
            self.renderer.push_oriented_box([peer.pos[0], peer.pos[1] + 0.58 + bob, peer.pos[2]], [0.3, 0.3, 0.3], peer.yaw, spin, 0.0, [0.95, 0.8, 0.65], 15);
        }

        // Canoes
        for c in &self.world.canoes {
            let yaw = (c.target_x - c.pos[0]).atan2(c.target_z - c.pos[2]);
            self.renderer.push_oriented_box(c.pos, [0.65, 0.28, 2.1], yaw, 0.0, 0.0, [0.48, 0.30, 0.16], 13);
        }

        // Vehicles (with banking roll & jet wings!)
        for v in &self.world.vehicles {
            let (col, tile) = match v.kind {
                VehicleKind::FighterJet => ([0.82, 0.86, 0.94], 8),
                VehicleKind::BananaJet => ([0.98, 0.86, 0.16], 8),
                VehicleKind::Helicopter => ([0.32, 0.42, 0.48], 8),
                _ => ([0.62, 0.42, 0.22], 7),
            };
            self.renderer.push_oriented_box(v.pos, [0.9, 0.45, 2.2], v.yaw, v.pitch, v.roll, col, tile);
            if matches!(v.kind, VehicleKind::FighterJet | VehicleKind::BananaJet) {
                // Wings + tail fin
                self.renderer.push_oriented_box(v.pos, [3.2, 0.12, 0.85], v.yaw, v.pitch, v.roll, col, 8);
                self.renderer.push_oriented_box([v.pos[0], v.pos[1] + 0.65, v.pos[2]], [0.12, 0.55, 0.6], v.yaw, v.pitch, v.roll, [0.92, 0.28, 0.18], 8);
            } else if v.kind == VehicleKind::Helicopter {
                self.renderer.push_oriented_box([v.pos[0], v.pos[1] + 1.0, v.pos[2]], [2.8, 0.08, 0.2], time_sec * 16.0, 0.0, 0.0, [0.18, 0.20, 0.24], 8);
            }
        }

        // Entities (Wildlife + Islanders)
        for e in &self.world.entities {
            if !self.renderer.in_range(e.pos) {
                continue;
            }
            let (col, half) = match e.kind {
                EntityKind::Boar => ([0.42, 0.26, 0.18], [0.48, 0.42, 0.68]),
                EntityKind::Crab => ([0.92, 0.22, 0.16], [0.42, 0.25, 0.36]),
                EntityKind::Seagull => ([0.95, 0.96, 0.98], [0.45, 0.18, 0.32]),
                EntityKind::Shark => ([0.36, 0.44, 0.54], [0.55, 0.42, 1.35]),
                EntityKind::Fish => ([0.28, 0.78, 0.95], [0.22, 0.18, 0.38]),
                EntityKind::Deer => ([0.68, 0.50, 0.32], [0.42, 0.78, 0.72]),
                EntityKind::Wolf => ([0.48, 0.48, 0.52], [0.38, 0.48, 0.68]),
                EntityKind::Bear => ([0.32, 0.20, 0.12], [0.75, if e.funny_state == 2 { 1.35 } else { 0.85 }, 0.85]),
                EntityKind::IslanderWarrior => ([0.82, 0.20, 0.62], [0.42, 0.85, 0.32]),
                EntityKind::IslanderArcher => ([0.92, 0.48, 0.16], [0.40, 0.82, 0.30]),
                EntityKind::IslanderBlowgunner => ([0.22, 0.78, 0.36], [0.38, 0.80, 0.28]),
            };
            self.renderer.push_box([e.pos[0], e.pos[1] + half[1], e.pos[2]], half, col, 9);
            if e.pos[1] > -0.1 {
                self.renderer.push_blob_shadow(e.pos[0], e.pos[1], e.pos[2], half[0] * 1.1);
            }
        }

        // Fishing bobber
        if let Some(b) = self.world.fishing_bobber {
            let dip = if self.world.fishing_state == FishingState::Biting {
                -0.25 + (time_sec * 18.0).sin() * 0.18
            } else {
                (time_sec * 3.0).sin() * 0.06
            };
            self.renderer.push_box([b[0], b[1] + dip, b[2]], [0.18, 0.22, 0.18], [0.98, 0.22, 0.22], 15);
        }

        // Projectiles & Missiles
        for p in &self.world.projectiles {
            self.renderer.push_box(p.pos, [0.22, 0.22, 0.42], p.col, 10);
        }

        self.renderer.flush_batch(0, 0);

        // Unlit particles
        for (pos, _vel, col, _life) in &self.world.particles {
            self.renderer.push_box(*pos, [0.16, 0.16, 0.16], *col, 15);
        }
        self.renderer.flush_batch(0, 1);

        // Build mode green/red hologram preview
        if self.mode == GameMode::Playing && self.input.build_mode {
            let (pos, valid) = self.compute_build_placement();
            let yaw = if self.input.build_snap {
                (self.world.player_yaw / std::f32::consts::FRAC_PI_2).round()
                    * std::f32::consts::FRAC_PI_2
            } else {
                self.world.player_yaw
            };
            let half = if self.input.selected_build_key.contains("deer_blind") {
                [1.3, 2.2, 1.3]
            } else {
                [1.0, 0.8, 1.0]
            };
            self.renderer.push_hologram_box(pos, half, yaw, valid);
            self.renderer.flush_batch(0, 2);
        }

        self.renderer.end_frame(self.canvas_w as i32, self.canvas_h as i32);
    }

    fn emit_hud(&mut self) {
        let pinned = self
            .world
            .pinned_recipe
            .and_then(|rid| self.registry.recipe_view_by_id(rid, &self.world.inventory));
        let toasts = self.world.drain_toasts();
        let has_radar = self.world.has_radar_tower();
        let blips = if has_radar { self.world.radar_blips() } else { Vec::new() };
        let wep_name = self
            .world
            .equipped_weapon
            .and_then(|id| self.registry.items.get(id as usize))
            .map(|d| d.name.clone());
        let veh_kind = self
            .world
            .active_vehicle
            .and_then(|vid| self.world.vehicles.iter().find(|v| v.id == vid))
            .map(|v| format!("{:?}", v.kind));

        let json = serde_json::json!({
            "world_id": self.world.world_id,
            "hp": self.world.player_hp.round(),
            "hunger": self.world.player_hunger.round(),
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
            "pinned": pinned,
            "toasts": toasts,
            "has_radar": has_radar,
            "blips": blips,
            "shrines": self.world.shrines_activated,
            "crab_rave": self.world.is_crab_rave_active(),
            "preset": self.renderer.preset.as_str(),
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
                    eng.world.player_hp = (eng.world.player_hp + def.heal).min(100.0);
                    eng.world.player_hunger = (eng.world.player_hunger + def.hunger).min(100.0);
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
            if atk { eng.input.attack_pressed = true; }
            if interact { eng.input.interact_pressed = true; }
            eng.input.build_mode = build;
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
                66 => eng.input.build_mode = !eng.input.build_mode, // B
                71 => { eng.input.build_snap = !eng.input.build_snap; } // G snap toggle
                69 | 70 => eng.input.interact_pressed = true, // E / F
                82 => {
                    let eng = &mut *eng;
                    let max_p = eng.renderer.preset.max_particles();
                    eng.world.fishing_action(&eng.registry, max_p);
                } // R fish
                49 => eng.world.trigger_emote(1), // 1
                50 => eng.world.trigger_emote(2), // 2
                51 => eng.world.trigger_emote(3), // 3 Crab Rave
                52 => eng.world.trigger_emote(4), // 4
                53 => eng.world.trigger_emote(5), // 5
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
