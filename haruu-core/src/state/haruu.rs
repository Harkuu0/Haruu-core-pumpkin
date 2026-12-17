use super::*;
use crate::settings::HaruuSettings;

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
    pub auth: AuthStore,
    pub auth_sessions: HashMap<String, AuthSession>,
    pub auth_forms: HashMap<String, (u32, bool)>,
    pub settings: HaruuSettings,
    pub settings_version: u64,
    pub teams: TeamStore,
    pub ranks: RankStore,
    pub dirty_config: bool,
    pub dirty_economy: bool,
    pub dirty_homes: bool,
    pub dirty_auctions: bool,
    pub dirty_auth: bool,
    pub dirty_teams: bool,
    pub dirty_ranks: bool,
}

impl HaruuState {
    pub(super) fn new(data_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&data_dir);
        let config = load_or_create(&data_dir.join("config.json"), CoreConfig::default);
        let shop = load_or_create(&data_dir.join("shop.json"), ShopConfig::default);
        let prices = load_or_create(&data_dir.join("prices.json"), PricesConfig::default);
        let economy: EconomyStore = load_or_create(&data_dir.join("economy.json"), EconomyStore::default);
        let homes: HomesStore = load_or_create(&data_dir.join("homes.json"), HomesStore::default);
        let auctions: AuctionStore = load_or_create(&data_dir.join("auctions.json"), AuctionStore::default);
        let auth: AuthStore = load_or_create(&data_dir.join("auth.json"), AuthStore::default);
        let teams: TeamStore = load_or_create(&data_dir.join("teams.json"), TeamStore::default);
        let ranks: RankStore = load_or_create(&data_dir.join("ranks.json"), RankStore::default);
        let settings = HaruuSettings::load(&data_dir.join("settings.js"));
        crate::i18n::set_language(settings.language);

        let mut state = Self {
            data_dir,
            config,
            shop,
            prices,
            economy,
            name_to_uuid: HashMap::new(),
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
            auth,
            auth_sessions: HashMap::new(),
            auth_forms: HashMap::new(),
            settings,
            settings_version: 0,
            teams,
            ranks,
            dirty_config: false,
            dirty_economy: false,
            dirty_homes: false,
            dirty_auctions: false,
            dirty_auth: false,
            dirty_teams: false,
            dirty_ranks: false,
        };
        state.sanitize();
        state
    }
    fn sanitize(&mut self) {
        let defaults = CoreConfig::default();
        if !self.config.starting_balance.is_finite() || self.config.starting_balance < 0.0 {
            self.config.starting_balance = defaults.starting_balance;
        }
        self.config.rtp_radius = self.config.rtp_radius.clamp(100, 1_000_000);
        self.config.combat_tag_seconds = self.config.combat_tag_seconds.min(86_400);
        self.config.teleport_warmup_seconds = self.config.teleport_warmup_seconds.min(120);
        self.config.ah_duration_seconds = self.config.ah_duration_seconds.max(60);
        if !self.config.ah_listing_fee.is_finite() || self.config.ah_listing_fee < 0.0 {
            self.config.ah_listing_fee = 0.0;
        }
        for category in &mut self.shop.categories {
            category.items.retain(|item| item.price.is_finite() && item.price > 0.0);
        }
        self.prices.prices.retain(|_, price| price.is_finite() && *price > 0.0);
        for account in self.economy.accounts.values_mut() {
            if !account.balance.is_finite() || account.balance < 0.0 {
                account.balance = 0.0;
            }
            if !account.bounty.is_finite() || account.bounty < 0.0 {
                account.bounty = 0.0;
            }
        }
        let invalid_listings: Vec<u64> = self
            .auctions
            .listings
            .values()
            .filter(|listing| !listing.price.is_finite() || listing.price <= 0.0)
            .map(|listing| listing.id)
            .collect();
        for id in invalid_listings {
            if let Some(listing) = self.auctions.listings.remove(&id) {
                self.auctions
                    .expired_claims
                    .entry(listing.seller_uuid.clone())
                    .or_default()
                    .push(listing);
            }
        }
        self.name_to_uuid.clear();
        for account in self.economy.accounts.values() {
            self.name_to_uuid
                .insert(account.name.to_lowercase(), account.uuid.clone());
        }
        for record in self.auth.players.values_mut() {
            record.mode = if record.mode.eq_ignore_ascii_case("premium") {
                "premium".to_string()
            } else {
                "offline".to_string()
            };
        }
        self.ranks.ensure_defaults();
    }

    pub fn reload_configs(&mut self) -> Result<(), String> {
        self.config = load_or_create(&self.data_dir.join("config.json"), CoreConfig::default);
        self.shop = load_or_create(&self.data_dir.join("shop.json"), ShopConfig::default);
        self.prices = load_or_create(&self.data_dir.join("prices.json"), PricesConfig::default);
        self.settings = HaruuSettings::load(&self.data_dir.join("settings.js"));
        crate::i18n::set_language(self.settings.language);
        self.settings_version = self.settings_version.wrapping_add(1);
        self.sanitize();
        Ok(())
    }
    pub fn save_config(&mut self) {
        self.dirty_config = true;
    }

    pub fn save_economy(&mut self) {
        self.dirty_economy = true;
    }

    pub fn save_homes(&mut self) {
        self.dirty_homes = true;
    }

    pub fn save_auctions(&mut self) {
        self.dirty_auctions = true;
    }

    pub fn save_auth(&mut self) {
        self.dirty_auth = true;
    }

    pub fn save_teams(&mut self) {
        self.dirty_teams = true;
    }

    pub fn save_ranks(&mut self) {
        self.dirty_ranks = true;
    }
    pub fn ensure_account(&mut self, uuid: &str, name: &str) -> &mut PlayerAccount {
        let needs_update = self
            .economy
            .accounts
            .get(uuid)
            .is_none_or(|acc| acc.name != name);
        if needs_update {
            self.dirty_economy = true;
            let lower_name = name.to_lowercase();
            self.name_to_uuid
                .retain(|key, mapped| mapped != uuid || key == &lower_name);
            self.name_to_uuid
                .insert(lower_name, uuid.to_string());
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
        }
        self.economy
            .accounts
            .get_mut(uuid)
            .expect("account was inserted above")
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
}
