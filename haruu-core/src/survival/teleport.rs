use super::*;

// -----------------------------------------------------------------------------
// Teleport Warmup Engine (3s movement-cancelled & combat-cancelled)
// -----------------------------------------------------------------------------

pub async fn start_teleport_warmup(
    player: &Player,
    server: &Server,
    dest_world: String,
    dest_pos: Position,
    dest_yaw: f32,
    dest_pitch: f32,
    label: String,
) {
    let uuid = player.get_id().to_string();
    let key = player_key(player);
    let start_pos = player.get_position();

    let (warmup_secs, tp_id) = with_state(|s| {
        if let Some(rem) = s.is_combat_tagged(&uuid) {
            return Err(rem);
        }
        let id = s.next_teleport_id;
        s.next_teleport_id = s.next_teleport_id.saturating_add(1);
        let warmup = s.config.teleport_warmup_seconds;
        if warmup > 0 {
            s.pending_teleports.insert(
                uuid.clone(),
                PendingTeleport {
                    id,
                    start_pos,
                    dest_world: dest_world.clone(),
                    dest_pos,
                    dest_yaw,
                    dest_pitch,
                    label: label.clone(),
                },
            );
            register_warmup_key(key);
        }
        Ok((warmup, id))
    })
    .unwrap_or_else(|rem| {
        // Should normally be caught before calling, but handle safely
        (u64::MAX, rem)
    });

    if warmup_secs == u64::MAX {
        player.send_system_message(
            prefixed_message(&format!(
                "&cKhông thể dịch chuyển khi đang trong Combat Tag ({tp_id}s)!"
            )),
            true,
        );
        return;
    }

    if warmup_secs == 0 {
        execute_teleport(player, server, &dest_world, dest_pos, dest_yaw, dest_pitch, &label).await;
        return;
    }

    player.send_system_message(
        prefixed_message(&format!(
            "&eĐang dịch chuyển tới &d{label} &etrong &a{warmup_secs} giây&e... Đừng di chuyển!"
        )),
        false,
    );

    let uuid_task = uuid.clone();
    scheduler::schedule_delayed_task(warmup_secs * 20, move |srv| async move {
        let pending_opt = with_state(|s| {
            let matches = s
                .pending_teleports
                .get(&uuid_task)
                .is_some_and(|p| p.id == tp_id);
            if !matches {
                return None;
            }
            let pending = s.pending_teleports.remove(&uuid_task)?;
            unregister_warmup_key(key);
            if s.is_combat_tagged(&uuid_task).is_some() {
                return Some(Err("Combat Tag"));
            }
            Some(Ok(pending))
        });

        let Some(res) = pending_opt else {
            return;
        };
        let Some(uid) = parse_uuid(&uuid_task) else {
            return;
        };
        let Some(p) = srv.get_player_by_uuid(uid) else {
            return;
        };
        match res {
            Ok(tp) => {
                execute_teleport(
                    &p,
                    &srv,
                    &tp.dest_world,
                    tp.dest_pos,
                    tp.dest_yaw,
                    tp.dest_pitch,
                    &tp.label,
                )
                .await;
            }
            Err(_) => {
                p.send_system_message(
                    prefixed_message("&cDịch chuyển đã bị hủy vì bạn vừa vào trạng thái giao tranh!"),
                    true,
                );
            }
        }
    });
}

async fn execute_teleport(
    player: &Player,
    server: &Server,
    dest_world: &str,
    dest_pos: Position,
    dest_yaw: f32,
    dest_pitch: f32,
    label: &str,
) {
    let Some(target_world) = server.get_world_by_name(dest_world) else {
        player.send_system_message(
            prefixed_message(&format!("&cKhông tìm thấy thế giới &e{dest_world}&c!")),
            true,
        );
        return;
    };
    player
        .teleport(dest_pos, Some(dest_yaw), Some(dest_pitch), target_world)
        .await;
    player.play_sound(Sound::EntityEndermanTeleport, SoundCategory::Players, 0.8, 1.1);
    player.send_system_message(
        prefixed_message(&format!("&aĐã dịch chuyển tới &d{label}&a!")),
        false,
    );
}

