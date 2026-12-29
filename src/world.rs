use crate::items::ItemRegistry;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntityKind {
    Boar,
    Crab,
    Seagull,
    Shark,
    Fish,
    Deer,
    Wolf,
    Bear,
    IslanderWarrior,
    IslanderArcher,
    IslanderBlowgunner,
    MegaCrabzilla,
    VolcanoTitan,
    IslanderWarlord,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entity {
    pub id: u32,
    pub kind: EntityKind,
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub hp: f32,
    pub max_hp: f32,
    pub hostile: bool,
    pub ai_timer: f32,
    pub attack_cd: f32,
    pub funny_state: u8,
    #[serde(default)]
    pub hurt_timer: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResourceKind {
    Tree,
    Rock,
    IronNode,
    CopperNode,
    BerryBush,
    Shrine,
    ScrapPile,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResourceNode {
    pub id: u32,
    pub kind: ResourceKind,
    pub pos: [f32; 3],
    pub hp: f32,
    #[serde(default)]
    pub activated: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlacedBuilding {
    pub id: u32,
    pub item_key: String,
    pub pos: [f32; 3],
    pub yaw: f32,
    pub hp: f32,
    pub is_deer_blind: bool,
    pub is_turret: bool,
    #[serde(default)]
    pub is_radar: bool,
    #[serde(default)]
    pub is_campfire: bool,
    #[serde(default)]
    pub turret_cd: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VehicleKind {
    Raft,
    Sailboat,
    Motorboat,
    Hovercraft,
    Helicopter,
    FighterJet,
    BananaJet,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Vehicle {
    pub id: u32,
    pub kind: VehicleKind,
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    #[serde(default)]
    pub roll: f32,
    pub hp: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TerrainEdit {
    pub x: f32,
    pub z: f32,
    pub radius: f32,
    pub depth: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Canoe {
    pub id: u32,
    pub pos: [f32; 3],
    pub target_x: f32,
    pub target_z: f32,
    pub landed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SupplyDrop {
    pub id: u32,
    pub pos: [f32; 3],
    pub landed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TreasureChest {
    pub id: u32,
    pub pos: [f32; 3],
    pub opened: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Projectile {
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub damage: f32,
    pub from_player: bool,
    pub explosive: bool,
    pub life: f32,
    pub col: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Weather {
    Clear,
    TropicalStorm,
    BloodMoon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FishingState {
    Idle,
    Waiting,
    Biting,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RadarBlip {
    pub dx: f32,
    pub dz: f32,
    pub kind: &'static str,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorldState {
    pub world_id: String,
    pub seed: u32,
    pub day: u32,
    pub time_of_day: f32,
    pub cutscene_seen: bool,
    pub islander_alert: f32,
    pub weather: Weather,
    pub player_pos: [f32; 3],
    pub player_yaw: f32,
    pub player_pitch: f32,
    pub player_hp: f32,
    pub player_hunger: f32,
    pub inventory: HashMap<u32, u16>,
    pub pinned_recipe: Option<u32>,
    pub active_vehicle: Option<u32>,
    pub resources: Vec<ResourceNode>,
    pub entities: Vec<Entity>,
    pub buildings: Vec<PlacedBuilding>,
    pub vehicles: Vec<Vehicle>,
    #[serde(default)]
    pub progression_tier: u8,
    #[serde(default)]
    pub equipped_weapon: Option<u32>,
    #[serde(default)]
    pub equipped_armor: Option<u32>,
    #[serde(default)]
    pub terrain_edits: Vec<TerrainEdit>,
    #[serde(default)]
    pub shrines_activated: u32,
    #[serde(default)]
    pub smoke_signal_active: bool,
    #[serde(default)]
    pub canoes: Vec<Canoe>,
    #[serde(default)]
    pub weather_timer: f32,
    #[serde(default)]
    pub lightning_flash: f32,
    #[serde(default)]
    pub boombox_timer: f32,
    #[serde(default)]
    pub raid_cooldown: f32,
    #[serde(default)]
    pub supply_drops: Vec<SupplyDrop>,
    #[serde(default)]
    pub supply_timer: f32,
    #[serde(default)]
    pub kill_combo: u32,
    #[serde(default)]
    pub combo_timer: f32,
    #[serde(default)]
    pub volcano_timer: f32,
    #[serde(default)]
    pub player_dead: bool,
    #[serde(default)]
    pub death_cause: String,
    #[serde(default)]
    pub deaths: u32,
    #[serde(default)]
    pub xp: u32,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub total_kills: u32,
    #[serde(default)]
    pub best_combo: u32,
    #[serde(default)]
    pub quest_stage: u32,
    #[serde(default)]
    pub quest_progress: u32,
    #[serde(default)]
    pub bosses_slain: u32,
    #[serde(default)]
    pub gold: u32,
    #[serde(default)]
    pub dmg_upgrade: u32,
    #[serde(default)]
    pub spd_upgrade: u32,
    #[serde(default)]
    pub hp_upgrade: u32,
    #[serde(default)]
    pub chests: Vec<TreasureChest>,
    #[serde(skip)]
    pub sfx_queue: Vec<&'static str>,
    #[serde(skip)]
    pub screen_shake: f32,
    #[serde(skip)]
    pub damage_flash: f32,
    #[serde(skip)]
    pub projectiles: Vec<Projectile>,
    #[serde(skip)]
    pub particles: Vec<([f32; 3], [f32; 3], [f32; 3], f32)>,
    #[serde(skip)]
    pub fishing_state: FishingState,
    #[serde(skip)]
    pub fishing_bobber: Option<[f32; 3]>,
    #[serde(skip)]
    pub fishing_timer: f32,
    #[serde(skip)]
    pub active_emote: u8,
    #[serde(skip)]
    pub emote_timer: f32,
    #[serde(skip)]
    pub toasts: Vec<String>,
    #[serde(skip)]
    pub rng_state: u32,
}

impl Default for FishingState {
    fn default() -> Self {
        Self::Idle
    }
}

impl WorldState {
    pub fn new(world_id: String, seed: u32) -> Self {
        let mut w = Self {
            world_id,
            seed,
            day: 1,
            time_of_day: 0.30,
            cutscene_seen: false,
            islander_alert: 0.0,
            weather: Weather::Clear,
            player_pos: [0.0, 3.2, 178.0],
            player_yaw: 0.0,
            player_pitch: -0.06,
            player_hp: 100.0,
            player_hunger: 100.0,
            inventory: HashMap::new(),
            pinned_recipe: None,
            active_vehicle: None,
            resources: Vec::new(),
            entities: Vec::new(),
            buildings: Vec::new(),
            vehicles: Vec::new(),
            progression_tier: 1,
            equipped_weapon: None,
            equipped_armor: None,
            terrain_edits: Vec::new(),
            shrines_activated: 0,
            smoke_signal_active: false,
            canoes: Vec::new(),
            weather_timer: 45.0,
            lightning_flash: 0.0,
            boombox_timer: 0.0,
            raid_cooldown: 25.0,
            supply_drops: Vec::new(),
            supply_timer: 22.0,
            kill_combo: 0,
            combo_timer: 0.0,
            volcano_timer: 14.0,
            player_dead: false,
            death_cause: String::new(),
            deaths: 0,
            xp: 0,
            level: 1,
            total_kills: 0,
            best_combo: 0,
            quest_stage: 0,
            quest_progress: 0,
            bosses_slain: 0,
            gold: 50,
            dmg_upgrade: 0,
            spd_upgrade: 0,
            hp_upgrade: 0,
            chests: Vec::new(),
            sfx_queue: Vec::new(),
            screen_shake: 0.0,
            damage_flash: 0.0,
            projectiles: Vec::new(),
            particles: Vec::new(),
            fishing_state: FishingState::Idle,
            fishing_bobber: None,
            fishing_timer: 0.0,
            active_emote: 0,
            emote_timer: 0.0,
            toasts: Vec::new(),
            rng_state: seed.max(1) ^ 0x9e3779b9,
        };
        w.populate_island();
        w
    }

    pub fn base_terrain_height(seed: u32, x: f32, z: f32) -> f32 {
        let s = (seed as f32) * 0.013;
        let ang = z.atan2(x);
        // 10x huge organic coastline radius (~220..340u) with natural bays & peninsulas
        let coast_r = 255.0
            + (ang * 3.0 + s).sin() * 42.0
            + (ang * 5.0 - s * 0.7).cos() * 24.0
            + (ang * 2.0 + 0.9).sin() * 28.0;
        let d = (x * x + z * z).sqrt();
        let island_mask = (1.0 - (d / coast_r)).clamp(-0.65, 1.0);

        // Rolling emerald hills + layered jungle ridges
        let macro_hills = ((x * 0.016 + s).sin() * (z * 0.016 - s).cos()) * 11.5
            + ((x * 0.038 - s).cos() * (z * 0.035 + s).sin()) * 5.2
            + ((x * 0.085).sin() * (z * 0.075).cos()) * 1.6;

        let mut h = island_mask * 12.5 + macro_hills * island_mask.max(0.0);

        // 1. Towering Northern Volcanic Peak & Sunken Caldera around (0, -135)
        let vx = x - 0.0;
        let vz = z + 135.0;
        let vd = (vx * vx + vz * vz).sqrt();
        if vd < 105.0 {
            let t = 1.0 - vd / 105.0;
            let cone = t * t * 44.0;
            let caldera = if vd < 22.0 { (1.0 - vd / 22.0) * 14.0 } else { 0.0 };
            h += cone - caldera;
        }

        // 2. Western Terraced Jungle Plateaus around (-125, 25)
        let px = x + 125.0;
        let pz = z - 25.0;
        let pd = (px * px + pz * pz).sqrt();
        if pd < 85.0 {
            let t = (1.0 - pd / 85.0).clamp(0.0, 1.0);
            let stepped = (t * 4.0).floor() * 3.8 + (t * 4.0).fract().powf(3.0) * 3.8;
            h += stepped;
        }

        // 3. Eastern Red Canyon Gorge carved around x ~ 105
        let cx = (x - 105.0 - (z * 0.025).sin() * 26.0).abs();
        if cx < 26.0 && z > -110.0 && z < 110.0 && island_mask > 0.15 {
            let cut = (1.0 - cx / 26.0).powf(1.6) * 13.5;
            h -= cut;
        }

        // 4. Offshore Twin Atolls & Sea Stacks
        for (ax, az, ar, ah) in [(265.0f32, 165.0f32, 42.0f32, 8.5f32), (-255.0, -135.0, 48.0, 12.0)] {
            let ad = ((x - ax).powi(2) + (z - az).powi(2)).sqrt();
            if ad < ar {
                let t = 1.0 - ad / ar;
                h = h.max(-2.6 + t * t * (ah + 2.6));
            }
        }

        // Smooth gentle oasis crescent beach near starter area (0, 165..200)
        let ox = x;
        let oz = z - 175.0;
        let od = (ox * ox + oz * oz).sqrt();
        if od < 42.0 {
            let blend = (1.0 - od / 42.0).clamp(0.0, 1.0);
            let target = ((196.0 - z) * 0.12).clamp(-1.8, 3.6);
            h = h * (1.0 - blend * 0.72) + target * (blend * 0.72);
        }

        h.max(-3.2)
    }

    pub fn building_bounds(b: &PlacedBuilding) -> (f32, f32, f32, f32, bool) {
        // Returns (half_x, half_z, top_y, height, is_walkable_deck)
        if b.item_key.contains("pier") || b.item_key.contains("dock") {
            (1.65, 2.85, b.pos[1] + 0.58, 0.75, true)
        } else if b.item_key.contains("foundation")
            || b.item_key.contains("helipad")
            || b.item_key.contains("runway")
            || b.item_key.contains("roof")
        {
            (1.55, 1.55, b.pos[1] + 0.65, 0.85, true)
        } else if b.is_deer_blind {
            (1.48, 1.48, b.pos[1] + 3.30, 3.4, true)
        } else if b.is_campfire {
            (0.85, 0.85, b.pos[1] + 0.45, 0.5, false)
        } else if b.is_turret {
            (0.95, 0.95, b.pos[1] + 1.55, 1.6, false)
        } else if b.is_radar {
            (0.85, 0.85, b.pos[1] + 3.6, 3.6, false)
        } else if b.item_key.contains("jump_pad") {
            (1.35, 1.35, b.pos[1] + 0.35, 0.4, true)
        } else if b.item_key.contains("tiki_disco") {
            (0.95, 0.95, b.pos[1] + 3.2, 3.2, false)
        } else if b.item_key.contains("cannon") {
            (1.15, 1.15, b.pos[1] + 1.25, 1.3, false)
        } else {
            // Walls, huts, bunkers, fences, crates
            (1.15, 1.15, b.pos[1] + 1.65, 1.7, true)
        }
    }

    pub fn check_jump_pad_launch(&self) -> bool {
        let px = self.player_pos[0];
        let py = self.player_pos[1] - 1.72;
        let pz = self.player_pos[2];
        self.buildings.iter().any(|b| {
            b.item_key.contains("jump_pad")
                && (b.pos[0] - px).abs() < 1.55
                && (b.pos[2] - pz).abs() < 1.55
                && (py - (b.pos[1] + 0.35)).abs() < 0.95
        })
    }

    pub fn spawn_supply_drop(&mut self) {
        let ox = self.player_pos[0] + (self.rng_next() - 0.5) * 48.0;
        let oz = self.player_pos[2] + (self.rng_next() - 0.5) * 48.0;
        let id = (self.supply_drops.len() as u32) + 1;
        self.supply_drops.push(SupplyDrop {
            id,
            pos: [ox.clamp(-240.0, 240.0), 68.0, oz.clamp(-240.0, 240.0)],
            landed: false,
        });
        self.push_toast("🪂 GOLDEN SUPPLY DROP INCOMING!");
    }

    pub fn max_player_hp(&self) -> f32 {
        100.0 + (self.level.saturating_sub(1) as f32) * 10.0 + (self.hp_upgrade as f32) * 35.0
    }

    pub fn level_damage_mult(&self) -> f32 {
        1.0 + (self.level.saturating_sub(1) as f32) * 0.12 + (self.dmg_upgrade as f32) * 0.25
    }

    pub fn speed_mult(&self) -> f32 {
        1.0 + (self.spd_upgrade as f32) * 0.18
    }

    pub fn play_sfx(&mut self, name: &'static str) {
        if self.sfx_queue.len() < 8 {
            self.sfx_queue.push(name);
        }
    }

    pub fn drain_sfx(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.sfx_queue)
    }

    pub fn xp_for_next_level(&self) -> u32 {
        100 + self.level * 65
    }

    pub fn grant_xp(&mut self, amount: u32) {
        self.xp += amount;
        while self.xp >= self.xp_for_next_level() {
            self.xp -= self.xp_for_next_level();
            self.level += 1;
            self.gold += 40;
            self.player_hp = self.max_player_hp();
            self.play_sfx("levelup");
            self.push_toast(format!("⭐ LEVEL {}! +10 Max HP, +12% DMG & +40 Gold!", self.level));
        }
    }

    pub fn current_quest_info(&self) -> (&'static str, u32, u32) {
        match self.quest_stage {
            0 => ("Chop Palm Trees for Driftwood", self.quest_progress, 6),
            1 => ("Hunt 2 Wild Animals", self.quest_progress, 2),
            2 => ("Build 2 Structures at Oasis", self.quest_progress, 2),
            3 => ("Open a Pirate Treasure Chest", self.quest_progress, 1),
            4 => ("Catch a Fish or Open Supply Drop", self.quest_progress, 1),
            5 => ("Buy an Upgrade in Oasis Shop", self.quest_progress, 1),
            6 => ("Awaken a Secret Islander Shrine", self.quest_progress, 1),
            7 => ("Defeat MEGA CRABZILLA Boss", self.quest_progress, 1),
            8 => ("Climb Volcano & Slay VOLCANO TITAN", self.quest_progress, 1),
            _ => ("Rule the Island & Survive Raids!", self.total_kills, 999),
        }
    }

    pub fn advance_quest(&mut self, stage: u32, delta: u32, registry: &ItemRegistry) {
        if self.quest_stage != stage {
            return;
        }
        self.quest_progress += delta;
        let (_title, prog, goal) = self.current_quest_info();
        if prog >= goal {
            self.quest_stage += 1;
            self.quest_progress = 0;
            self.play_sfx("quest");
            match stage {
                0 => {
                    self.grant_xp(110);
                    self.gold += 60;
                    let id = registry.id_of("honed_stone_axe");
                    *self.inventory.entry(id).or_insert(0) += 1;
                    self.equipped_weapon = Some(id);
                    self.push_toast("🏆 QUEST DONE! +60 Gold & Honed Stone Axe!");
                }
                1 => {
                    self.grant_xp(160);
                    self.gold += 80;
                    let id = registry.id_of("feast_boar");
                    *self.inventory.entry(id).or_insert(0) += 3;
                    self.push_toast("🏆 QUEST DONE! +80 Gold & 3× Oasis Feast!");
                }
                2 => {
                    self.grant_xp(200);
                    self.gold += 100;
                    for (k, c) in [("electronics", 4), ("iron_ingot", 4)] {
                        let id = registry.id_of(k);
                        *self.inventory.entry(id).or_insert(0) += c;
                    }
                    self.push_toast("🏆 QUEST DONE! +100 Gold & Turret Parts!");
                }
                3 => {
                    self.grant_xp(220);
                    self.gold += 120;
                    let id = registry.id_of("special_coconut_cannon");
                    *self.inventory.entry(id).or_insert(0) += 1;
                    self.equipped_weapon = Some(id);
                    self.push_toast("🏆 QUEST DONE! +120 Gold & Equipped Coconut Cannon!");
                }
                4 => {
                    self.grant_xp(260);
                    self.gold += 140;
                    let id = registry.id_of("special_tiki_staff");
                    *self.inventory.entry(id).or_insert(0) += 1;
                    self.equipped_weapon = Some(id);
                    self.push_toast("🏆 QUEST DONE! +140 Gold & Plasma Tiki Staff!");
                }
                5 => {
                    self.grant_xp(280);
                    self.gold += 150;
                    let id = registry.id_of("special_shark_minigun");
                    *self.inventory.entry(id).or_insert(0) += 1;
                    self.push_toast("🏆 QUEST DONE! Unlocked Shark-Tooth Minigun!");
                }
                6 => {
                    self.grant_xp(420);
                    self.gold += 200;
                    let id = registry.id_of("tactical_steel_chestplate");
                    *self.inventory.entry(id).or_insert(0) += 1;
                    self.equipped_armor = Some(id);
                    self.push_toast("🏆 QUEST DONE! +200 Gold & Steel Armor!");
                }
                7 => {
                    self.grant_xp(650);
                    self.gold += 350;
                    let id = registry.id_of("special_banana_launcher");
                    *self.inventory.entry(id).or_insert(0) += 1;
                    self.equipped_weapon = Some(id);
                    self.push_toast("🏆 CRABZILLA QUEST DONE! Equipped Banana Launcher!");
                }
                8 => {
                    self.grant_xp(1200);
                    self.gold += 750;
                    let id = registry.id_of("vehicle_banana_jet");
                    *self.inventory.entry(id).or_insert(0) += 1;
                    self.push_toast("👑 ISLAND CONQUERED! Golden Banana Jet + 750 Gold!");
                }
                _ => {}
            }
        }
    }

    pub fn spawn_volcano_titan(&mut self) {
        let x = self.player_pos[0] + self.player_yaw.sin() * 24.0;
        let z = self.player_pos[2] - self.player_yaw.cos() * 24.0;
        let y = self.terrain_height(x, z).max(0.5);
        let id = (self.entities.len() as u32) + 950;
        self.entities.push(Entity {
            id,
            kind: EntityKind::VolcanoTitan,
            pos: [x, y, z],
            vel: [0.0; 3],
            hp: 1400.0,
            max_hp: 1400.0,
            hostile: true,
            ai_timer: 0.4,
            attack_cd: 1.0,
            funny_state: 0,
            hurt_timer: 0.0,
        });
        self.screen_shake = 0.7;
        self.play_sfx("explosion");
        self.push_toast("🌋 VOLCANO TITAN AWAKENS!! (1,400 HP)");
    }

    pub fn count_food_items(&self, registry: &ItemRegistry) -> u16 {
        self.inventory
            .iter()
            .filter_map(|(&id, &cnt)| {
                let def = registry.items.get(id as usize)?;
                if cnt > 0 && (def.heal > 0.0 || def.hunger > 0.0) {
                    Some(cnt)
                } else {
                    None
                }
            })
            .sum()
    }

    pub fn eat_best_food(&mut self, registry: &ItemRegistry) -> bool {
        let best = self
            .inventory
            .iter()
            .filter_map(|(&id, &cnt)| {
                if cnt == 0 { return None; }
                let def = registry.items.get(id as usize)?;
                if def.heal > 0.0 || def.hunger > 0.0 {
                    Some((id, def.heal + def.hunger * 0.5, def.heal, def.hunger, def.name.clone()))
                } else {
                    None
                }
            })
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));

        if let Some((id, _, heal, hung, name)) = best {
            if let Some(c) = self.inventory.get_mut(&id) {
                *c -= 1;
            }
            let max_hp = self.max_player_hp();
            self.player_hp = (self.player_hp + heal).min(max_hp);
            self.player_hunger = (self.player_hunger + hung).min(100.0);
            self.play_sfx("quest");
            self.push_toast(format!("🍖 Ate {} (+{} HP, +{} Food)", name, heal as i32, hung as i32));
            return true;
        }
        self.push_toast("No food in bag! Forage berries or hunt!");
        false
    }

    pub fn apply_player_damage(&mut self, amount: f32, cause: &str) {
        if self.player_dead || amount <= 0.0 {
            return;
        }
        self.player_hp = (self.player_hp - amount).max(0.0);
        self.damage_flash = 0.65;
        self.screen_shake = (self.screen_shake + 0.25).min(0.6);
        self.play_sfx("hurt");
        if self.player_hp <= 0.0 {
            self.player_dead = true;
            self.deaths += 1;
            self.death_cause = cause.to_string();
            self.active_vehicle = None;
            self.kill_combo = 0;
            self.push_toast(format!("💀 You were defeated by {}!", cause));
        }
    }

    pub fn respawn_player(&mut self) {
        self.player_dead = false;
        self.death_cause.clear();
        self.player_hp = self.max_player_hp();
        self.player_hunger = 100.0;
        let hy = self.terrain_height(0.0, 178.0).max(0.5) + 1.8;
        self.player_pos = [0.0, hy, 178.0];
        self.player_yaw = 0.0;
        self.player_pitch = -0.06;
        self.push_toast("🏝️ Respawned at Oasis Camp!");
    }

    pub fn spawn_crabzilla(&mut self) {
        let x = self.player_pos[0] + 18.0;
        let z = self.player_pos[2] + 14.0;
        let y = self.terrain_height(x, z).max(0.2);
        let id = (self.entities.len() as u32) + 900;
        self.entities.push(Entity {
            id,
            kind: EntityKind::MegaCrabzilla,
            pos: [x, y, z],
            vel: [0.0; 3],
            hp: 950.0,
            max_hp: 950.0,
            hostile: true,
            ai_timer: 0.4,
            attack_cd: 0.8,
            funny_state: 2,
            hurt_timer: 0.0,
        });
        self.push_toast("👑 MEGA CRABZILLA HAS AWOKEN!! (950 HP)");
    }

    pub fn launch_firework(&mut self, max_particles: usize) {
        let x = self.player_pos[0] + self.player_yaw.sin() * 8.0;
        let z = self.player_pos[2] - self.player_yaw.cos() * 8.0;
        let burst = [x, self.player_pos[1] + 14.0, z];
        let colors = [
            [1.0, 0.25, 0.55],
            [0.25, 0.95, 1.0],
            [1.0, 0.88, 0.18],
            [0.55, 1.0, 0.30],
        ];
        for c in colors {
            self.spawn_particles(burst, c, 9, 10.5, max_particles);
        }
        self.push_toast("🎆 PARTY FIREWORKS!");
    }

    pub fn resolve_player_collisions(&self, pos: &mut [f32; 3], prev_y: f32) -> f32 {
        let pr = 0.55; // player capsule radius
        let eye_h = 1.72;
        let feet_y = pos[1] - eye_h;
        let prev_feet_y = prev_y - eye_h;
        let mut ground = self.terrain_height(pos[0], pos[2]) + eye_h;

        // 1. Buildings: solid AABB push-out + walkable tops (piers, docks, foundations, deer blinds!)
        for b in &self.buildings {
            if b.is_campfire {
                continue;
            }
            let (hx, hz, top_y, _h, walkable) = Self::building_bounds(b);
            // Transform player into building's local rotated XZ space
            let dx = pos[0] - b.pos[0];
            let dz = pos[2] - b.pos[2];
            let (sy, cy) = (-b.yaw).sin_cos();
            let lx = dx * cy + dz * sy;
            let lz = -dx * sy + dz * cy;

            // Deer Blind front ladder climb assist
            if b.is_deer_blind && lx.abs() < 0.85 && lz > hz - 0.3 && lz < hz + 0.95 {
                let climb_target = (b.pos[1] + 3.32) + eye_h;
                if climb_target > ground {
                    ground = (pos[1] + 0.25).min(climb_target);
                }
                continue;
            }

            let ex = hx + pr;
            let ez = hz + pr;
            if lx.abs() < ex && lz.abs() < ez {
                let step_allow = if walkable { 1.15 } else { 0.45 };
                if prev_feet_y >= top_y - step_allow || feet_y >= top_y - step_allow {
                    // Stand smoothly ON TOP of pier / dock / foundation / deer blind / wall!
                    let deck_eye = top_y + eye_h;
                    if deck_eye > ground {
                        ground = deck_eye;
                    }
                } else {
                    // Solid horizontal wall push-out!
                    let pen_x = ex - lx.abs();
                    let pen_z = ez - lz.abs();
                    let (push_lx, push_lz) = if pen_x < pen_z {
                        (if lx >= 0.0 { pen_x } else { -pen_x }, 0.0)
                    } else {
                        (0.0, if lz >= 0.0 { pen_z } else { -pen_z })
                    };
                    // Rotate push vector back to world XZ
                    let (wy_s, wy_c) = b.yaw.sin_cos();
                    pos[0] += push_lx * wy_c + push_lz * wy_s;
                    pos[2] += -push_lx * wy_s + push_lz * wy_c;
                }
            }
        }

        // 2. Resource Nodes: solid cylinder push-out (trees, rocks, ore, shrines)
        for r in &self.resources {
            let rad = match r.kind {
                ResourceKind::Tree => 0.42,
                ResourceKind::Rock | ResourceKind::IronNode | ResourceKind::CopperNode => 0.92,
                ResourceKind::Shrine => 1.65,
                ResourceKind::ScrapPile => 0.72,
                ResourceKind::BerryBush => 0.0, // Walkable bushes
            };
            if rad <= 0.0 {
                continue;
            }
            let dx = pos[0] - r.pos[0];
            let dz = pos[2] - r.pos[2];
            let min_d = rad + pr;
            let d2 = dx * dx + dz * dz;
            if d2 < min_d * min_d && d2 > 0.0001 {
                let d = d2.sqrt();
                let push = min_d - d;
                pos[0] += (dx / d) * push;
                pos[2] += (dz / d) * push;
            }
        }

        // 3. Water buoyancy (swim at surface if not standing on pier/dock/terrain)
        let swim_eye = 0.85;
        if ground < swim_eye {
            ground = swim_eye;
        }
        ground
    }

    pub fn terrain_height(&self, x: f32, z: f32) -> f32 {
        let mut h = Self::base_terrain_height(self.seed, x, z);
        for e in &self.terrain_edits {
            let dx = x - e.x;
            let dz = z - e.z;
            let d2 = dx * dx + dz * dz;
            let r2 = e.radius * e.radius;
            if d2 < r2 {
                let falloff = 1.0 - (d2 / r2);
                h -= e.depth * falloff;
            }
        }
        h.max(-2.8)
    }

    pub fn push_toast(&mut self, msg: impl Into<String>) {
        if self.toasts.len() >= 8 {
            self.toasts.remove(0);
        }
        self.toasts.push(msg.into());
    }

    pub fn drain_toasts(&mut self) -> Vec<String> {
        std::mem::take(&mut self.toasts)
    }

    fn rng_next(&mut self) -> f32 {
        if self.rng_state == 0 {
            self.rng_state = self.seed.max(1);
        }
        self.rng_state = self.rng_state.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.rng_state >> 8) as f32) / 16777216.0
    }

    fn rng(state: &mut u32) -> f32 {
        *state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        ((*state >> 8) as f32) / 16777216.0
    }

    pub fn spawn_particles(&mut self, origin: [f32; 3], col: [f32; 3], count: usize, speed: f32, max_particles: usize) {
        for _ in 0..count {
            if self.particles.len() >= max_particles {
                break;
            }
            let vx = (self.rng_next() - 0.5) * speed * 2.0;
            let vy = (self.rng_next() * 0.8 + 0.35) * speed;
            let vz = (self.rng_next() - 0.5) * speed * 2.0;
            let life = 0.45 + self.rng_next() * 0.65;
            self.particles.push((origin, [vx, vy, vz], col, life));
        }
    }

    fn populate_island(&mut self) {
        let mut s = self.seed.max(1);

        // Starter Oasis Camp on the southern golden beach (z ~ 160..198)
        self.buildings.push(PlacedBuilding {
            id: 1,
            item_key: "build_thatch_campfire".into(),
            pos: [2.0, Self::base_terrain_height(self.seed, 2.0, 172.0) + 0.12, 172.0],
            yaw: 0.0,
            hp: 150.0,
            is_deer_blind: false,
            is_turret: false,
            is_radar: false,
            is_campfire: true,
            turret_cd: 0.0,
        });
        // Starter Thatch Hut
        self.buildings.push(PlacedBuilding {
            id: 2,
            item_key: "build_thatch_foundation".into(),
            pos: [-9.0, Self::base_terrain_height(self.seed, -9.0, 166.0) + 0.1, 166.0],
            yaw: 0.25,
            hp: 180.0,
            is_deer_blind: false,
            is_turret: false,
            is_radar: false,
            is_campfire: false,
            turret_cd: 0.0,
        });
        // Starter Elevated Deer Blind overlooking the oasis
        self.buildings.push(PlacedBuilding {
            id: 3,
            item_key: "build_wood_deer_blind".into(),
            pos: [-2.0, Self::base_terrain_height(self.seed, -2.0, 158.0) + 0.05, 158.0],
            yaw: 0.0,
            hp: 240.0,
            is_deer_blind: true,
            is_turret: false,
            is_radar: false,
            is_campfire: false,
            turret_cd: 0.0,
        });
        // Starter Walkable Wooden Pier jutting out over the turquoise ocean!
        self.buildings.push(PlacedBuilding {
            id: 4,
            item_key: "build_wood_pier".into(),
            pos: [12.0, -0.05, 196.0],
            yaw: 0.0,
            hp: 200.0,
            is_deer_blind: false,
            is_turret: false,
            is_radar: false,
            is_campfire: false,
            turret_cd: 0.0,
        });
        self.buildings.push(PlacedBuilding {
            id: 5,
            item_key: "build_wood_pier".into(),
            pos: [12.0, -0.05, 201.6],
            yaw: 0.0,
            hp: 200.0,
            is_deer_blind: false,
            is_turret: false,
            is_radar: false,
            is_campfire: false,
            turret_cd: 0.0,
        });

        // 8 Hidden Pirate Treasure Chests across the oasis, canyon, plane wreck, atolls & volcano!
        let chest_locs = [
            [-22.0, 178.0],   // Oasis West Cove (easy starter discovery!)
            [28.0, 162.0],    // Oasis East Ridge
            [-120.0, 32.0],   // Crashed Cargo Plane Plateau
            [106.0, 18.0],    // Red Canyon Floor
            [8.0, -110.0],    // Volcano Approach
            [262.0, 162.0],   // Eastern Atoll
            [-252.0, -132.0], // Western Atoll
            [-48.0, 126.0],   // Jungle Shrine Overlook
        ];
        for (i, [cx, cz]) in chest_locs.iter().enumerate() {
            self.chests.push(TreasureChest {
                id: (i + 1) as u32,
                pos: [*cx, Self::base_terrain_height(self.seed, *cx, *cz).max(0.2) + 0.38, *cz],
                opened: false,
            });
        }

        // 5 Ancient Islander Shrines across the giant island biomes
        let shrine_locs = [
            [0.0, -135.0],    // Volcano caldera rim
            [-125.0, 25.0],   // Western jungle plateau
            [115.0, 10.0],    // Eastern red canyon
            [-45.0, 130.0],   // Oasis overlook
            [265.0, 165.0],   // Offshore Eastern Atoll
        ];
        for (idx, [sx, sz]) in shrine_locs.iter().enumerate() {
            self.resources.push(ResourceNode {
                id: (idx + 1) as u32,
                kind: ResourceKind::Shrine,
                pos: [*sx, Self::base_terrain_height(self.seed, *sx, *sz) + 1.0, *sz],
                hp: 999.0,
                activated: false,
            });
        }

        let mut rid = 10u32;
        // Lush dense tropical palm grove, berry thickets, boulders & scrap around the starter oasis!
        for _ in 0..95 {
            let x = (Self::rng(&mut s) - 0.5) * 130.0;
            let z = 115.0 + Self::rng(&mut s) * 78.0;
            // Keep immediate camp clearing open around campfire, hut, deer blind & pier
            if ((x - 2.0).abs() < 6.5 && (z - 172.0).abs() < 6.5)
                || ((x + 9.0).abs() < 5.0 && (z - 166.0).abs() < 5.0)
                || ((x + 2.0).abs() < 5.0 && (z - 158.0).abs() < 5.0)
                || ((x - 12.0).abs() < 5.0 && z > 190.0)
            {
                continue;
            }
            let y = Self::base_terrain_height(self.seed, x, z);
            if y < 0.35 {
                continue;
            }
            let r = Self::rng(&mut s);
            let kind = if r < 0.56 {
                ResourceKind::Tree
            } else if r < 0.74 {
                ResourceKind::BerryBush
            } else if r < 0.88 {
                ResourceKind::Rock
            } else if r < 0.94 {
                ResourceKind::ScrapPile
            } else {
                ResourceKind::IronNode
            };
            self.resources.push(ResourceNode { id: rid, kind, pos: [x, y, z], hp: 45.0, activated: false });
            rid += 1;
        }

        // 1,400+ resources distributed uniformly by area across the entire 10x island & atolls!
        for _ in 0..1450 {
            let angle = Self::rng(&mut s) * std::f32::consts::TAU;
            let dist = Self::rng(&mut s).sqrt() * 290.0;
            let x = angle.cos() * dist;
            let z = angle.sin() * dist;
            if (x - 2.0).abs() < 12.0 && (z - 172.0).abs() < 12.0 {
                continue;
            }
            let y = Self::base_terrain_height(self.seed, x, z);
            if y < 0.40 || y > 36.0 {
                continue;
            }
            let r = Self::rng(&mut s);
            let kind = if r < 0.52 {
                ResourceKind::Tree
            } else if r < 0.70 {
                ResourceKind::Rock
            } else if r < 0.83 {
                ResourceKind::BerryBush
            } else if r < 0.90 {
                ResourceKind::IronNode
            } else if r < 0.95 {
                ResourceKind::CopperNode
            } else {
                ResourceKind::ScrapPile
            };
            self.resources.push(ResourceNode {
                id: rid,
                kind,
                pos: [x, y, z],
                hp: if kind == ResourceKind::Tree { 40.0 } else { 55.0 },
                activated: false,
            });
            rid += 1;
        }

        // 180 lively wildlife entities across all biomes + starter oasis!
        let kinds = [
            EntityKind::Boar,
            EntityKind::Crab,
            EntityKind::Seagull,
            EntityKind::Deer,
            EntityKind::Wolf,
            EntityKind::Bear,
            EntityKind::Shark,
            EntityKind::Fish,
        ];
        for i in 0..180 {
            let kind = kinds[i % kinds.len()];
            let (x, z) = if i < 32 {
                let ox = (Self::rng(&mut s) - 0.5) * 95.0;
                let oz = match kind {
                    EntityKind::Shark => 216.0 + Self::rng(&mut s) * 24.0,
                    EntityKind::Fish => 196.0 + Self::rng(&mut s) * 18.0,
                    EntityKind::Crab => 176.0 + Self::rng(&mut s) * 18.0,
                    _ => 118.0 + Self::rng(&mut s) * 62.0,
                };
                (ox, oz)
            } else {
                let angle = Self::rng(&mut s) * std::f32::consts::TAU;
                let dist = match kind {
                    EntityKind::Shark => 265.0 + Self::rng(&mut s) * 45.0,
                    EntityKind::Fish => 235.0 + Self::rng(&mut s) * 28.0,
                    EntityKind::Crab => 195.0 + Self::rng(&mut s) * 40.0,
                    _ => 14.0 + Self::rng(&mut s).sqrt() * 235.0,
                };
                (angle.cos() * dist, angle.sin() * dist)
            };
            let y = match kind {
                EntityKind::Seagull => 9.5 + Self::rng(&mut s) * 6.5,
                EntityKind::Shark => -0.35,
                EntityKind::Fish => -0.55,
                _ => Self::base_terrain_height(self.seed, x, z).max(0.2),
            };
            let max_hp = match kind {
                EntityKind::Bear => 240.0,
                EntityKind::Shark => 260.0,
                EntityKind::Wolf => 125.0,
                EntityKind::Boar => 115.0,
                EntityKind::Deer => 95.0,
                EntityKind::Crab => 70.0,
                EntityKind::Seagull => 55.0,
                EntityKind::Fish => 40.0,
                _ => 150.0,
            };
            self.entities.push(Entity {
                id: (i + 1) as u32,
                kind,
                pos: [x, y, z],
                vel: [0.0; 3],
                hp: max_hp,
                max_hp,
                hostile: matches!(kind, EntityKind::Wolf | EntityKind::Bear | EntityKind::Shark),
                ai_timer: Self::rng(&mut s) * 3.5,
                attack_cd: 0.5,
                funny_state: 0,
                hurt_timer: 0.0,
            });
        }
    }

    pub fn is_player_stealthed(&self) -> bool {
        self.buildings.iter().any(|b| {
            b.is_deer_blind
                && (b.pos[0] - self.player_pos[0]).abs() < 2.8
                && (b.pos[2] - self.player_pos[2]).abs() < 2.8
                && (self.player_pos[1] - b.pos[1]).abs() < 4.8
        })
    }

    pub fn has_radar_tower(&self) -> bool {
        self.buildings.iter().any(|b| b.is_radar)
    }

    pub fn radar_blips(&self) -> Vec<RadarBlip> {
        let px = self.player_pos[0];
        let pz = self.player_pos[2];
        let range = if self.has_radar_tower() { 180.0f32 } else { 105.0f32 };
        let r2 = range * range;
        let mut blips = Vec::new();
        for e in &self.entities {
            let dx = e.pos[0] - px;
            let dz = e.pos[2] - pz;
            let is_boss = matches!(e.kind, EntityKind::MegaCrabzilla | EntityKind::VolcanoTitan | EntityKind::IslanderWarlord);
            if is_boss || dx * dx + dz * dz < r2 {
                let kind = if is_boss {
                    "boss"
                } else if matches!(
                    e.kind,
                    EntityKind::IslanderWarrior | EntityKind::IslanderArcher | EntityKind::IslanderBlowgunner
                ) {
                    "islander"
                } else if e.hostile {
                    "hostile"
                } else {
                    "wildlife"
                };
                blips.push(RadarBlip { dx, dz, kind });
            }
        }
        for r in &self.resources {
            if r.kind == ResourceKind::Shrine {
                blips.push(RadarBlip {
                    dx: r.pos[0] - px,
                    dz: r.pos[2] - pz,
                    kind: "shrine",
                });
            }
        }
        for v in &self.vehicles {
            blips.push(RadarBlip {
                dx: v.pos[0] - px,
                dz: v.pos[2] - pz,
                kind: "vehicle",
            });
        }
        for sd in &self.supply_drops {
            blips.push(RadarBlip {
                dx: sd.pos[0] - px,
                dz: sd.pos[2] - pz,
                kind: "drop",
            });
        }
        for ch in &self.chests {
            if !ch.opened {
                blips.push(RadarBlip {
                    dx: ch.pos[0] - px,
                    dz: ch.pos[2] - pz,
                    kind: "chest",
                });
            }
        }
        blips
    }

    pub fn trigger_emote(&mut self, emote_id: u8) {
        self.active_emote = emote_id;
        self.emote_timer = 4.5;
        let label = match emote_id {
            1 => "🕺 Oasis Shuffle!",
            2 => "👋 Castaway Wave!",
            3 => "🦀 CRAB RAVE!",
            4 => "🎸 Driftwood Air Guitar!",
            5 => "🤸 Sand Backflip!",
            _ => "",
        };
        if !label.is_empty() {
            self.push_toast(label);
        }
    }

    pub fn is_crab_rave_active(&self) -> bool {
        self.active_emote == 3
            || self.boombox_timer > 0.0
            || self.buildings.iter().any(|b| b.item_key.contains("tiki_disco"))
    }

    pub fn fishing_action(&mut self, registry: &ItemRegistry, max_particles: usize) -> String {
        match self.fishing_state {
            FishingState::Idle => {
                let bx = self.player_pos[0] + self.player_yaw.sin() * 8.0;
                let bz = self.player_pos[2] - self.player_yaw.cos() * 8.0;
                let th = self.terrain_height(bx, bz);
                if th > 0.6 {
                    let msg = "Cast toward the ocean shoreline!".to_string();
                    self.push_toast(msg.clone());
                    return msg;
                }
                self.fishing_bobber = Some([bx, -0.35, bz]);
                self.fishing_state = FishingState::Waiting;
                self.fishing_timer = 2.0 + self.rng_next() * 3.0;
                self.spawn_particles([bx, -0.2, bz], [0.75, 0.92, 1.0], 8, 3.2, max_particles);
                let msg = "🎣 Line cast! Wait for splash...".to_string();
                self.push_toast(msg.clone());
                msg
            }
            FishingState::Waiting => {
                self.fishing_state = FishingState::Idle;
                self.fishing_bobber = None;
                let msg = "Reeled in too early!".to_string();
                self.push_toast(msg.clone());
                msg
            }
            FishingState::Biting => {
                let bob = self.fishing_bobber.unwrap_or(self.player_pos);
                self.fishing_state = FishingState::Idle;
                self.fishing_bobber = None;
                let keys = ItemRegistry::raw_fish_keys();
                let idx = (self.rng_next() * keys.len() as f32) as usize % keys.len();
                let key = keys[idx];
                let id = registry.id_of(key);
                *self.inventory.entry(id).or_insert(0) += 1;
                let fname = registry
                    .items
                    .get(id as usize)
                    .map(|d| d.name.clone())
                    .unwrap_or_else(|| key.to_string());
                self.spawn_particles(bob, [0.4, 0.85, 1.0], 14, 4.5, max_particles);
                self.grant_xp(35);
                self.gold += 25;
                self.play_sfx("fish");
                self.advance_quest(4, 1, registry);
                let msg = format!("🐟 Caught {}! (+35 XP, +25 Gold)", fname);
                self.push_toast(msg.clone());
                msg
            }
        }
    }

    pub fn armor_defense(&self, registry: &ItemRegistry) -> f32 {
        self.equipped_armor
            .and_then(|id| registry.items.get(id as usize))
            .map(|d| d.defense)
            .unwrap_or(0.0)
    }

    pub fn step(&mut self, dt: f32, registry: &ItemRegistry, max_particles: usize) {
        self.time_of_day += dt * 0.008;
        if self.time_of_day >= 1.0 {
            self.time_of_day -= 1.0;
            self.day += 1;
            self.push_toast(format!("☀️ Day {}", self.day));
            if self.day >= 4 || self.shrines_activated >= 1 || self.smoke_signal_active {
                self.islander_alert = (self.islander_alert + 0.3).min(1.0);
                self.spawn_canoe_raid();
            }
        }

        // Dynamic Weather Events
        self.weather_timer -= dt;
        self.lightning_flash = (self.lightning_flash - dt * 3.0).max(0.0);
        if self.weather_timer <= 0.0 {
            let r = self.rng_next();
            let is_night = (self.time_of_day * std::f32::consts::TAU).sin() < 0.0;
            self.weather = if self.day >= 4 && is_night && r < 0.45 {
                self.push_toast("🌕 Blood Moon rises!");
                Weather::BloodMoon
            } else if r < 0.32 {
                self.push_toast("⛈️ Tropical Storm rolling in!");
                Weather::TropicalStorm
            } else {
                Weather::Clear
            };
            self.weather_timer = 38.0 + self.rng_next() * 35.0;
        }
        if self.weather == Weather::TropicalStorm {
            if self.rng_next() < dt * 0.16 {
                self.lightning_flash = 0.75;
            }
            if self.particles.len() < max_particles {
                let rx = self.player_pos[0] + (self.rng_next() - 0.5) * 32.0;
                let rz = self.player_pos[2] + (self.rng_next() - 0.5) * 32.0;
                self.particles.push(([rx, self.player_pos[1] + 14.0, rz], [1.2, -22.0, 0.5], [0.68, 0.82, 0.96], 0.8));
            }
        }

        // Screen shake & damage vignette decay
        self.screen_shake = (self.screen_shake - dt * 1.8).max(0.0);
        self.damage_flash = (self.damage_flash - dt * 2.2).max(0.0);

        // Emote & Boombox timers
        if self.emote_timer > 0.0 {
            self.emote_timer -= dt;
            if self.emote_timer <= 0.0 {
                self.active_emote = 0;
            }
        }
        if self.boombox_timer > 0.0 {
            self.boombox_timer = (self.boombox_timer - dt).max(0.0);
        }

        // Survival stats + Campfire / Tiki Disco healing aura
        self.player_hunger = (self.player_hunger - dt * 0.14).max(0.0);
        if self.player_hunger <= 0.0 {
            self.apply_player_damage(dt * 1.2, "Starvation");
        }
        let max_hp = self.max_player_hp();
        let near_heal = self.buildings.iter().any(|b| {
            (b.is_campfire || b.item_key.contains("tiki_disco"))
                && (b.pos[0] - self.player_pos[0]).powi(2) + (b.pos[2] - self.player_pos[2]).powi(2) < 100.0
        });
        if near_heal && !self.player_dead && self.player_hp < max_hp {
            self.player_hp = (self.player_hp + dt * 5.0).min(max_hp);
        }

        // Killstreak combo timer
        if self.combo_timer > 0.0 {
            self.combo_timer -= dt;
            if self.combo_timer <= 0.0 {
                self.kill_combo = 0;
            }
        }

        // Parachuting Golden Supply Drops!
        self.supply_timer -= dt;
        if self.supply_timer <= 0.0 && self.supply_drops.len() < 3 {
            self.spawn_supply_drop();
            self.supply_timer = 58.0;
        }
        for sd in &mut self.supply_drops {
            if !sd.landed {
                sd.pos[1] -= 9.5 * dt;
                let th = Self::base_terrain_height(self.seed, sd.pos[0], sd.pos[2]).max(0.2);
                if sd.pos[1] <= th + 0.6 {
                    sd.pos[1] = th + 0.6;
                    sd.landed = true;
                }
            }
        }

        // Northern Volcano periodic lava meteor eruptions!
        self.volcano_timer -= dt;
        if self.volcano_timer <= 0.0 {
            self.volcano_timer = if self.weather == Weather::Clear { 18.0 } else { 5.5 };
            let vx = (self.rng_next() - 0.5) * 32.0;
            let vy = 24.0 + self.rng_next() * 12.0;
            let vz = (self.rng_next() - 0.5) * 32.0;
            self.projectiles.push(Projectile {
                pos: [0.0, 38.0, -135.0],
                vel: [vx, vy, vz],
                damage: 45.0,
                from_player: false,
                explosive: true,
                life: 4.5,
                col: [1.0, 0.32, 0.05],
            });
        }

        // Fishing timer
        match self.fishing_state {
            FishingState::Waiting => {
                self.fishing_timer -= dt;
                if self.fishing_timer <= 0.0 {
                    self.fishing_state = FishingState::Biting;
                    self.fishing_timer = 3.2;
                    if let Some(b) = self.fishing_bobber {
                        self.spawn_particles(b, [0.9, 0.98, 1.0], 10, 3.8, max_particles);
                    }
                    self.push_toast("💦 BITE! Press E / USE to reel!");
                }
            }
            FishingState::Biting => {
                self.fishing_timer -= dt;
                if self.fishing_timer <= 0.0 {
                    self.fishing_state = FishingState::Idle;
                    self.fishing_bobber = None;
                    self.push_toast("Fish got away!");
                }
            }
            FishingState::Idle => {}
        }

        // Phase 2 raid trigger check
        let phase2 = self.day >= 4
            || self.buildings.len() >= 6
            || self.smoke_signal_active
            || self.shrines_activated >= 1;
        if phase2 {
            self.islander_alert = (self.islander_alert + dt * 0.008).min(1.0);
            self.raid_cooldown -= dt;
            if self.raid_cooldown <= 0.0 && self.entities.len() < 48 {
                self.spawn_canoe_raid();
                self.raid_cooldown = 42.0;
            }
        }

        // Canoe movement & landing
        let mut newly_landed = Vec::new();
        for c in &mut self.canoes {
            if c.landed {
                continue;
            }
            let dx = c.target_x - c.pos[0];
            let dz = c.target_z - c.pos[2];
            let dist = (dx * dx + dz * dz).sqrt();
            if dist < 2.5 {
                c.landed = true;
                newly_landed.push((c.pos[0], c.pos[2]));
            } else {
                let spd = 6.2;
                c.pos[0] += (dx / dist) * spd * dt;
                c.pos[2] += (dz / dist) * spd * dt;
                c.pos[1] = -0.15 + (c.pos[0] * 0.4).sin() * 0.1;
            }
        }
        for (lx, lz) in newly_landed {
            self.spawn_islanders_at(lx, lz);
            self.push_toast("🚨 Islander canoe landed!");
        }

        // Campfire embers
        let campfire_coords: Vec<[f32; 3]> = self
            .buildings
            .iter()
            .filter(|b| b.is_campfire)
            .map(|b| b.pos)
            .collect();
        for pos in campfire_coords {
            if self.rng_next() < dt * 4.0 && self.particles.len() < max_particles {
                let vx = (self.rng_next() - 0.5) * 0.8;
                let vy = 2.2 + self.rng_next() * 1.4;
                let vz = (self.rng_next() - 0.5) * 0.8;
                self.particles.push((
                    [pos[0], pos[1] + 0.5, pos[2]],
                    [vx, vy, vz],
                    [1.0, 0.52, 0.12],
                    0.75,
                ));
            }
        }

        let stealthed = self.is_player_stealthed();
        let px = self.player_pos[0];
        let py = self.player_pos[1];
        let pz = self.player_pos[2];
        let defense = self.armor_defense(registry);
        let dmg_mult = 100.0 / (100.0 + defense * 0.8);
        let rave_global = self.is_crab_rave_active();

        // Update Entities
        let mut new_projectiles: Vec<Projectile> = Vec::new();
        let mut steal_event = false;
        let mut rand_vals: Vec<(f32, f32)> = Vec::with_capacity(self.entities.len());
        for _ in 0..self.entities.len() {
            rand_vals.push((self.rng_next(), self.rng_next()));
        }
        let campfire_positions: Vec<[f32; 3]> = self
            .buildings
            .iter()
            .filter(|b| b.is_campfire)
            .map(|b| b.pos)
            .collect();

        let mut player_dmg_hits: Vec<(f32, &'static str)> = Vec::new();
        for (idx, e) in self.entities.iter_mut().enumerate() {
            let (r1, r2) = rand_vals[idx];
            e.ai_timer -= dt;
            e.attack_cd -= dt;
            if e.hurt_timer > 0.0 {
                e.hurt_timer = (e.hurt_timer - dt).max(0.0);
            }

            let dx = px - e.pos[0];
            let dz = pz - e.pos[2];
            let dist = (dx * dx + dz * dz).sqrt().max(0.1);

            if e.ai_timer <= 0.0 {
                e.ai_timer = 1.6 + r1 * 1.6;
                e.funny_state = (e.funny_state + 1) % 4;

                match e.kind {
                    EntityKind::Crab => {
                        let near_fire = campfire_positions.iter().any(|cp| {
                            (cp[0] - e.pos[0]).powi(2) + (cp[2] - e.pos[2]).powi(2) < 144.0
                        });
                        if rave_global || near_fire {
                            e.funny_state = 2; // Crab Rave!
                            e.vel[0] = (r1 - 0.5) * 3.0;
                            e.vel[2] = (r2 - 0.5) * 3.0;
                        } else {
                            // Sideways scuttle
                            let ang = (e.id as f32 * 1.3) + (e.funny_state as f32 * 1.57);
                            e.vel[0] = ang.cos() * 2.1;
                            e.vel[2] = ang.sin() * 2.1;
                        }
                    }
                    EntityKind::Seagull => {
                        if !stealthed && dist < 18.0 && r1 < 0.38 {
                            // Dive to steal snack!
                            e.funny_state = 3;
                            e.vel[0] = (dx / dist) * 7.5;
                            e.vel[2] = (dz / dist) * 7.5;
                        } else {
                            let ang = (e.id as f32 * 0.9) + (e.funny_state as f32 * 1.2);
                            e.vel[0] = ang.cos() * 4.0;
                            e.vel[2] = ang.sin() * 4.0;
                        }
                    }
                    EntityKind::Boar => {
                        if e.hostile && !stealthed && dist < 24.0 {
                            if e.funny_state == 3 {
                                // Funny charge-and-trip!
                                e.vel[0] = 0.0;
                                e.vel[2] = 0.0;
                            } else {
                                e.vel[0] = (dx / dist) * 6.5;
                                e.vel[2] = (dz / dist) * 6.5;
                            }
                        } else {
                            let ang = r1 * std::f32::consts::TAU;
                            e.vel[0] = ang.cos() * 2.0;
                            e.vel[2] = ang.sin() * 2.0;
                        }
                    }
                    EntityKind::Deer => {
                        if !stealthed && dist < 14.0 {
                            // Bolt away if spotted outside Deer Blind
                            e.vel[0] = -(dx / dist) * 7.2;
                            e.vel[2] = -(dz / dist) * 7.2;
                        } else {
                            let ang = r1 * std::f32::consts::TAU;
                            e.vel[0] = ang.cos() * 1.5;
                            e.vel[2] = ang.sin() * 1.5;
                        }
                    }
                    EntityKind::Fish => {
                        let ang = (e.id as f32 * 1.1) + r1 * std::f32::consts::TAU;
                        e.vel[0] = ang.cos() * 2.6;
                        e.vel[2] = ang.sin() * 2.6;
                    }
                    _ => {
                        if e.hostile && !stealthed && dist < 28.0 {
                            let spd = match e.kind {
                                EntityKind::Wolf | EntityKind::IslanderWarrior => 5.4,
                                EntityKind::IslanderArcher | EntityKind::IslanderBlowgunner => 3.5,
                                EntityKind::Bear => {
                                    if e.funny_state == 2 { 0.0 } else { 4.2 } // Bear stands & roars!
                                }
                                _ => 3.8,
                            };
                            e.vel[0] = (dx / dist) * spd;
                            e.vel[2] = (dz / dist) * spd;
                        } else {
                            let ang = (e.id as f32 * 1.7) + (e.funny_state as f32 * 1.57);
                            e.vel[0] = ang.cos() * 2.1;
                            e.vel[2] = ang.sin() * 2.1;
                        }
                    }
                }
            }

            e.pos[0] += e.vel[0] * dt;
            e.pos[2] += e.vel[2] * dt;
            let th = Self::base_terrain_height(self.seed, e.pos[0], e.pos[2]);

            match e.kind {
                EntityKind::Seagull => {
                    let target_y = if e.funny_state == 3 && !stealthed {
                        (py + 0.8).max(2.0)
                    } else {
                        8.5 + (e.ai_timer * 2.2).sin() * 1.4
                    };
                    e.pos[1] += (target_y - e.pos[1]) * dt * 2.5;
                    if e.funny_state == 3 && dist < 2.2 && e.attack_cd <= 0.0 {
                        e.attack_cd = 6.0;
                        e.funny_state = 0;
                        steal_event = true;
                    }
                }
                EntityKind::Shark => {
                    e.pos[1] = -0.35;
                    if th > -0.2 {
                        e.vel[0] = -e.vel[0];
                        e.vel[2] = -e.vel[2];
                    }
                }
                EntityKind::Fish => {
                    e.pos[1] = -0.55 + (e.ai_timer * 3.0).sin() * 0.1;
                    if th > -0.2 {
                        e.vel[0] = -e.vel[0];
                        e.vel[2] = -e.vel[2];
                    }
                }
                EntityKind::Crab => {
                    let bounce = if e.funny_state == 2 {
                        ((e.ai_timer * 14.0).sin().abs()) * 0.75
                    } else {
                        0.0
                    };
                    e.pos[1] = th.max(0.2) + bounce;
                }
                _ => {
                    e.pos[1] = th.max(0.2);
                }
            }

            // Ranged Islander & Volcano Titan attacks
            if matches!(e.kind, EntityKind::IslanderArcher | EntityKind::IslanderBlowgunner | EntityKind::VolcanoTitan)
                && !stealthed
                && dist < 34.0
                && e.attack_cd <= 0.0
            {
                e.attack_cd = if e.kind == EntityKind::VolcanoTitan {
                    2.6
                } else if e.kind == EntityKind::IslanderBlowgunner {
                    2.4
                } else {
                    3.1
                };
                let spd = if e.kind == EntityKind::VolcanoTitan { 28.0 } else { 22.0 };
                new_projectiles.push(Projectile {
                    pos: [e.pos[0], e.pos[1] + if e.kind == EntityKind::VolcanoTitan { 3.2 } else { 1.2 }, e.pos[2]],
                    vel: [(dx / dist) * spd, (py - e.pos[1]) / dist * spd * 0.4, (dz / dist) * spd],
                    damage: if e.kind == EntityKind::VolcanoTitan { 7.5 } else if e.kind == EntityKind::IslanderBlowgunner { 2.8 } else { 4.2 },
                    from_player: false,
                    explosive: e.kind == EntityKind::VolcanoTitan,
                    life: 2.6,
                    col: if e.kind == EntityKind::VolcanoTitan {
                        [1.0, 0.34, 0.06]
                    } else if e.kind == EntityKind::IslanderBlowgunner {
                        [0.35, 0.95, 0.25]
                    } else {
                        [0.95, 0.82, 0.42]
                    },
                });
            }

            // Melee damage (reduced ~60% so combat feels heroic & fair!)
            if e.hostile && !stealthed && dist < 2.6 && (e.pos[1] - py).abs() < 3.4 && e.attack_cd <= 0.0 {
                e.attack_cd = 1.25;
                let (hit, cause) = match e.kind {
                    EntityKind::VolcanoTitan => (9.5, "the Volcano Titan"),
                    EntityKind::MegaCrabzilla => (8.5, "Mega Crabzilla"),
                    EntityKind::IslanderWarlord => (7.0, "the Islander Warlord"),
                    EntityKind::Bear => (5.5, "a Grizzly Bear"),
                    EntityKind::Shark => (6.0, "a Great White Shark"),
                    EntityKind::IslanderWarrior => (4.8, "an Islander Warrior"),
                    EntityKind::Wolf => (3.5, "a Timber Wolf"),
                    EntityKind::Boar => (3.2, "a Wild Boar"),
                    _ => (2.5, "Island Wildlife"),
                };
                player_dmg_hits.push((hit * dmg_mult, cause));
            }
        }
        for (dmg, cause) in player_dmg_hits {
            self.apply_player_damage(dmg, cause);
        }

        if steal_event {
            let stolen = self.inventory.iter().find_map(|(&id, &cnt)| {
                if cnt > 0 {
                    let def = registry.items.get(id as usize)?;
                    if matches!(def.category, crate::items::ItemCategory::Flora | crate::items::ItemCategory::Fish) {
                        return Some((id, def.name.clone()));
                    }
                }
                None
            });
            if let Some((id, name)) = stolen {
                if let Some(c) = self.inventory.get_mut(&id) {
                    *c -= 1;
                }
                self.push_toast(format!("🪶 A seagull stole your {}!", name));
            }
        }

        // Auto-Turrets
        for b in &mut self.buildings {
            if !b.is_turret {
                continue;
            }
            b.turret_cd -= dt;
            if b.turret_cd <= 0.0 {
                if let Some(target) = self.entities.iter().find(|e| {
                    e.hostile
                        && (e.pos[0] - b.pos[0]).powi(2) + (e.pos[2] - b.pos[2]).powi(2) < 26.0 * 26.0
                }) {
                    b.turret_cd = 0.6;
                    let dx = target.pos[0] - b.pos[0];
                    let dy = (target.pos[1] + 0.6) - (b.pos[1] + 1.0);
                    let dz = target.pos[2] - b.pos[2];
                    let d = (dx * dx + dy * dy + dz * dz).sqrt().max(0.1);
                    new_projectiles.push(Projectile {
                        pos: [b.pos[0], b.pos[1] + 1.2, b.pos[2]],
                        vel: [(dx / d) * 38.0, (dy / d) * 38.0, (dz / d) * 38.0],
                        damage: 24.0,
                        from_player: true,
                        explosive: false,
                        life: 1.8,
                        col: [0.25, 0.92, 1.0],
                    });
                }
            }
        }

        self.projectiles.extend(new_projectiles);

        // Update Projectiles & Missiles + Collision + Craters
        let mut craters = Vec::new();
        let mut bursts = Vec::new();
        let mut kill_ids = Vec::new();

        for proj in &mut self.projectiles {
            proj.pos[0] += proj.vel[0] * dt;
            proj.pos[1] += proj.vel[1] * dt;
            proj.pos[2] += proj.vel[2] * dt;
            proj.life -= dt;

            if proj.from_player {
                let mut hit = false;
                for e in &mut self.entities {
                    let dx = e.pos[0] - proj.pos[0];
                    let dy = (e.pos[1] + 0.6) - proj.pos[1];
                    let dz = e.pos[2] - proj.pos[2];
                    if dx * dx + dy * dy + dz * dz < 2.4 {
                        hit = true;
                        e.hp -= proj.damage;
                        e.hostile = true;
                        e.hurt_timer = 0.16;
                        if e.hp <= 0.0 {
                            kill_ids.push(e.id);
                        }
                        break;
                    }
                }
                let th = Self::base_terrain_height(self.seed, proj.pos[0], proj.pos[2]);
                if proj.pos[1] <= th {
                    hit = true;
                }
                if hit {
                    proj.life = 0.0;
                    if proj.explosive {
                        craters.push((proj.pos[0], proj.pos[2], 3.2, 1.1));
                        bursts.push((proj.pos, [1.0, 0.48, 0.1], 18));
                        // AoE damage
                        for e in &mut self.entities {
                            let d2 = (e.pos[0] - proj.pos[0]).powi(2) + (e.pos[2] - proj.pos[2]).powi(2);
                            if d2 < 36.0 {
                                e.hp -= proj.damage * 0.85;
                                e.hostile = true;
                                if e.hp <= 0.0 {
                                    kill_ids.push(e.id);
                                }
                            }
                        }
                    } else {
                        bursts.push((proj.pos, proj.col, 4));
                    }
                }
            } else {
                let d2 = (proj.pos[0] - px).powi(2) + (proj.pos[1] - py).powi(2) + (proj.pos[2] - pz).powi(2);
                if d2 < 2.5 {
                    let hit = proj.damage * dmg_mult;
                    proj.life = 0.0;
                    bursts.push((proj.pos, [1.0, 0.2, 0.2], 4));
                    if hit > 0.0 {
                        self.player_hp = (self.player_hp - hit).max(0.0);
                        self.damage_flash = 0.65;
                        self.screen_shake = self.screen_shake.max(0.24);
                        self.sfx_queue.push("hurt");
                        if self.player_hp <= 0.0 && !self.player_dead {
                            self.player_dead = true;
                            self.deaths += 1;
                            self.death_cause = "Enemy Fire".into();
                            self.active_vehicle = None;
                        }
                    }
                }
            }
        }
        self.projectiles.retain(|p| p.life > 0.0);

        for (cx, cz, r, depth) in craters {
            if self.terrain_edits.len() < 40 {
                self.terrain_edits.push(TerrainEdit { x: cx, z: cz, radius: r, depth });
            }
        }
        for (pos, col, cnt) in bursts {
            self.spawn_particles(pos, col, cnt, 7.5, max_particles);
        }

        if !kill_ids.is_empty() {
            let mut drops = Vec::new();
            self.entities.retain(|e| {
                if kill_ids.contains(&e.id) || e.hp <= 0.0 {
                    drops.push(e.kind);
                    false
                } else {
                    true
                }
            });
            for k in drops {
                self.grant_entity_loot(k, registry);
            }
        }

        // Particles
        for p in &mut self.particles {
            p.0[0] += p.1[0] * dt;
            p.0[1] += p.1[1] * dt;
            p.0[2] += p.1[2] * dt;
            p.1[1] -= 9.8 * dt;
            p.3 -= dt;
        }
        self.particles.retain(|p| p.3 > 0.0);
    }

    pub fn grant_entity_loot(&mut self, kind: EntityKind, registry: &ItemRegistry) {
        let mut add = |k: &str, c: u16| {
            let id = registry.id_of(k);
            *self.inventory.entry(id).or_insert(0) += c;
        };
        match kind {
            EntityKind::Boar => { add("raw_boar", 2); add("hide", 1); add("bone", 1); }
            EntityKind::Crab => { add("raw_crab", 2); add("bone", 1); }
            EntityKind::Seagull => { add("raw_seagull", 1); add("feather", 2); }
            EntityKind::Shark => { add("raw_shark", 3); add("raw_sharkfin", 1); add("bone", 2); }
            EntityKind::Fish => { add("raw_snapper", 2); }
            EntityKind::Deer => { add("raw_deer", 2); add("hide", 2); }
            EntityKind::Wolf => { add("raw_wolf", 2); add("hide", 2); }
            EntityKind::Bear => { add("raw_bear", 3); add("hide", 3); add("bone", 2); }
            EntityKind::IslanderWarrior | EntityKind::IslanderArcher | EntityKind::IslanderBlowgunner => {
                add("relic_shard", 1);
                add("electronics", 2);
                add("steel", 2);
                add("fuel", 1);
                add("raw_islanderration", 1);
            }
            EntityKind::IslanderWarlord => {
                add("relic_shard", 4);
                add("titanium", 6);
                add("electronics", 6);
                self.gold += 150;
                self.grant_xp(250);
                self.push_toast("⚔️ ISLANDER WARLORD SLAIN! +150 Gold!");
            }
            EntityKind::MegaCrabzilla => {
                add("relic_shard", 8);
                add("titanium", 12);
                add("electronics", 8);
                add("fuel", 8);
                add("raw_crab", 10);
                self.bosses_slain += 1;
                self.gold += 300;
                self.grant_xp(500);
                self.advance_quest(7, 1, registry);
                self.push_toast("🏆 CRABZILLA DEFEATED! +300 Gold & TITANIUM JACKPOT!");
            }
            EntityKind::VolcanoTitan => {
                add("relic_shard", 15);
                add("titanium", 20);
                add("fuel", 12);
                self.bosses_slain += 1;
                self.gold += 500;
                self.grant_xp(800);
                self.advance_quest(8, 1, registry);
                self.push_toast("🌋 VOLCANO TITAN VANQUISHED! +500 Gold!");
            }
        }
        let (xp_gain, gold_gain) = match kind {
            EntityKind::Bear | EntityKind::Shark => (75, 45),
            EntityKind::IslanderWarrior | EntityKind::IslanderArcher | EntityKind::IslanderBlowgunner => (65, 38),
            EntityKind::Wolf | EntityKind::Boar => (45, 25),
            EntityKind::MegaCrabzilla | EntityKind::VolcanoTitan | EntityKind::IslanderWarlord => (0, 0),
            _ => (30, 15),
        };
        if xp_gain > 0 {
            self.gold += gold_gain;
            self.grant_xp(xp_gain);
        }
        self.play_sfx("kill");
        self.total_kills += 1;
        self.kill_combo += 1;
        if self.kill_combo > self.best_combo {
            self.best_combo = self.kill_combo;
        }
        self.combo_timer = 8.0;
        self.advance_quest(1, 1, registry);
        if self.kill_combo >= 2 {
            self.push_toast(format!("🔥 {}× KILLSTREAK! (+{} XP)", self.kill_combo, xp_gain));
        }
    }

    pub fn spawn_canoe_raid(&mut self) {
        let off_x = (self.rng_next() - 0.5) * 90.0;
        let sx = off_x;
        let sz = 250.0;
        let tx = off_x * 0.6;
        let tz = 194.0;
        let id = (self.canoes.len() as u32) + 1;
        self.canoes.push(Canoe {
            id,
            pos: [sx, -0.15, sz],
            target_x: tx,
            target_z: tz,
            landed: false,
        });
        self.push_toast("🛶 Islander canoe spotted offshore!");
    }

    pub fn spawn_islanders_at(&mut self, x: f32, z: f32) {
        let base_id = (self.entities.len() as u32) + 200;
        let types = [
            EntityKind::IslanderWarrior,
            EntityKind::IslanderArcher,
            EntityKind::IslanderBlowgunner,
        ];
        for (i, kind) in types.iter().enumerate() {
            let ox = x + (i as f32 - 1.0) * 2.2;
            let oz = z + 1.5;
            self.entities.push(Entity {
                id: base_id + i as u32,
                kind: *kind,
                pos: [ox, self.terrain_height(ox, oz).max(0.3), oz],
                vel: [0.0; 3],
                hp: 175.0,
                max_hp: 175.0,
                hostile: true,
                ai_timer: 0.4,
                attack_cd: 0.8,
                funny_state: 0,
                hurt_timer: 0.0,
            });
        }
        // Lead Warlord accompanies major raids!
        if self.shrines_activated >= 1 || self.day >= 4 {
            let has_warlord = self.entities.iter().any(|e| e.kind == EntityKind::IslanderWarlord);
            if !has_warlord {
                self.entities.push(Entity {
                    id: base_id + 10,
                    kind: EntityKind::IslanderWarlord,
                    pos: [x, self.terrain_height(x, z).max(0.3), z],
                    vel: [0.0; 3],
                    hp: 460.0,
                    max_hp: 460.0,
                    hostile: true,
                    ai_timer: 0.3,
                    attack_cd: 0.8,
                    funny_state: 0,
                    hurt_timer: 0.0,
                });
                self.push_toast("👑 ISLANDER WARLORD leads the raid!");
            }
        }
    }
}
