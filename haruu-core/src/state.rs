use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

use pumpkin_plugin_api::{
    common::{NbtTag, NbtTree, Position},
    inventory::Inventory,
};
use serde::{Deserialize, Serialize};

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerAccount {
    pub uuid: String,
    pub name: String,
    pub balance: f64,
    pub kills: u64,
    pub deaths: u64,
    pub bounty: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EconomyStore {
    pub accounts: HashMap<String, PlayerAccount>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomeLocation {
    pub name: String,
    pub world: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HomesStore {
    /// uuid -> map<lowercase_home_name, HomeLocation>
    pub homes: HashMap<String, HashMap<String, HomeLocation>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum SerNbtTag {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<i8>),
    StringTag(String),
    ListTag(Vec<u32>),
    Compound(Vec<(String, u32)>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerNbtTree {
    pub root: u32,
    pub tags: Vec<SerNbtTag>,
}

impl From<&NbtTree> for SerNbtTree {
    fn from(tree: &NbtTree) -> Self {
        let tags = tree
            .tags
            .iter()
            .map(|t| match t {
                NbtTag::Byte(v) => SerNbtTag::Byte(*v),
                NbtTag::Short(v) => SerNbtTag::Short(*v),
                NbtTag::Int(v) => SerNbtTag::Int(*v),
                NbtTag::Long(v) => SerNbtTag::Long(*v),
                NbtTag::Float(v) => SerNbtTag::Float(*v),
                NbtTag::Double(v) => SerNbtTag::Double(*v),
                NbtTag::ByteArray(v) => SerNbtTag::ByteArray(v.clone()),
                NbtTag::StringTag(v) => SerNbtTag::StringTag(v.clone()),
                NbtTag::ListTag(v) => SerNbtTag::ListTag(v.clone()),
                NbtTag::Compound(v) => SerNbtTag::Compound(
                    v.iter().map(|e| (e.key.clone(), e.value)).collect(),
                ),
                NbtTag::IntArray(v) => SerNbtTag::IntArray(v.clone()),
                NbtTag::LongArray(v) => SerNbtTag::LongArray(v.clone()),
            })
            .collect();
        Self {
            root: tree.root,
            tags,
        }
    }
}

impl From<&SerNbtTree> for NbtTree {
    fn from(tree: &SerNbtTree) -> Self {
        use pumpkin_plugin_api::common::NbtEntry;
        let tags = tree
            .tags
            .iter()
            .map(|t| match t {
                SerNbtTag::Byte(v) => NbtTag::Byte(*v),
                SerNbtTag::Short(v) => NbtTag::Short(*v),
                SerNbtTag::Int(v) => NbtTag::Int(*v),
                SerNbtTag::Long(v) => NbtTag::Long(*v),
                SerNbtTag::Float(v) => NbtTag::Float(*v),
                SerNbtTag::Double(v) => NbtTag::Double(*v),
                SerNbtTag::ByteArray(v) => NbtTag::ByteArray(v.clone()),
                SerNbtTag::StringTag(v) => NbtTag::StringTag(v.clone()),
                SerNbtTag::ListTag(v) => NbtTag::ListTag(v.clone()),
                SerNbtTag::Compound(v) => NbtTag::Compound(
                    v.iter()
                        .map(|(k, val)| NbtEntry {
                            key: k.clone(),
                            value: *val,
                        })
                        .collect(),
                ),
                SerNbtTag::IntArray(v) => NbtTag::IntArray(v.clone()),
                SerNbtTag::LongArray(v) => NbtTag::LongArray(v.clone()),
            })
            .collect();
        Self {
            root: tree.root,
            tags,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuctionListing {
    pub id: u64,
    pub seller_uuid: String,
    pub seller_name: String,
    pub price: f64,
    pub item_key: String,
    pub display_name: String,
    pub count: u8,
    pub created_at: u64,
    pub expires_at: u64,
    pub item_nbt: SerNbtTree,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuctionStore {
    pub next_id: u64,
    pub listings: HashMap<u64, AuctionListing>,
}

impl Default for AuctionStore {
    fn default() -> Self {
        Self {
            next_id: 1,
            listings: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AhSortMode {
    HighestPrice,
    LowestPrice,
    MostListedNewest,
    MostRelevant,
}

impl AhSortMode {
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::HighestPrice => Self::LowestPrice,
            Self::LowestPrice => Self::MostListedNewest,
            Self::MostListedNewest => Self::MostRelevant,
            Self::MostRelevant => Self::HighestPrice,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::HighestPrice => "Giá cao nhất",
            Self::LowestPrice => "Giá thấp nhất",
            Self::MostListedNewest => "Đưa lên gần nhất / Mới nhất",
            Self::MostRelevant => "Liên quan nhất",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AhBrowseState {
    pub page: usize,
    pub sort: AhSortMode,
    pub query: Option<String>,
}

impl Default for AhBrowseState {
    fn default() -> Self {
        Self {
            page: 1,
            sort: AhSortMode::MostListedNewest,
            query: None,
        }
    }
}

pub enum ActiveGui {
    ShopMain,
    ShopCategory {
        category_id: String,
    },
    ShopConfirm {
        category_id: String,
        item: ShopItemConfig,
    },
    SellBox {
        inventory: Arc<Inventory>,
    },
    AhMain {
        page: usize,
        sort: AhSortMode,
        query: Option<String>,
        slot_listings: HashMap<usize, u64>,
    },
    AhConfirm {
        listing_id: u64,
        return_state: AhBrowseState,
    },
    AhMyListings {
        slot_listings: HashMap<usize, u64>,
        return_state: AhBrowseState,
    },
}

#[derive(Debug, Clone)]
pub struct PendingSignSearch {
    pub sign_pos: pumpkin_plugin_api::common::BlockPos,
    pub return_state: AhBrowseState,
}

#[derive(Debug, Clone)]
pub struct CombatTag {
    pub expires_at: u64,
    pub last_attacker_uuid: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TpaRequest {
    pub requester_uuid: String,
    pub requester_name: String,
    pub expires_at: u64,
}

#[derive(Debug, Clone)]
pub struct PendingTeleport {
    pub id: u64,
    pub start_pos: Position,
    pub dest_world: String,
    pub dest_pos: Position,
    pub dest_yaw: f32,
    pub dest_pitch: f32,
    pub label: String,
}

#[derive(Debug, Default)]
pub struct HudPlayerState {
    pub initialized: bool,
    pub objective_name: String,
    pub prev_lines: Vec<String>,
}

pub struct HaruuState {
    pub data_dir: PathBuf,
    pub config: CoreConfig,
    pub shop: ShopConfig,
    pub prices: PricesConfig,
    pub economy: EconomyStore,
    pub name_to_uuid: HashMap<String, String>,
    pub homes: HomesStore,
    pub auctions: AuctionStore,
    pub active_guis: HashMap<String, ActiveGui>,
    pub ah_browse: HashMap<String, AhBrowseState>,
    pub pending_sign_search: HashMap<String, PendingSignSearch>,
    pub combat_tags: HashMap<String, CombatTag>,
    pub tpa_requests: HashMap<String, TpaRequest>,
    pub pending_teleports: HashMap<String, PendingTeleport>,
    pub next_teleport_id: u64,
    pub hud_states: HashMap<String, HudPlayerState>,
}

impl HaruuState {
    fn new(data_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&data_dir);
        let config = load_or_create(&data_dir.join("config.json"), CoreConfig::default);
        let shop = load_or_create(&data_dir.join("shop.json"), ShopConfig::default);
        let prices = load_or_create(&data_dir.join("prices.json"), PricesConfig::default);
        let economy: EconomyStore = load_or_create(&data_dir.join("economy.json"), EconomyStore::default);
        let homes: HomesStore = load_or_create(&data_dir.join("homes.json"), HomesStore::default);
        let auctions: AuctionStore = load_or_create(&data_dir.join("auctions.json"), AuctionStore::default);

        let mut name_to_uuid = HashMap::with_capacity(economy.accounts.len());
        for acc in economy.accounts.values() {
            name_to_uuid.insert(acc.name.to_lowercase(), acc.uuid.clone());
        }

        Self {
            data_dir,
            config,
            shop,
            prices,
            economy,
            name_to_uuid,
            homes,
            auctions,
            active_guis: HashMap::new(),
            ah_browse: HashMap::new(),
            pending_sign_search: HashMap::new(),
            combat_tags: HashMap::new(),
            tpa_requests: HashMap::new(),
            pending_teleports: HashMap::new(),
            next_teleport_id: 1,
            hud_states: HashMap::new(),
        }
    }

    pub fn reload_configs(&mut self) -> Result<(), String> {
        self.config = load_or_create(&self.data_dir.join("config.json"), CoreConfig::default);
        self.shop = load_or_create(&self.data_dir.join("shop.json"), ShopConfig::default);
        self.prices = load_or_create(&self.data_dir.join("prices.json"), PricesConfig::default);
        Ok(())
    }

    pub fn save_config(&self) {
        save_json(&self.data_dir.join("config.json"), &self.config);
    }

    pub fn save_economy(&self) {
        save_json(&self.data_dir.join("economy.json"), &self.economy);
    }

    pub fn save_homes(&self) {
        save_json(&self.data_dir.join("homes.json"), &self.homes);
    }

    pub fn save_auctions(&self) {
        save_json(&self.data_dir.join("auctions.json"), &self.auctions);
    }

    pub fn ensure_account(&mut self, uuid: &str, name: &str) -> &mut PlayerAccount {
        let lower_name = name.to_lowercase();
        self.name_to_uuid.insert(lower_name, uuid.to_string());
        let start_bal = self.config.starting_balance;
        let acc = self.economy.accounts.entry(uuid.to_string()).or_insert_with(|| {
            PlayerAccount {
                uuid: uuid.to_string(),
                name: name.to_string(),
                balance: start_bal,
                kills: 0,
                deaths: 0,
                bounty: 0.0,
            }
        });
        if acc.name != name {
            acc.name = name.to_string();
        }
        acc
    }

    #[must_use]
    pub fn resolve_uuid(&self, name_or_uuid: &str) -> Option<String> {
        if self.economy.accounts.contains_key(name_or_uuid) {
            return Some(name_or_uuid.to_string());
        }
        self.name_to_uuid.get(&name_or_uuid.to_lowercase()).cloned()
    }

    #[must_use]
    pub fn is_combat_tagged(&self, uuid: &str) -> Option<u64> {
        let now = now_secs();
        self.combat_tags.get(uuid).and_then(|t| {
            if t.expires_at > now {
                Some(t.expires_at - now)
            } else {
                None
            }
        })
    }

    pub fn prune_expired_auctions(&mut self) -> usize {
        let now = now_secs();
        let before = self.auctions.listings.len();
        self.auctions.listings.retain(|_, l| l.expires_at > now);
        let removed = before.saturating_sub(self.auctions.listings.len());
        if removed > 0 {
            self.save_auctions();
        }
        removed
    }
}

static STATE: OnceLock<Mutex<HaruuState>> = OnceLock::new();

pub fn init_state(data_dir: PathBuf) {
    let _ = STATE.set(Mutex::new(HaruuState::new(data_dir)));
}

pub fn with_state<F, R>(f: F) -> R
where
    F: FnOnce(&mut HaruuState) -> R,
{
    let mutex = STATE.get().expect("HaruuState must be initialized in on_load");
    let mut guard = mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    f(&mut guard)
}

#[must_use]
pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[must_use]
pub fn normalize_key(key: &str) -> String {
    if key.contains(':') {
        key.to_lowercase()
    } else {
        format!("minecraft:{}", key.to_lowercase())
    }
}

fn load_or_create<T: Serialize + for<'de> Deserialize<'de>>(
    path: &PathBuf,
    default_fn: fn() -> T,
) -> T {
    if let Ok(raw) = fs::read_to_string(path)
        && let Ok(parsed) = serde_json::from_str::<T>(&raw)
    {
        return parsed;
    }
    let val = default_fn();
    save_json(path, &val);
    val
}

fn save_json<T: Serialize>(path: &PathBuf, val: &T) {
    if let Ok(json) = serde_json::to_string_pretty(val) {
        let _ = fs::write(path, json);
    }
}
