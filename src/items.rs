use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ItemCategory {
    Flora,
    Fish,
    Meat,
    Resource,
    Tool,
    Weapon,
    Armor,
    Building,
    Vehicle,
    Special,
}

impl ItemCategory {
    pub fn as_str(&self) -> &'static str {
        match self {
            ItemCategory::Flora => "Flora",
            ItemCategory::Fish => "Fish",
            ItemCategory::Meat => "Meat",
            ItemCategory::Resource => "Resource",
            ItemCategory::Tool => "Tool",
            ItemCategory::Weapon => "Weapon",
            ItemCategory::Armor => "Armor",
            ItemCategory::Building => "Building",
            ItemCategory::Vehicle => "Vehicle",
            ItemCategory::Special => "Special",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemDef {
    pub id: u32,
    pub key: String,
    pub name: String,
    pub category: ItemCategory,
    pub tier: u8,
    pub stack_max: u16,
    pub heal: f32,
    pub hunger: f32,
    pub damage: f32,
    pub defense: f32,
    pub color: [u8; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ingredient {
    pub item_id: u32,
    pub count: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Recipe {
    pub id: u32,
    pub output_id: u32,
    pub output_count: u16,
    pub ingredients: Vec<Ingredient>,
    pub craft_time_sec: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CraftableView {
    pub recipe_id: u32,
    pub output_id: u32,
    pub name: String,
    pub category: String,
    pub can_craft: bool,
    pub pinned: bool,
    pub ingredients: Vec<(String, u16, u16)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InventoryItemView {
    pub id: u32,
    pub key: String,
    pub name: String,
    pub category: String,
    pub count: u16,
    pub heal: f32,
    pub hunger: f32,
    pub damage: f32,
    pub defense: f32,
    pub color: [u8; 3],
}

pub struct ItemRegistry {
    pub items: Vec<ItemDef>,
    pub by_key: HashMap<String, u32>,
    pub recipes: Vec<Recipe>,
}

impl ItemRegistry {
    pub fn new() -> Self {
        let mut reg = Self {
            items: Vec::with_capacity(1400),
            by_key: HashMap::with_capacity(1400),
            recipes: Vec::with_capacity(1200),
        };
        reg.generate_all();
        reg
    }

    fn push_item(&mut self, mut def: ItemDef) -> u32 {
        let id = self.items.len() as u32;
        def.id = id;
        self.by_key.insert(def.key.clone(), id);
        self.items.push(def);
        id
    }

    pub fn id_of(&self, key: &str) -> u32 {
        *self.by_key.get(key).unwrap_or(&0)
    }

    pub fn raw_fish_keys() -> &'static [&'static str] {
        &[
            "raw_sardine",
            "raw_snapper",
            "raw_tuna",
            "raw_mackerel",
            "raw_pufferfish",
            "raw_clownfish",
            "raw_barracuda",
            "raw_mahi",
            "raw_grouper",
            "raw_eel",
            "raw_stingray",
            "raw_sharkfin",
        ]
    }

    fn generate_all(&mut self) {
        // 1. Base Resources (24)
        let base_resources = [
            ("wood", "Driftwood Log", 1, [139, 90, 43]),
            ("plank", "Timber Plank", 2, [181, 130, 74]),
            ("thatch", "Palm Thatch", 1, [196, 178, 92]),
            ("fiber", "Plant Fiber", 1, [106, 168, 79]),
            ("stone", "Island Stone", 1, [128, 128, 132]),
            ("flint", "Sharp Flint", 1, [72, 74, 80]),
            ("sand", "White Sand", 1, [235, 224, 184]),
            ("clay", "River Clay", 1, [168, 112, 86]),
            ("coal", "Charcoal", 2, [40, 40, 44]),
            ("iron_ore", "Iron Ore", 2, [145, 110, 96]),
            ("iron_ingot", "Iron Ingot", 3, [190, 196, 204]),
            ("copper_ore", "Copper Ore", 2, [184, 115, 51]),
            ("copper_ingot", "Copper Ingot", 3, [217, 138, 78]),
            ("scrap", "Shipwreck Scrap", 2, [110, 124, 130]),
            ("steel", "Forged Steel", 4, [150, 162, 175]),
            ("concrete", "Concrete Mix", 4, [166, 168, 162]),
            ("carbon", "Carbon Fiber", 5, [34, 38, 44]),
            ("electronics", "Salvaged Electronics", 4, [44, 160, 110]),
            ("titanium", "Titanium Alloy", 5, [210, 220, 232]),
            ("fuel", "Refined Fuel", 4, [230, 140, 30]),
            ("bone", "Animal Bone", 1, [236, 232, 216]),
            ("hide", "Tanned Hide", 2, [156, 102, 62]),
            ("feather", "Seagull Feather", 1, [242, 244, 248]),
            ("relic_shard", "Islander Relic Shard", 5, [178, 72, 235]),
        ];
        for (k, n, tier, col) in base_resources {
            self.push_item(ItemDef {
                id: 0,
                key: k.into(),
                name: n.into(),
                category: ItemCategory::Resource,
                tier,
                stack_max: 99,
                heal: 0.0,
                hunger: 0.0,
                damage: 2.0,
                defense: 0.0,
                color: col,
            });
        }

        // 2. Flora & Berries: 10 species x 4 states = 40 items
        let flora_species = [
            ("sunberry", "Sunberry", [240, 195, 45]),
            ("crimson_berry", "Crimson Berry", [215, 48, 56]),
            ("azure_berry", "Azure Berry", [58, 145, 235]),
            ("coconut", "Coconut", [122, 82, 48]),
            ("pineapple", "Wild Pineapple", [235, 185, 40]),
            ("aloe", "Aloe Leaf", [88, 182, 98]),
            ("sea_kelp", "Sea Kelp", [46, 128, 72]),
            ("banana", "Jungle Banana", [245, 222, 68]),
            ("mango", "Island Mango", [245, 138, 48]),
            ("glow_shroom", "Glow Shroom", [120, 245, 220]),
        ];
        let flora_states = [
            ("fresh", "Fresh", 1.0, 10.0),
            ("dried", "Dried", 1.2, 14.0),
            ("roasted", "Roasted", 1.5, 18.0),
            ("jam", "Preserved Jam", 2.0, 26.0),
        ];
        for (fk, fnm, col) in flora_species {
            for (sk, snm, hmul, hung) in flora_states {
                let id = self.push_item(ItemDef {
                    id: 0,
                    key: format!("{}_{}", sk, fk),
                    name: format!("{} {}", snm, fnm),
                    category: ItemCategory::Flora,
                    tier: 1,
                    stack_max: 50,
                    heal: 5.0 * hmul,
                    hunger: hung,
                    damage: 1.0,
                    defense: 0.0,
                    color: col,
                });
                if sk != "fresh" {
                    let base = self.id_of(&format!("fresh_{}", fk));
                    self.recipes.push(Recipe {
                        id: self.recipes.len() as u32,
                        output_id: id,
                        output_count: 1,
                        ingredients: vec![Ingredient { item_id: base, count: 2 }],
                        craft_time_sec: 1.0,
                    });
                }
            }
        }

        // 3. Fish: 12 species x 5 states = 60 items
        let fish_species = [
            "Sardine", "Snapper", "Tuna", "Mackerel", "Pufferfish", "Clownfish",
            "Barracuda", "Mahi", "Grouper", "Eel", "Stingray", "SharkFin",
        ];
        let fish_states = [
            ("raw", "Raw", 2.0, 10.0),
            ("cooked", "Cooked", 10.0, 25.0),
            ("smoked", "Smoked", 14.0, 32.0),
            ("grilled", "Grilled", 18.0, 38.0),
            ("sushi", "Island Sushi", 24.0, 42.0),
        ];
        for f in fish_species {
            for (sk, snm, heal, hung) in fish_states {
                let id = self.push_item(ItemDef {
                    id: 0,
                    key: format!("{}_{}", sk, f.to_lowercase()),
                    name: format!("{} {}", snm, f),
                    category: ItemCategory::Fish,
                    tier: if sk == "raw" { 1 } else { 2 },
                    stack_max: 30,
                    heal,
                    hunger: hung,
                    damage: 2.0,
                    defense: 0.0,
                    color: [90, 175, 225],
                });
                if sk != "raw" {
                    let raw = self.id_of(&format!("raw_{}", f.to_lowercase()));
                    self.recipes.push(Recipe {
                        id: self.recipes.len() as u32,
                        output_id: id,
                        output_count: 1,
                        ingredients: vec![
                            Ingredient { item_id: raw, count: 1 },
                            Ingredient { item_id: self.id_of("wood"), count: 1 },
                        ],
                        craft_time_sec: 1.5,
                    });
                }
            }
        }

        // 4. Animal Meat: 8 animals x 5 states = 40 items
        let meats = ["Boar", "Crab", "Seagull", "Deer", "Wolf", "Bear", "Shark", "IslanderRation"];
        let meat_states = [
            ("raw", "Raw", 2.0, 12.0),
            ("cooked", "Cooked", 15.0, 30.0),
            ("jerky", "Salted Jerky", 12.0, 35.0),
            ("stew", "Hearty Stew", 32.0, 55.0),
            ("feast", "Oasis Feast", 50.0, 80.0),
        ];
        for m in meats {
            for (sk, snm, heal, hung) in meat_states {
                let id = self.push_item(ItemDef {
                    id: 0,
                    key: format!("{}_{}", sk, m.to_lowercase()),
                    name: format!("{} {} Meat", snm, m),
                    category: ItemCategory::Meat,
                    tier: if sk == "raw" { 1 } else { 2 },
                    stack_max: 30,
                    heal,
                    hunger: hung,
                    damage: 2.0,
                    defense: 0.0,
                    color: [195, 76, 68],
                });
                if sk != "raw" {
                    let raw = self.id_of(&format!("raw_{}", m.to_lowercase()));
                    self.recipes.push(Recipe {
                        id: self.recipes.len() as u32,
                        output_id: id,
                        output_count: 1,
                        ingredients: vec![
                            Ingredient { item_id: raw, count: 1 },
                            Ingredient { item_id: self.id_of("coal"), count: 1 },
                        ],
                        craft_time_sec: 1.5,
                    });
                }
            }
        }

        // 5. Combinatorial Tools, Weapons, Armor:
        // 8 Materials x 8 Modifiers x 12 Archetypes = 768 items!
        let materials = [
            ("wood", "Driftwood", 1, "wood", [139, 90, 43]),
            ("stone", "Stone", 1, "stone", [128, 128, 132]),
            ("bone", "Bone", 2, "bone", [230, 224, 200]),
            ("copper", "Copper", 2, "copper_ingot", [217, 138, 78]),
            ("iron", "Iron", 3, "iron_ingot", [190, 196, 204]),
            ("steel", "Steel", 4, "steel", [150, 162, 175]),
            ("carbon", "Carbon", 5, "carbon", [42, 46, 54]),
            ("titanium", "Titanium", 6, "titanium", [210, 225, 240]),
        ];
        let modifiers = [
            ("crude", "Crude", 0.85),
            ("sturdy", "Sturdy", 1.0),
            ("honed", "Honed", 1.15),
            ("reinforced", "Reinforced", 1.3),
            ("barbed", "Barbed", 1.45),
            ("tactical", "Tactical", 1.65),
            ("overclocked", "Overclocked", 1.85),
            ("relic", "Relic-Infused", 2.15),
        ];
        let archetypes = [
            ("axe", "Axe", ItemCategory::Tool, 12.0, 0.0),
            ("pickaxe", "Pickaxe", ItemCategory::Tool, 11.0, 0.0),
            ("fishing_rod", "Fishing Rod", ItemCategory::Tool, 5.0, 0.0),
            ("club", "Club", ItemCategory::Weapon, 16.0, 0.0),
            ("spear", "Spear", ItemCategory::Weapon, 20.0, 0.0),
            ("bow", "Bow", ItemCategory::Weapon, 22.0, 0.0),
            ("flintlock", "Flintlock", ItemCategory::Weapon, 30.0, 0.0),
            ("rifle", "Rifle", ItemCategory::Weapon, 38.0, 0.0),
            ("launcher", "Rocket Launcher", ItemCategory::Weapon, 75.0, 0.0),
            ("helmet", "Helmet", ItemCategory::Armor, 0.0, 8.0),
            ("chestplate", "Chestplate", ItemCategory::Armor, 0.0, 15.0),
            ("boots", "Boots", ItemCategory::Armor, 0.0, 6.0),
        ];

        for (mk, mn, tier, mat_res, col) in materials {
            for (modk, modn, mult) in modifiers {
                for (ak, an, cat, base_dmg, base_def) in archetypes {
                    let id = self.push_item(ItemDef {
                        id: 0,
                        key: format!("{}_{}_{}", modk, mk, ak),
                        name: format!("{} {} {}", modn, mn, an),
                        category: cat,
                        tier,
                        stack_max: 1,
                        heal: 0.0,
                        hunger: 0.0,
                        damage: base_dmg * (tier as f32) * mult,
                        defense: base_def * (tier as f32) * mult,
                        color: col,
                    });
                    let mut ing = vec![
                        Ingredient { item_id: self.id_of(mat_res), count: 2 + tier as u16 },
                        Ingredient { item_id: self.id_of("wood"), count: 2 },
                    ];
                    if modk == "relic" {
                        ing.push(Ingredient { item_id: self.id_of("relic_shard"), count: 1 });
                    }
                    self.recipes.push(Recipe {
                        id: self.recipes.len() as u32,
                        output_id: id,
                        output_count: 1,
                        ingredients: ing,
                        craft_time_sec: 1.5,
                    });
                }
            }
        }

        // 6. Building Parts: 6 tiers x 20 parts = 120 items
        let b_tiers = [
            ("thatch", "Thatch", 1, "thatch", [196, 178, 92]),
            ("wood", "Timber", 2, "plank", [181, 130, 74]),
            ("stone", "Stone", 3, "stone", [128, 128, 132]),
            ("metal", "Metal", 4, "iron_ingot", [170, 180, 190]),
            ("bunker", "Concrete Bunker", 5, "concrete", [145, 148, 142]),
            ("tech", "Tech-Fortress", 6, "titanium", [190, 215, 235]),
        ];
        let b_parts = [
            "Foundation", "Wall", "Doorway", "Window", "Roof", "Stairs", "Fence",
            "Dock", "Pier", "Watchtower", "Deer Blind", "Campfire", "Forge",
            "Workbench", "Storage Crate", "Bedroll", "Auto-Turret", "Radar Tower",
            "Helipad", "Runway Strip",
        ];
        for (tk, tn, tier, res_key, col) in b_tiers {
            for part in b_parts {
                let pkey = part.to_lowercase().replace([' ', '-'], "_");
                let id = self.push_item(ItemDef {
                    id: 0,
                    key: format!("build_{}_{}", tk, pkey),
                    name: format!("{} {}", tn, part),
                    category: ItemCategory::Building,
                    tier,
                    stack_max: 20,
                    heal: 0.0,
                    hunger: 0.0,
                    damage: 0.0,
                    defense: 25.0 * tier as f32,
                    color: col,
                });
                let mut ing = vec![Ingredient {
                    item_id: self.id_of(res_key),
                    count: 3 + tier as u16,
                }];
                if part == "Auto-Turret" || part == "Radar Tower" {
                    ing.push(Ingredient { item_id: self.id_of("electronics"), count: 2 });
                }
                self.recipes.push(Recipe {
                    id: self.recipes.len() as u32,
                    output_id: id,
                    output_count: 1,
                    ingredients: ing,
                    craft_time_sec: 1.0,
                });
            }
        }

        // 7. Vehicles & Absurd Endgame Items (32 items)
        let vehicles = [
            ("raft", "Driftwood Raft", 1, "wood", 6, [150, 100, 50]),
            ("sailboat", "Outrigger Sailboat", 2, "plank", 10, [210, 190, 140]),
            ("motorboat", "Scrap Motorboat", 3, "scrap", 12, [130, 145, 155]),
            ("hovercraft", "Swamp Hovercraft", 4, "steel", 14, [90, 180, 110]),
            ("helicopter", "Island Helicopter", 5, "carbon", 16, [60, 70, 82]),
            ("fighter_jet", "Supersonic Fighter Jet", 6, "titanium", 20, [205, 215, 230]),
            ("banana_jet", "Golden Banana Jet", 6, "titanium", 25, [250, 220, 40]),
        ];
        for (vk, vn, tier, res, cnt, col) in vehicles {
            let id = self.push_item(ItemDef {
                id: 0,
                key: format!("vehicle_{}", vk),
                name: vn.into(),
                category: ItemCategory::Vehicle,
                tier,
                stack_max: 1,
                heal: 0.0,
                hunger: 0.0,
                damage: 100.0 * tier as f32,
                defense: 100.0 * tier as f32,
                color: col,
            });
            let mut ing = vec![Ingredient { item_id: self.id_of(res), count: cnt }];
            if tier >= 3 {
                ing.push(Ingredient { item_id: self.id_of("fuel"), count: 4 });
            }
            if tier >= 5 {
                ing.push(Ingredient { item_id: self.id_of("electronics"), count: 6 });
            }
            self.recipes.push(Recipe {
                id: self.recipes.len() as u32,
                output_id: id,
                output_count: 1,
                ingredients: ing,
                craft_time_sec: 3.0,
            });
        }

        // 8. Refining Recipes (full survival-to-jet progression)
        let refines: Vec<(&str, u16, Vec<(&str, u16)>)> = vec![
            ("plank", 2, vec![("wood", 2)]),
            ("coal", 2, vec![("wood", 2)]),
            ("thatch", 2, vec![("fiber", 2), ("wood", 1)]),
            ("iron_ingot", 1, vec![("iron_ore", 2), ("coal", 1)]),
            ("copper_ingot", 1, vec![("copper_ore", 2), ("coal", 1)]),
            ("steel", 1, vec![("iron_ingot", 2), ("coal", 2)]),
            ("concrete", 2, vec![("stone", 2), ("sand", 2), ("clay", 1)]),
            ("carbon", 1, vec![("coal", 3), ("fiber", 2)]),
            ("electronics", 1, vec![("scrap", 2), ("copper_ingot", 1)]),
            ("titanium", 1, vec![("steel", 2), ("relic_shard", 1)]),
            ("fuel", 2, vec![("fresh_coconut", 2), ("coal", 1)]),
        ];
        for (out_key, out_cnt, ing_list) in refines {
            let output_id = self.id_of(out_key);
            let ingredients = ing_list
                .into_iter()
                .map(|(k, c)| Ingredient {
                    item_id: self.id_of(k),
                    count: c,
                })
                .collect();
            self.recipes.push(Recipe {
                id: self.recipes.len() as u32,
                output_id,
                output_count: out_cnt,
                ingredients,
                craft_time_sec: 1.0,
            });
        }

        // 9. Absurd Endgame & Special Items
        let specials: Vec<(&str, &str, ItemCategory, u8, f32, [u8; 3], Vec<(&str, u16)>)> = vec![
            (
                "special_coconut_cannon",
                "Coconut Cannon",
                ItemCategory::Weapon,
                4,
                95.0,
                [140, 92, 48],
                vec![("fresh_coconut", 4), ("iron_ingot", 3), ("wood", 4)],
            ),
            (
                "special_crab_gauntlet",
                "Crab-Claw Power Gauntlet",
                ItemCategory::Weapon,
                3,
                65.0,
                [225, 58, 42],
                vec![("raw_crab", 4), ("copper_ingot", 2), ("hide", 2)],
            ),
            (
                "special_tiki_staff",
                "Plasma Tiki Staff",
                ItemCategory::Weapon,
                5,
                110.0,
                [188, 72, 245],
                vec![("wood", 4), ("relic_shard", 3), ("electronics", 2)],
            ),
            (
                "special_shark_minigun",
                "Shark-Tooth Minigun",
                ItemCategory::Weapon,
                5,
                85.0,
                [85, 112, 136],
                vec![("raw_shark", 3), ("steel", 4), ("electronics", 2)],
            ),
            (
                "special_banana_launcher",
                "Tactical Banana Launcher",
                ItemCategory::Weapon,
                6,
                130.0,
                [252, 222, 48],
                vec![("fresh_banana", 6), ("titanium", 2), ("fuel", 3)],
            ),
            (
                "special_orbital_flare",
                "Orbital Relic Flare",
                ItemCategory::Special,
                6,
                220.0,
                [255, 86, 178],
                vec![("relic_shard", 4), ("electronics", 3), ("fuel", 2)],
            ),
            (
                "special_boombox",
                "Oasis Party Boombox",
                ItemCategory::Special,
                3,
                0.0,
                [56, 220, 210],
                vec![("electronics", 2), ("scrap", 3), ("plank", 2)],
            ),
        ];
        for (key, name, cat, tier, dmg, col, ing_list) in specials {
            let id = self.push_item(ItemDef {
                id: 0,
                key: key.into(),
                name: name.into(),
                category: cat,
                tier,
                stack_max: if key == "special_orbital_flare" { 5 } else { 1 },
                heal: 0.0,
                hunger: 0.0,
                damage: dmg,
                defense: 0.0,
                color: col,
            });
            let ingredients = ing_list
                .into_iter()
                .map(|(k, c)| Ingredient {
                    item_id: self.id_of(k),
                    count: c,
                })
                .collect();
            self.recipes.push(Recipe {
                id: self.recipes.len() as u32,
                output_id: id,
                output_count: 1,
                ingredients,
                craft_time_sec: 2.0,
            });
        }
    }

    pub fn recipe_view_by_id(
        &self,
        recipe_id: u32,
        inventory: &HashMap<u32, u16>,
    ) -> Option<CraftableView> {
        let r = self.recipes.get(recipe_id as usize)?;
        let out = &self.items[r.output_id as usize];
        let mut can_craft = true;
        let mut ings = Vec::with_capacity(r.ingredients.len());
        for ing in &r.ingredients {
            let have = *inventory.get(&ing.item_id).unwrap_or(&0);
            if have < ing.count {
                can_craft = false;
            }
            ings.push((self.items[ing.item_id as usize].name.clone(), have, ing.count));
        }
        Some(CraftableView {
            recipe_id: r.id,
            output_id: r.output_id,
            name: out.name.clone(),
            category: out.category.as_str().to_string(),
            can_craft,
            pinned: true,
            ingredients: ings,
        })
    }

    pub fn get_inventory_view(&self, inventory: &HashMap<u32, u16>) -> Vec<InventoryItemView> {
        let mut out: Vec<InventoryItemView> = inventory
            .iter()
            .filter_map(|(&id, &count)| {
                if count == 0 {
                    return None;
                }
                let def = self.items.get(id as usize)?;
                Some(InventoryItemView {
                    id: def.id,
                    key: def.key.clone(),
                    name: def.name.clone(),
                    category: def.category.as_str().to_string(),
                    count,
                    heal: def.heal,
                    hunger: def.hunger,
                    damage: def.damage,
                    defense: def.defense,
                    color: def.color,
                })
            })
            .collect();
        out.sort_by(|a, b| a.category.cmp(&b.category).then_with(|| a.name.cmp(&b.name)));
        out
    }

    pub fn build_craftable_views(
        &self,
        inventory: &HashMap<u32, u16>,
        pinned_recipe: Option<u32>,
        search: &str,
        category_filter: Option<&str>,
    ) -> Vec<CraftableView> {
        let q = search.trim().to_lowercase();
        let mut views: Vec<CraftableView> = self
            .recipes
            .iter()
            .filter_map(|r| {
                let out = &self.items[r.output_id as usize];
                if let Some(cat) = category_filter {
                    if !cat.is_empty() && cat != "All" && out.category.as_str() != cat {
                        return None;
                    }
                }
                if !q.is_empty() && !out.name.to_lowercase().contains(&q) {
                    return None;
                }
                let mut can_craft = true;
                let mut ings = Vec::with_capacity(r.ingredients.len());
                for ing in &r.ingredients {
                    let have = *inventory.get(&ing.item_id).unwrap_or(&0);
                    if have < ing.count {
                        can_craft = false;
                    }
                    let iname = self.items[ing.item_id as usize].name.clone();
                    ings.push((iname, have, ing.count));
                }
                Some(CraftableView {
                    recipe_id: r.id,
                    output_id: r.output_id,
                    name: out.name.clone(),
                    category: out.category.as_str().to_string(),
                    can_craft,
                    pinned: pinned_recipe == Some(r.id),
                    ingredients: ings,
                })
            })
            .collect();

        // Minecraft-style: pinned first, then craftable, then alphabetical
        views.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b.can_craft.cmp(&a.can_craft))
                .then_with(|| a.name.cmp(&b.name))
        });
        views
    }
}
