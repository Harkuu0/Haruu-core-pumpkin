use super::*;

// -----------------------------------------------------------------------------
// /spawn and /rtp
// -----------------------------------------------------------------------------

pub(super) struct SpawnCommand;
impl CommandHandler for SpawnCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng /spawn!"));
            return Ok(0);
        };
        let uuid = player.get_id().to_string();
        if let Some(rem) = with_state(|s| s.is_combat_tagged(&uuid)) {
            player.send_system_message(
                prefixed_message(&format!("&cKhông thể dùng /spawn khi đang Combat Tag ({rem}s)!")),
                true,
            );
            return Ok(0);
        }

        let spawn_cfg = with_state(|s| s.config.spawn.clone());
        let (dest_world, dest_pos, yaw, pitch) = if let Some(sp) = spawn_cfg {
            (sp.world, (sp.x, sp.y, sp.z), sp.yaw, sp.pitch)
        } else {
            let overworld = server
                .get_world_by_name("minecraft:overworld")
                .unwrap_or_else(|| player.get_world());
            let loc = overworld.get_spawn_location();
            (
                overworld.get_name(),
                (
                    f64::from(loc.pos.x) + 0.5,
                    f64::from(loc.pos.y) + 0.2,
                    f64::from(loc.pos.z) + 0.5,
                ),
                loc.yaw,
                loc.pitch,
            )
        };

        start_teleport_warmup(
            &player,
            &server,
            dest_world,
            dest_pos,
            yaw,
            pitch,
            "Spawn HaruuMC".to_string(),
        )
        .await;
        Ok(1)
    }
}

pub(super) struct RtpCommand;
impl CommandHandler for RtpCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng /rtp!"));
            return Ok(0);
        };
        let uuid = player.get_id().to_string();
        if let Some(rem) = with_state(|s| s.is_combat_tagged(&uuid)) {
            player.send_system_message(
                prefixed_message(&format!("&cKhông thể dùng /rtp khi đang Combat Tag ({rem}s)!")),
                true,
            );
            return Ok(0);
        }

        let (radius, prefer_generated) = with_state(|s| {
            (
                s.config.rtp_radius.clamp(100, 1_000_000),
                s.config.rtp_require_generated_chunks,
            )
        });
        let overworld = server
            .get_world_by_name("minecraft:overworld")
            .unwrap_or_else(|| player.get_world());
        let min_y = overworld.get_min_y();
        let max_y = min_y + overworld.get_height() as i32;

        let mut seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(123_456_789, |d| d.as_nanos() as u64);
        for b in uuid.as_bytes() {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(u64::from(*b));
        }

        let mut next_coord = || -> i32 {
            seed ^= seed >> 12;
            seed ^= seed << 25;
            seed ^= seed >> 27;
            let span = (radius * 2 + 1) as u64;
            let r = (seed.wrapping_mul(2_685_821_657_736_338_717) % span) as i32;
            r - radius
        };

        let area_side = radius.saturating_mul(2);
        player.send_system_message(
            prefixed_message(&format!(
                "&eĐang tìm tọa độ an toàn trong khu vực &d{area_side}x{area_side}&e..."
            )),
            false,
        );

        let mut found: Option<Position> = None;

        // First pass: prefer already-generated chunks to save CPU/disk I/O
        for _ in 0..24 {
            let x = next_coord();
            let z = next_coord();
            let cx = x.div_euclid(16);
            let cz = z.div_euclid(16);
            if prefer_generated && !overworld.is_chunk_generated(cx, cz).await {
                continue;
            }
            if overworld.load_chunk(cx, cz, !prefer_generated).await.is_none() {
                continue;
            }
            if let Some(safe) = check_safe_surface(&overworld, x, z, min_y, max_y) {
                found = Some(safe);
                break;
            }
        }

        // Second pass fallback: if no generated chunk was safe/available, generate one safe spot
        if found.is_none() {
            for _ in 0..10 {
                let x = next_coord();
                let z = next_coord();
                let cx = x.div_euclid(16);
                let cz = z.div_euclid(16);
                let _ = overworld.get_chunk_at_async(cx, cz).await;
                if let Some(safe) = check_safe_surface(&overworld, x, z, min_y, max_y) {
                    found = Some(safe);
                    break;
                }
            }
        }

        let Some(dest_pos) = found else {
            player.send_system_message(
                prefixed_message("&cKhông tìm thấy điểm hạ cánh an toàn (tránh biển/lava), vui lòng thử lại!"),
                true,
            );
            return Ok(0);
        };

        let world_name = overworld.get_name();
        start_teleport_warmup(
            &player,
            &server,
            world_name,
            dest_pos,
            player.get_yaw(),
            player.get_pitch(),
            format!("RTP ({:.0}, {:.0}, {:.0})", dest_pos.0, dest_pos.1, dest_pos.2),
        )
        .await;
        Ok(1)
    }
}

fn check_safe_surface(
    world: &pumpkin_plugin_api::world::World,
    x: i32,
    z: i32,
    min_y: i32,
    max_y: i32,
) -> Option<Position> {
    let top_y = world.get_motion_blocking_height(x, z);
    if top_y <= min_y + 1 || top_y >= max_y - 3 {
        return None;
    }
    let ground = world.get_block_state(BlockPos { x, y: top_y - 1, z });
    if ground.is_air || ground.is_liquid || !ground.is_solid {
        return None;
    }
    let feet = world.get_block_state(BlockPos { x, y: top_y, z });
    let head = world.get_block_state(BlockPos { x, y: top_y + 1, z });
    if !feet.is_air || !head.is_air {
        return None;
    }
    Some((f64::from(x) + 0.5, f64::from(top_y) + 0.1, f64::from(z) + 0.5))
}

