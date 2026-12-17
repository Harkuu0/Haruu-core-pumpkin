use pumpkin_plugin_api::scheduler;

use crate::state::{HaruuState, now_secs, save_json, with_state};

impl HaruuState {
    pub fn flush_dirty(&mut self) {
        if self.dirty_config
            && save_json(&self.data_dir.join("config.json"), &self.config)
        {
            self.dirty_config = false;
        }
        if self.dirty_economy
            && save_json(&self.data_dir.join("economy.json"), &self.economy)
        {
            self.dirty_economy = false;
        }
        if self.dirty_homes
            && save_json(&self.data_dir.join("homes.json"), &self.homes)
        {
            self.dirty_homes = false;
        }
        if self.dirty_auctions
            && save_json(&self.data_dir.join("auctions.json"), &self.auctions)
        {
            self.dirty_auctions = false;
        }
        if self.dirty_auth && save_json(&self.data_dir.join("auth.json"), &self.auth) {
            self.dirty_auth = false;
        }
        if self.dirty_teams && save_json(&self.data_dir.join("teams.json"), &self.teams) {
            self.dirty_teams = false;
        }
        if self.dirty_ranks && save_json(&self.data_dir.join("ranks.json"), &self.ranks) {
            self.dirty_ranks = false;
        }
    }

    pub fn save_all(&mut self) {
        self.save_config();
        self.save_economy();
        self.save_homes();
        self.save_auctions();
        self.save_auth();
        self.save_teams();
        self.save_ranks();
        self.flush_dirty();
    }

    pub fn prune_runtime_state(&mut self) {
        let now = now_secs();
        self.combat_tags.retain(|_, tag| tag.expires_at > now);
        self.tpa_requests.retain(|_, req| req.expires_at >= now);
        self.pending_sign_search
            .retain(|_, search| now.saturating_sub(search.created_at) < 300);
    }

    pub fn prune_expired_auctions(&mut self) -> usize {
        let now = now_secs();
        let expired_ids: Vec<u64> = self
            .auctions
            .listings
            .values()
            .filter(|listing| listing.expires_at <= now)
            .map(|listing| listing.id)
            .collect();
        for id in &expired_ids {
            if let Some(listing) = self.auctions.listings.remove(id) {
                self.auctions
                    .expired_claims
                    .entry(listing.seller_uuid.clone())
                    .or_default()
                    .push(listing);
            }
        }
        if !expired_ids.is_empty() {
            self.save_auctions();
        }
        expired_ids.len()
    }
}

pub fn start_maintenance_tasks() {
    scheduler::schedule_repeating_task(200, 200, |_server| async move {
        with_state(|s| {
            s.prune_runtime_state();
            s.flush_dirty();
        });
    });
    scheduler::schedule_repeating_task(1200, 1200, |_server| async move {
        with_state(|s| {
            s.prune_expired_auctions();
        });
    });
}
