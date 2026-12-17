use super::*;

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
pub struct AuthRecord {
    pub name: String,
    pub uuid: String,
    pub mode: String,
    #[serde(default)]
    pub salt: String,
    #[serde(default)]
    pub password_hash: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AuthStore {
    pub players: HashMap<String, AuthRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthStage {
    ChooseMode,
    NeedRegister,
    NeedLogin,
    Authenticated,
}

#[derive(Debug, Clone)]
pub struct AuthSession {
    pub mode: Option<String>,
    pub stage: AuthStage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamData {
    pub name: String,
    pub leader: String,
    pub members: Vec<String>,
    #[serde(default)]
    pub friendly_fire: bool,
    #[serde(default)]
    pub created_at: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TeamStore {
    /// lowercase team name -> team data
    pub teams: HashMap<String, TeamData>,
    /// player uuid -> lowercase team name
    pub player_team: HashMap<String, String>,
    /// invited player uuid -> list of lowercase team names
    pub invites: HashMap<String, Vec<String>>,
}

impl TeamStore {
    #[must_use]
    pub fn team_of(&self, uuid: &str) -> Option<&TeamData> {
        self.player_team.get(uuid).and_then(|key| self.teams.get(key))
    }

    #[must_use]
    pub fn tag_for(&self, uuid: &str) -> String {
        self.team_of(uuid)
            .map_or_else(String::new, |team| format!("&8[&d{}&8] ", team.name))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankData {
    pub id: String,
    pub prefix: String,
    pub priority: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankStore {
    #[serde(default = "default_rank_name")]
    pub default_rank: String,
    #[serde(default = "default_ranks")]
    pub ranks: HashMap<String, RankData>,
    #[serde(default)]
    pub player_ranks: HashMap<String, Vec<String>>,
}

fn default_rank_name() -> String {
    "default".to_string()
}

fn default_ranks() -> HashMap<String, RankData> {
    [
        ("default", "&7", 0),
        ("vip", "&a&lVIP &r", 10),
        ("svip", "&b&lSVIP &r", 20),
        ("mvp", "&d&lMVP &r", 30),
        ("owner", "&c&lOWNER &r", 100),
    ]
    .into_iter()
    .map(|(id, prefix, priority)| {
        (
            id.to_string(),
            RankData {
                id: id.to_string(),
                prefix: prefix.to_string(),
                priority,
            },
        )
    })
    .collect()
}

impl Default for RankStore {
    fn default() -> Self {
        Self {
            default_rank: default_rank_name(),
            ranks: default_ranks(),
            player_ranks: HashMap::new(),
        }
    }
}

impl RankStore {
    pub fn ensure_defaults(&mut self) {
        if self.default_rank.trim().is_empty() {
            self.default_rank = default_rank_name();
        }
        if !self.ranks.contains_key(&self.default_rank) {
            let id = self.default_rank.clone();
            self.ranks.insert(
                id.clone(),
                RankData {
                    id,
                    prefix: "&7".to_string(),
                    priority: 0,
                },
            );
        }
        let valid: HashSet<String> = self.ranks.keys().cloned().collect();
        for ids in self.player_ranks.values_mut() {
            ids.retain(|id| valid.contains(id));
            let mut seen = HashSet::new();
            ids.retain(|id| seen.insert(id.clone()));
        }
    }

    #[must_use]
    pub fn best_rank_for(&self, uuid: &str) -> Option<&RankData> {
        let mut best: Option<&RankData> = None;
        if let Some(ids) = self.player_ranks.get(uuid) {
            for rank in ids.iter().filter_map(|id| self.ranks.get(id)) {
                if best.is_none_or(|current| rank.priority > current.priority) {
                    best = Some(rank);
                }
            }
        }
        best.or_else(|| self.ranks.get(&self.default_rank))
    }

    #[must_use]
    pub fn priority_for(&self, uuid: &str) -> i32 {
        self.best_rank_for(uuid).map_or(0, |rank| rank.priority)
    }

    #[must_use]
    pub fn prefix_for(&self, uuid: &str) -> String {
        let Some(rank) = self.best_rank_for(uuid) else {
            return String::new();
        };
        let mut prefix = rank.prefix.clone();
        if !prefix.is_empty() && !prefix.ends_with(' ') {
            prefix.push(' ');
        }
        prefix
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
    #[serde(default)]
    pub expired_claims: HashMap<String, Vec<AuctionListing>>,
}

impl Default for AuctionStore {
    fn default() -> Self {
        Self {
            next_id: 1,
            listings: HashMap::new(),
            expired_claims: HashMap::new(),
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
        page: usize,
        slot_listings: HashMap<usize, u64>,
        return_state: AhBrowseState,
    },
}

#[derive(Debug, Clone)]
pub struct PendingSignSearch {
    pub sign_pos: pumpkin_plugin_api::common::BlockPos,
    pub return_state: AhBrowseState,
    pub created_at: u64,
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
    pub last_tab_name: String,
    pub last_footer: String,
    pub last_tab_order: i32,
    pub last_name: String,
    pub last_rank_prefix: String,
    pub last_team_tag: String,
    pub last_balance: f64,
    pub last_kills: u64,
    pub last_deaths: u64,
    pub last_bounty: f64,
    pub last_online: u32,
    pub last_tps_text: String,
    pub last_tps_color: &'static str,
    pub last_ping: u32,
    pub last_header: String,
    pub last_title: String,
    pub last_settings_version: u64,
}
