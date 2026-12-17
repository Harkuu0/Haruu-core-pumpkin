use super::*;

// -----------------------------------------------------------------------------
// Events: Join account init, Banknote redeem, Kill/Death/Bounty tracking
// -----------------------------------------------------------------------------

pub fn register_events(context: &pumpkin_plugin_api::Context) {
    context.register_event_handler::<PlayerJoinEvent, _>(JoinAccountHandler, EventPriority::Normal, false);
    context.register_event_handler::<PlayerInteractEvent, _>(BanknoteRedeemHandler, EventPriority::Normal, true);
    context.register_event_handler::<EntityDamageByEntityEvent, _>(PvpDamageTracker, EventPriority::Normal, false);
    context.register_event_handler::<PlayerDeathEvent, _>(DeathBountyHandler, EventPriority::Normal, false);
}

struct JoinAccountHandler;
impl EventHandler<PlayerJoinEvent> for JoinAccountHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        let Ok(ev) = event.get() else { return };
        let uuid = ev.player.get_id().to_string();
        let name = ev.player.get_name();
        with_state(|s| {
            s.ensure_account(&uuid, &name);
        });
    }
}

struct BanknoteRedeemHandler;
impl EventHandler<PlayerInteractEvent> for BanknoteRedeemHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerInteractEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled
            || !matches!(
                ev.action,
                InteractAction::RightClickAir | InteractAction::RightClickBlock
            )
        {
            return;
        }
        let hand = ev.hand;
        let Some(item) = ev.player.get_item_in_hand(hand) else {
            return;
        };
        let key = item.get_registry_key().await;
        if !matches_key(&key, "minecraft:paper") {
            return;
        }
        let Some(nbt) = item.get_custom_data(BANKNOTE_NS.to_string(), BANKNOTE_KEY.to_string()).await else {
            return;
        };
        let Some(amount) = extract_banknote_amount(&nbt) else {
            return;
        };
        if !amount.is_finite() || amount <= 0.0 {
            return;
        }

        ev.cancelled = true;
        let _ = event.set(ev);

        // Consume 1 banknote
        let count = item.get_count().await;
        if count <= 1 {
            ev_player_set_hand_empty(&event, hand).await;
        } else {
            item.set_count(count - 1).await;
            if let Ok(ev2) = event.get() {
                ev2.player.set_item_in_hand(hand, Some(item)).await;
            }
        }

        if let Ok(ev2) = event.get() {
            let uuid = ev2.player.get_id().to_string();
            let name = ev2.player.get_name();
            let new_bal = with_state(|s| {
                let acc = s.ensure_account(&uuid, &name);
                acc.balance += amount;
                let b = acc.balance;
                s.save_economy();
                b
            });
            ev2.player.send_system_message(
                prefixed_message(&format!(
                    "&aĐã nạp &e${} &atừ tờ séc! Số dư mới: &e${}",
                    format_money(amount),
                    format_money(new_bal)
                )),
                false,
            );
        }
    }
}

async fn ev_player_set_hand_empty(event: &EventRef<'_, PlayerInteractEvent>, hand: Hand) {
    if let Ok(ev) = event.get() {
        ev.player.set_item_in_hand(hand, None).await;
    }
}

fn extract_banknote_amount(tree: &NbtTree) -> Option<f64> {
    let root = tree.tags.get(tree.root as usize)?;
    if let NbtTag::Compound(entries) = root {
        for e in entries {
            if e.key == "amount"
                && let Some(NbtTag::Double(val)) = tree.tags.get(e.value as usize)
            {
                return Some(*val);
            }
        }
    }
    None
}

struct PvpDamageTracker;
impl EventHandler<EntityDamageByEntityEvent> for PvpDamageTracker {
    async fn handle(&self, server: Server, event: EventRef<'_, EntityDamageByEntityEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled || ev.damage <= 0.0 {
            return;
        }
        let Some(victim_ent) = ev.target_world.get_entity_by_id(ev.entity_id) else {
            return;
        };
        let victim_uuid = victim_ent.get_uuid().to_string();
        let Some(victim_player) = server.get_player_by_uuid(victim_ent.get_uuid()) else {
            return;
        };

