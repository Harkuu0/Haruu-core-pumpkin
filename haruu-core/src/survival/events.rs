use super::*;

// -----------------------------------------------------------------------------
// Events: Movement warmup cancel & Combat-log quit punishment
// -----------------------------------------------------------------------------

pub(super) struct WarmupMoveHandler;
impl EventHandler<PlayerMoveEvent> for WarmupMoveHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerMoveEvent>) {
        if !WARMUP_ACTIVE.load(Ordering::Relaxed) {
            return;
        }
        let Ok(ev) = event.get() else { return };
        let key = player_key(&ev.player);
        if !is_warming_up(key) {
            return;
        }
        let uuid = ev.player.get_id().to_string();
        let cancelled_label = with_state(|s| {
            let start_pos = s.pending_teleports.get(&uuid)?.start_pos;
            let dx = ev.to_position.0 - start_pos.0;
            let dy = ev.to_position.1 - start_pos.1;
            let dz = ev.to_position.2 - start_pos.2;
            if (dx * dx + dy * dy + dz * dz) > 0.35 * 0.35 {
                let label = s.pending_teleports.remove(&uuid).map(|p| p.label);
                unregister_warmup_key(key);
                label
            } else {
                None
            }
        });

        if cancelled_label.is_some() {
            ev.player.send_system_message(
                prefixed_message("&cDịch chuyển đã bị hủy vì bạn đã di chuyển!"),
                true,
            );
        }
    }
}

pub(super) struct CombatQuitHandler;
impl EventHandler<PlayerLeaveEvent> for CombatQuitHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(ev) = event.get() else { return };
        let uuid = ev.player.get_id().to_string();
        let name = ev.player.get_name();
        let key = player_key(&ev.player);

        let was_in_combat = with_state(|s| {
            s.active_guis.remove(&uuid);
            s.pending_sign_search.remove(&uuid);
            if s.pending_teleports.remove(&uuid).is_some() {
                unregister_warmup_key(key);
            }
            s.tpa_requests.remove(&uuid);
            s.tpa_requests
                .retain(|_, req| req.requester_uuid != uuid);
            let tagged = s.is_combat_tagged(&uuid).is_some();
            if let Some(tag) = s.combat_tags.remove(&uuid)
                && let Some(attacker_uuid) = tag.last_attacker_uuid
                && s.combat_tags
                    .get(&attacker_uuid)
                    .is_some_and(|t| t.last_attacker_uuid.as_deref() == Some(uuid.as_str()))
            {
                s.combat_tags.remove(&attacker_uuid);
            }
            tagged
        });

        if !was_in_combat {
            return;
        }

        // Combat-log punishment: drop all items, clear inventory, and kill player
        let world = ev.player.get_world();
        let pos = ev.player.get_position();
        let p_inv = ev.player.get_inventory();

        for item in p_inv.get_storage_contents().into_iter().flatten() {
            let _ = world.drop_item_naturally(pos, item).await;
        }
        for item in p_inv.get_armor_contents().into_iter().flatten() {
            let _ = world.drop_item_naturally(pos, item).await;
        }
        if let Some(offhand) = p_inv.get_off_hand() {
            let _ = world.drop_item_naturally(pos, offhand).await;
        }
        p_inv.clear_all().await;
        ev.player.kill().await;

        server
            .broadcast_message(
                prefixed_message(&format!(
                    "&c&l{name} &cđã thoát game khi đang Combat Tag và bị xử tử tại chỗ!"
                )),
                prefixed_message(""),
            )
            .await;
    }
}

