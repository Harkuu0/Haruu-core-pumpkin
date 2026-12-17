use super::*;

// -----------------------------------------------------------------------------
// Events
// -----------------------------------------------------------------------------

struct TeamFriendlyFireHandler;
impl EventHandler<EntityDamageByEntityEvent> for TeamFriendlyFireHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, EntityDamageByEntityEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled || ev.damage <= 0.0 {
            return;
        }
        let Some(victim_ent) = ev.target_world.get_entity_by_id(ev.entity_id) else {
            return;
        };
        let victim_uuid = victim_ent.get_uuid().to_string();
        let Some(victim) = server.get_player_by_uuid(victim_ent.get_uuid()) else {
            return;
        };

        let attacker = if let Some(shooter) = ev.shooter_uuid {
            server.get_player_by_uuid(shooter)
        } else if let Some(damager_ent) = ev.target_world.get_entity_by_id(ev.damager_id) {
            server.get_player_by_uuid(damager_ent.get_uuid())
        } else {
            None
        };
        let Some(attacker) = attacker else { return };
        let attacker_uuid = attacker.get_id().to_string();
        if attacker_uuid == victim_uuid {
            return;
        }

        let blocked = with_state(|s| {
            let Some(team) = s.teams.team_of(&victim_uuid) else {
                return false;
            };
            if team.friendly_fire || !team.members.contains(&attacker_uuid) {
                return false;
            }
            true
        });
        if blocked {
            ev.cancelled = true;
            ev.damage = 0.0;
            let _ = event.set(ev);
            attacker.send_system_message(
                prefixed_message(&format!(
                    "&cKhông thể gây sát thương lên đồng đội &e{}&c!",
                    victim.get_name()
                )),
                true,
            );
        }
    }
}

pub fn register_events(context: &pumpkin_plugin_api::Context) {
    context.register_event_handler::<EntityDamageByEntityEvent, _>(
        TeamFriendlyFireHandler,
        EventPriority::High,
        true,
    );
}