        let attacker: Option<Player> = if let Some(shooter) = ev.shooter_uuid {
            server.get_player_by_uuid(shooter)
        } else if let Some(damager_ent) = ev.target_world.get_entity_by_id(ev.damager_id) {
            server.get_player_by_uuid(damager_ent.get_uuid())
        } else {
            None
        };

        let Some(attacker_player) = attacker else {
            return;
        };
        let attacker_uuid = attacker_player.get_id().to_string();
        if attacker_uuid == victim_uuid {
            return;
        }

        let attacker_name = attacker_player.get_name();
        let victim_name = victim_player.get_name();
        let now = now_secs();

        let (newly_v, newly_a, tag_secs) = with_state(|s| {
            let tag_secs = s.config.combat_tag_seconds;
            let exp = now + tag_secs;
            let v_was = s.is_combat_tagged(&victim_uuid).is_some();
            let a_was = s.is_combat_tagged(&attacker_uuid).is_some();

            s.combat_tags.insert(
                victim_uuid.clone(),
                crate::state::CombatTag {
                    expires_at: exp,
                    last_attacker_uuid: Some(attacker_uuid.clone()),
                },
            );
            s.combat_tags.insert(
                attacker_uuid.clone(),
                crate::state::CombatTag {
                    expires_at: exp,
                    last_attacker_uuid: Some(victim_uuid.clone()),
                },
            );
            (!v_was, !a_was, tag_secs)
        });

        if newly_v {
            victim_player.send_system_message(
                prefixed_message(&format!(
                    "&cBạn đang trong giao tranh với &e{attacker_name} &c({tag_secs}s)! Đừng thoát game!"
                )),
                true,
            );
        }
        if newly_a {
            attacker_player.send_system_message(
                prefixed_message(&format!(
                    "&cBạn đang trong giao tranh với &e{victim_name} &c({tag_secs}s)!"
                )),
                true,
            );
        }
    }
}

struct DeathBountyHandler;
impl EventHandler<PlayerDeathEvent> for DeathBountyHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerDeathEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        let victim_uuid = ev.player.get_id().to_string();
        let victim_name = ev.player.get_name();
        let now = now_secs();

        let bounty_payout = with_state(|s| {
            s.ensure_account(&victim_uuid, &victim_name).deaths += 1;
            let killer_uuid = s.combat_tags.remove(&victim_uuid).and_then(|tag| {
                if tag.expires_at >= now {
                    tag.last_attacker_uuid
                } else {
                    None
                }
            });

            if let Some(k_uuid) = killer_uuid
                && k_uuid != victim_uuid
            {
                if s.combat_tags
                    .get(&k_uuid)
                    .is_some_and(|t| t.last_attacker_uuid.as_deref() == Some(victim_uuid.as_str()))
                {
                    s.combat_tags.remove(&k_uuid);
                }
                if s.economy.accounts.contains_key(&k_uuid) {
                    let bounty = {
                        let Some(v_acc) = s.economy.accounts.get_mut(&victim_uuid) else {
                            s.save_economy();
                            return None;
                        };
                        let b = v_acc.bounty;
                        v_acc.bounty = 0.0;
                        b
                    };
                    if let Some(k_acc) = s.economy.accounts.get_mut(&k_uuid) {
                        k_acc.kills += 1;
                        k_acc.balance += bounty;
                        let k_name = k_acc.name.clone();
                        s.save_economy();
                        return Some((k_uuid, k_name, bounty));
                    }
                }
            }
            s.save_economy();
            None
        });

        if let Some((_, killer_name, bounty)) = bounty_payout
            && bounty > 0.0
        {
            server
                .broadcast_message(
                    prefixed_message(&format!(
                        "&d{killer_name} &fđã hạ gục &e{victim_name} &fvà nhận trọn tiền truy nã &a${}&f!",
                        format_money(bounty)
                    )),
                    prefixed_message(""),
                )
                .await;
        }
    }
}

