use super::*;

pub const MAX_HOMES: usize = 5;
pub const COMBAT_TAG_SECS: u64 = 15;
pub const TELEPORT_WARMUP_SECS: u64 = 3;
pub const AH_DEFAULT_DURATION_SECS: u64 = 48 * 3600;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpawnPoint {
    pub world: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreConfig {
    pub end_locked: bool,
    pub starting_balance: f64,
    pub rtp_radius: i32,
    pub rtp_require_generated_chunks: bool,
    pub combat_tag_seconds: u64,
    pub teleport_warmup_seconds: u64,
    pub ah_duration_seconds: u64,
    pub ah_listing_fee: f64,
    pub spawn: Option<SpawnPoint>,
}

impl Default for CoreConfig {
    fn default() -> Self {
        Self {
            end_locked: false,
            starting_balance: 500.0,
            rtp_radius: 1500, // 3000x3000 (-1500..1500)
            rtp_require_generated_chunks: true,
            combat_tag_seconds: COMBAT_TAG_SECS,
            teleport_warmup_seconds: TELEPORT_WARMUP_SECS,
            ah_duration_seconds: AH_DEFAULT_DURATION_SECS,
            ah_listing_fee: 0.0,
            spawn: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShopItemConfig {
    pub slot: u32,
    pub material: String,
    pub name: String,
    pub price: f64,
    #[serde(default)]
    pub lore: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShopCategoryConfig {
    pub id: String,
    pub slot: u32,
    pub icon: String,
    pub name: String,
    #[serde(default)]
    pub lore: Vec<String>,
    pub items: Vec<ShopItemConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShopConfig {
    pub main_title: String,
    pub categories: Vec<ShopCategoryConfig>,
}

impl Default for ShopConfig {
    fn default() -> Self {
        Self {
            main_title: "&5&lHARUUMC &8| &dShop".to_string(),
            categories: vec![
                ShopCategoryConfig {
                    id: "end".to_string(),
                    slot: 11,
                    icon: "minecraft:end_stone".to_string(),
                    name: "&5&lEND".to_string(),
                    lore: vec!["&7Vật phẩm chiều không gian The End".to_string()],
                    items: vec![
                        ShopItemConfig { slot: 9, material: "minecraft:end_stone".into(), name: "&fEnd Stone".into(), price: 15.0, lore: vec![] },
                        ShopItemConfig { slot: 10, material: "minecraft:end_stone_bricks".into(), name: "&fEnd Stone Bricks".into(), price: 20.0, lore: vec![] },
                        ShopItemConfig { slot: 11, material: "minecraft:purpur_block".into(), name: "&dPurpur Block".into(), price: 25.0, lore: vec![] },
                        ShopItemConfig { slot: 12, material: "minecraft:chorus_fruit".into(), name: "&dChorus Fruit".into(), price: 45.0, lore: vec![] },
                        ShopItemConfig { slot: 13, material: "minecraft:ender_pearl".into(), name: "&3Ender Pearl".into(), price: 120.0, lore: vec![] },
                        ShopItemConfig { slot: 14, material: "minecraft:shulker_shell".into(), name: "&5Shulker Shell".into(), price: 1500.0, lore: vec![] },
                    ],
                },
                ShopCategoryConfig {
                    id: "nether".to_string(),
                    slot: 12,
                    icon: "minecraft:netherrack".to_string(),
                    name: "&c&lNETHER".to_string(),
                    lore: vec!["&7Nguyên liệu Nether & Pha thuốc".to_string()],
                    items: vec![
                        ShopItemConfig { slot: 9, material: "minecraft:blaze_rod".into(), name: "&6Blaze Rod".into(), price: 90.0, lore: vec![] },
                        ShopItemConfig { slot: 10, material: "minecraft:nether_wart".into(), name: "&cNether Wart".into(), price: 35.0, lore: vec![] },
                        ShopItemConfig { slot: 11, material: "minecraft:glowstone_dust".into(), name: "&eGlowstone Dust".into(), price: 40.0, lore: vec![] },
                        ShopItemConfig { slot: 12, material: "minecraft:magma_cream".into(), name: "&6Magma Cream".into(), price: 65.0, lore: vec![] },
                        ShopItemConfig { slot: 13, material: "minecraft:ghast_tear".into(), name: "&fGhast Tear".into(), price: 220.0, lore: vec![] },
                        ShopItemConfig { slot: 14, material: "minecraft:quartz".into(), name: "&fNether Quartz".into(), price: 25.0, lore: vec![] },
                        ShopItemConfig { slot: 15, material: "minecraft:soul_sand".into(), name: "&8Soul Sand".into(), price: 20.0, lore: vec![] },
                        ShopItemConfig { slot: 16, material: "minecraft:magma_block".into(), name: "&6Magma Block".into(), price: 35.0, lore: vec![] },
                        ShopItemConfig { slot: 17, material: "minecraft:crying_obsidian".into(), name: "&5Crying Obsidian".into(), price: 180.0, lore: vec![] },
                    ],
                },
                ShopCategoryConfig {
                    id: "gear".to_string(),
                    slot: 13,
                    icon: "minecraft:totem_of_undying".to_string(),
                    name: "&6&lGEAR".to_string(),
                    lore: vec!["&7Trang bị PvP Sword & Mace (Không CPvP)".to_string()],
                    items: vec![
                        ShopItemConfig { slot: 9, material: "minecraft:obsidian".into(), name: "&5Obsidian".into(), price: 80.0, lore: vec![] },
                        ShopItemConfig { slot: 10, material: "minecraft:totem_of_undying".into(), name: "&6Totem of Undying".into(), price: 3500.0, lore: vec![] },
                        ShopItemConfig { slot: 11, material: "minecraft:ender_pearl".into(), name: "&3Ender Pearl".into(), price: 120.0, lore: vec![] },
                        ShopItemConfig { slot: 12, material: "minecraft:golden_apple".into(), name: "&eGolden Apple".into(), price: 350.0, lore: vec![] },
                        ShopItemConfig { slot: 13, material: "minecraft:experience_bottle".into(), name: "&aBottle o' Enchanting".into(), price: 75.0, lore: vec![] },
                        ShopItemConfig { slot: 14, material: "minecraft:arrow".into(), name: "&fArrow".into(), price: 12.0, lore: vec![] },
                        ShopItemConfig { slot: 15, material: "minecraft:wind_charge".into(), name: "&bWind Charge".into(), price: 150.0, lore: vec![] },
                        ShopItemConfig { slot: 16, material: "minecraft:mace".into(), name: "&dMace".into(), price: 25000.0, lore: vec!["&7Vũ khí Mace PvP hợp lệ".into()] },
                    ],
                },
                ShopCategoryConfig {
                    id: "food".to_string(),
                    slot: 14,
                    icon: "minecraft:cooked_beef".to_string(),
                    name: "&a&lFOOD".to_string(),
                    lore: vec!["&7Thức ăn sinh tồn & hồi phục".to_string()],
                    items: vec![
                        ShopItemConfig { slot: 9, material: "minecraft:baked_potato".into(), name: "&6Baked Potato".into(), price: 8.0, lore: vec![] },
                        ShopItemConfig { slot: 10, material: "minecraft:sweet_berries".into(), name: "&cSweet Berries".into(), price: 6.0, lore: vec![] },
                        ShopItemConfig { slot: 11, material: "minecraft:melon_slice".into(), name: "&aMelon Slice".into(), price: 6.0, lore: vec![] },
                        ShopItemConfig { slot: 12, material: "minecraft:carrot".into(), name: "&6Carrot".into(), price: 8.0, lore: vec![] },
                        ShopItemConfig { slot: 13, material: "minecraft:apple".into(), name: "&cApple".into(), price: 10.0, lore: vec![] },
                        ShopItemConfig { slot: 14, material: "minecraft:cooked_chicken".into(), name: "&eCooked Chicken".into(), price: 14.0, lore: vec![] },
                        ShopItemConfig { slot: 15, material: "minecraft:cooked_beef".into(), name: "&cSteak".into(), price: 18.0, lore: vec![] },
                        ShopItemConfig { slot: 16, material: "minecraft:golden_carrot".into(), name: "&6Golden Carrot".into(), price: 65.0, lore: vec![] },
                        ShopItemConfig { slot: 17, material: "minecraft:golden_apple".into(), name: "&eGolden Apple".into(), price: 350.0, lore: vec![] },
                    ],
                },
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PricesConfig {
    pub prices: HashMap<String, f64>,
}

impl Default for PricesConfig {
    fn default() -> Self {
        let mut prices = HashMap::new();
        let entries = [
            // Farmables
            ("minecraft:cactus", 6.0),
            ("minecraft:sugar_cane", 5.0),
            ("minecraft:bamboo", 3.0),
            ("minecraft:kelp", 3.5),
            ("minecraft:dried_kelp", 4.5),
            ("minecraft:melon_slice", 3.0),
            ("minecraft:pumpkin", 10.0),
            ("minecraft:wheat", 5.0),
            ("minecraft:carrot", 4.0),
            ("minecraft:potato", 4.0),
            ("minecraft:beetroot", 4.5),
            ("minecraft:sweet_berries", 3.0),
            ("minecraft:nether_wart", 12.0),
            ("minecraft:chorus_fruit", 18.0),
            // Mob drops
            ("minecraft:bone", 8.0),
            ("minecraft:rotten_flesh", 4.0),
            ("minecraft:string", 6.0),
            ("minecraft:spider_eye", 8.0),
            ("minecraft:gunpowder", 14.0),
            ("minecraft:ender_pearl", 35.0),
            ("minecraft:blaze_rod", 30.0),
            ("minecraft:slime_ball", 16.0),
            ("minecraft:ghast_tear", 75.0),
            ("minecraft:magma_cream", 22.0),
            ("minecraft:phantom_membrane", 45.0),
            ("minecraft:leather", 9.0),
            ("minecraft:feather", 5.0),
            // Minerals & Ores
            ("minecraft:coal", 8.0),
            ("minecraft:raw_copper", 7.0),
            ("minecraft:copper_ingot", 9.0),
            ("minecraft:raw_iron", 14.0),
            ("minecraft:iron_ingot", 18.0),
            ("minecraft:raw_gold", 22.0),
            ("minecraft:gold_ingot", 28.0),
            ("minecraft:redstone", 8.0),
            ("minecraft:lapis_lazuli", 10.0),
            ("minecraft:quartz", 10.0),
            ("minecraft:emerald", 45.0),
            ("minecraft:diamond", 120.0),
            ("minecraft:ancient_debris", 450.0),
            ("minecraft:netherite_scrap", 500.0),
            ("minecraft:netherite_ingot", 2200.0),
            ("minecraft:amethyst_shard", 15.0),
        ];
        for (k, v) in entries {
            prices.insert(k.to_string(), v);
        }
        Self { prices }
    }
}

