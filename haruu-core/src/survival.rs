use std::time::{SystemTime, UNIX_EPOCH};

use pumpkin_plugin_api::{
    EventPriority, Player, Server,
    command::{Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType},
    commands::CommandHandler,
    common::{BlockPos, Position},
    events::{EventHandler, EventRef, PlayerLeaveEvent, PlayerMoveEvent},
    scheduler,
    sounds::{Sound, SoundCategory},
};

use crate::{
    color::{legacy, prefixed_message},
    state::{HomeLocation, MAX_HOMES, PendingTeleport, TpaRequest, now_secs, with_state},
};

fn get_arg_str(args: &ConsumedArgs, key: &str) -> String {
    match args.get_value(key) {
        Arg::Simple(s) | Arg::Msg(s) => s,
        _ => String::new(),
    }
}

fn clean_home_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        "home".to_string()
    } else {
        trimmed.to_lowercase()
    }
}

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
            if s.is_combat_tagged(&uuid_task).is_some() {
                return Some(Err("Combat Tag"));
            }
            Some(Ok(pending))
        });

        let Some(res) = pending_opt else {
            return;
        };
        let Some(p) = srv.get_player_by_uuid(&uuid_task) else {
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
    let target_world = server
        .get_world_by_name(dest_world)
        .unwrap_or_else(|| player.get_world());
    player
        .teleport(dest_pos, Some(dest_yaw), Some(dest_pitch), &target_world)
        .await;
    player.play_sound(Sound::EntityEndermanTeleport, SoundCategory::Players, 0.8, 1.1);
    player.send_system_message(
        prefixed_message(&format!("&aĐã dịch chuyển tới &d{label}&a!")),
        false,
    );
}

// -----------------------------------------------------------------------------
// Home Commands: /sethome, /home, /delhome, /homes
// -----------------------------------------------------------------------------

struct SetHomeCommand;
impl CommandHandler for SetHomeCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng /sethome!"));
            return Ok(0);
        };
        let home_name = clean_home_name(&get_arg_str(&args, "name"));
        if home_name.len() > 24 {
            player.send_system_message(prefixed_message("&cTên nhà quá dài (tối đa 24 ký tự)!"), true);
            return Ok(0);
        }

        let uuid = player.get_id().to_string();
        let pos = player.get_position();
        let yaw = player.get_yaw();
        let pitch = player.get_pitch();
        let world_name = player.get_world().get_name();

        let res = with_state(|s| {
            let map = s.homes.homes.entry(uuid.clone()).or_default();
            if !map.contains_key(&home_name) && map.len() >= MAX_HOMES {
                return Err(map.len());
            }
            map.insert(
                home_name.clone(),
                HomeLocation {
                    name: home_name.clone(),
                    world: world_name,
                    x: pos.0,
                    y: pos.1,
                    z: pos.2,
                    yaw,
                    pitch,
                },
            );
            let count = map.len();
            s.save_homes();
            Ok(count)
        });

        match res {
            Ok(count) => {
                player.send_system_message(
                    prefixed_message(&format!(
                        "&aĐã đặt nhà &d{home_name} &athành công! &7({count}/{MAX_HOMES})"
                    )),
                    false,
                );
                Ok(1)
            }
            Err(_) => {
                player.send_system_message(
                    prefixed_message(&format!(
                        "&cBạn đã đạt giới hạn tối đa &e{MAX_HOMES} nhà&c! Dùng /delhome <tên> để xóa bớt."
                    )),
                    true,
                );
                Ok(0)
            }
        }
    }
}

struct HomeCommand;
impl CommandHandler for HomeCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng /home!"));
            return Ok(0);
        };
        let uuid = player.get_id().to_string();
        if let Some(rem) = with_state(|s| s.is_combat_tagged(&uuid)) {
            player.send_system_message(
                prefixed_message(&format!("&cKhông thể dùng /home khi đang Combat Tag ({rem}s)!")),
                true,
            );
            return Ok(0);
        }

        let raw = get_arg_str(&args, "name");
        let home_opt = with_state(|s| {
            let map = s.homes.homes.get(&uuid)?;
            if raw.trim().is_empty() {
                map.get("home")
                    .or_else(|| map.values().next())
                    .cloned()
            } else {
                map.get(&raw.trim().to_lowercase()).cloned()
            }
        });

        let Some(home) = home_opt else {
            player.send_system_message(
                prefixed_message("&cKhông tìm thấy nhà! Dùng &f/homes &choặc &f/sethome [tên]&c."),
                true,
            );
            return Ok(0);
        };

        start_teleport_warmup(
            &player,
            &server,
            home.world,
            (home.x, home.y, home.z),
            home.yaw,
            home.pitch,
            format!("nhà {}", home.name),
        )
        .await;
        Ok(1)
    }
}

struct DelHomeCommand;
impl CommandHandler for DelHomeCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng /delhome!"));
            return Ok(0);
        };
        let home_name = clean_home_name(&get_arg_str(&args, "name"));
        let uuid = player.get_id().to_string();
        let removed = with_state(|s| {
            let ok = s
                .homes
                .homes
                .get_mut(&uuid)
                .and_then(|m| m.remove(&home_name))
                .is_some();
            if ok {
                s.save_homes();
            }
            ok
        });
        if removed {
            player.send_system_message(
                prefixed_message(&format!("&aĐã xóa nhà &d{home_name}&a!")),
                false,
            );
            Ok(1)
        } else {
            player.send_system_message(
                prefixed_message(&format!("&cKhông tìm thấy nhà &e{home_name}&c!")),
                true,
            );
            Ok(0)
        }
    }
}

struct HomesCommand;
impl CommandHandler for HomesCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng /homes!"));
            return Ok(0);
        };
        let uuid = player.get_id().to_string();
        let mut homes = with_state(|s| {
            s.homes
                .homes
                .get(&uuid)
                .map(|m| m.values().cloned().collect::<Vec<_>>())
                .unwrap_or_default()
        });
        homes.sort_by(|a, b| a.name.cmp(&b.name));

        player.send_system_message(
            prefixed_message(&format!("&d&lDANH SÁCH NHÀ &7({}/{MAX_HOMES})", homes.len())),
            false,
        );
        if homes.is_empty() {
            player.send_system_message(legacy("&7Bạn chưa đặt nhà nào. Dùng &f/sethome [tên]&7."), false);
        } else {
            for h in homes {
                player.send_system_message(
                    legacy(&format!(
                        "&5• &f{} &7({}: {:.0}, {:.0}, {:.0})",
                        h.name, h.world, h.x, h.y, h.z
                    )),
                    false,
                );
            }
        }
        Ok(1)
    }
}

// -----------------------------------------------------------------------------
// TPA Commands: /tpa, /tpaccept, /tpdeny
// -----------------------------------------------------------------------------

struct TpaCommand;
impl CommandHandler for TpaCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng /tpa!"));
            return Ok(0);
        };
        let uuid = player.get_id().to_string();
        if let Some(rem) = with_state(|s| s.is_combat_tagged(&uuid)) {
            player.send_system_message(
                prefixed_message(&format!("&cKhông thể gửi /tpa khi đang Combat Tag ({rem}s)!")),
                true,
            );
            return Ok(0);
        }

        let target_name = get_arg_str(&args, "player");
        let Some(target) = server.get_player_by_name(&target_name) else {
            player.send_system_message(
                prefixed_message(&format!("&cKhông tìm thấy người chơi &e{target_name} &cdang online!")),
                true,
            );
            return Ok(0);
        };

        let target_uuid = target.get_id().to_string();
        if target_uuid == uuid {
            player.send_system_message(prefixed_message("&cBạn không thể /tpa cho chính mình!"), true);
            return Ok(0);
        }

        let req_name = player.get_name();
        let t_name = target.get_name();
        with_state(|s| {
            s.tpa_requests.insert(
                target_uuid,
                TpaRequest {
                    requester_uuid: uuid,
                    requester_name: req_name.clone(),
                    expires_at: now_secs() + 60,
                },
            );
        });

        player.send_system_message(
            prefixed_message(&format!("&aĐã gửi yêu cầu dịch chuyển tới &d{t_name}&a (hết hạn sau 60s).")),
            false,
        );
        target.send_system_message(
            prefixed_message(&format!(
                "&d{req_name} &fmuốn dịch chuyển tới chỗ bạn! Gõ &a/tpaccept &fđể đồng ý hoặc &c/tpdeny &fđể từ chối."
            )),
            false,
        );
        Ok(1)
    }
}

struct TpAcceptCommand;
impl CommandHandler for TpAcceptCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(target) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng /tpaccept!"));
            return Ok(0);
        };
        let target_uuid = target.get_id().to_string();
        let now = now_secs();

        let req_opt = with_state(|s| {
            let req = s.tpa_requests.remove(&target_uuid)?;
            if req.expires_at < now {
                return None;
            }
            Some(req)
        });

        let Some(req) = req_opt else {
            target.send_system_message(
                prefixed_message("&cBạn không có yêu cầu /tpa nào còn hiệu lực!"),
                true,
            );
            return Ok(0);
        };

        let Some(requester) = server.get_player_by_uuid(&req.requester_uuid) else {
            target.send_system_message(
                prefixed_message(&format!("&cNgười chơi &e{} &cđã thoát game!", req.requester_name)),
                true,
            );
            return Ok(0);
        };

        if let Some(rem) = with_state(|s| s.is_combat_tagged(&req.requester_uuid)) {
            target.send_system_message(
                prefixed_message(&format!(
                    "&c{} đang trong Combat Tag ({rem}s), không thể dịch chuyển!",
                    req.requester_name
                )),
                true,
            );
            requester.send_system_message(
                prefixed_message(&format!("&cKhông thể dịch chuyển vì bạn đang Combat Tag ({rem}s)!")),
                true,
            );
            return Ok(0);
        }

        let target_name = target.get_name();
        target.send_system_message(
            prefixed_message(&format!("&aĐã chấp nhận yêu cầu dịch chuyển của &d{}&a.", req.requester_name)),
            false,
        );

        let dest_world = target.get_world().get_name();
        let dest_pos = target.get_position();
        let yaw = target.get_yaw();
        let pitch = target.get_pitch();

        start_teleport_warmup(
            &requester,
            &server,
            dest_world,
            dest_pos,
            yaw,
            pitch,
            target_name,
        )
        .await;
        Ok(1)
    }
}

struct TpDenyCommand;
impl CommandHandler for TpDenyCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(target) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng /tpdeny!"));
            return Ok(0);
        };
        let target_uuid = target.get_id().to_string();
        let req_opt = with_state(|s| s.tpa_requests.remove(&target_uuid));
        let Some(req) = req_opt else {
            target.send_system_message(
                prefixed_message("&cBạn không có yêu cầu /tpa nào để từ chối!"),
                true,
            );
            return Ok(0);
        };

        let target_name = target.get_name();
        target.send_system_message(
            prefixed_message(&format!("&eĐã từ chối yêu cầu dịch chuyển của &d{}&e.", req.requester_name)),
            false,
        );
        if let Some(requester) = server.get_player_by_uuid(&req.requester_uuid) {
            requester.send_system_message(
                prefixed_message(&format!("&c&l{target_name} &cđã từ chối yêu cầu /tpa của bạn.")),
                false,
            );
        }
        Ok(1)
    }
}

// -----------------------------------------------------------------------------
// /spawn and /rtp
// -----------------------------------------------------------------------------

struct SpawnCommand;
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
                    f64::from(loc.position.x) + 0.5,
                    f64::from(loc.position.y) + 0.2,
                    f64::from(loc.position.z) + 0.5,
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

struct RtpCommand;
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

        let (radius, prefer_generated) = with_state(|s| (s.config.rtp_radius.max(100), s.config.rtp_require_generated_chunks));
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

        player.send_system_message(
            prefixed_message("&eĐang tìm tọa độ an toàn trong khu vực &d3000x3000&e..."),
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

// -----------------------------------------------------------------------------
// Events: Movement warmup cancel & Combat-log quit punishment
// -----------------------------------------------------------------------------

struct WarmupMoveHandler;
impl EventHandler<PlayerMoveEvent> for WarmupMoveHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerMoveEvent>) {
        let Ok(ev) = event.get() else { return };
        let uuid = ev.player.get_id().to_string();
        let cancelled_label = with_state(|s| {
            let pending = s.pending_teleports.get(&uuid)?;
            let dx = ev.to_position.0 - pending.start_pos.0;
            let dy = ev.to_position.1 - pending.start_pos.1;
            let dz = ev.to_position.2 - pending.start_pos.2;
            if (dx * dx + dy * dy + dz * dz) > 0.35 * 0.35 {
                s.pending_teleports.remove(&uuid).map(|p| p.label)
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

struct CombatQuitHandler;
impl EventHandler<PlayerLeaveEvent> for CombatQuitHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(ev) = event.get() else { return };
        let uuid = ev.player.get_id().to_string();
        let name = ev.player.get_name();

        let was_in_combat = with_state(|s| {
            s.active_guis.remove(&uuid);
            s.pending_sign_search.remove(&uuid);
            s.pending_teleports.remove(&uuid);
            s.tpa_requests.remove(&uuid);
            let tagged = s.is_combat_tagged(&uuid).is_some();
            s.combat_tags.remove(&uuid);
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

pub fn register_commands(context: &pumpkin_plugin_api::Context) -> impl std::future::Future<Output = ()> + '_ {
    async move {
        let sethome = Command::new(&["sethome".to_string()], "Đặt vị trí nhà (tối đa 5)")
            .then(
                CommandNode::argument("name", &ArgumentType::String(StringType::SingleWord))
                    .execute(SetHomeCommand),
            )
            .execute(SetHomeCommand);
        context.register_command(sethome, "haruu.home.set".to_string()).await;

        let home = Command::new(&["home".to_string()], "Dịch chuyển về nhà")
            .then(
                CommandNode::argument("name", &ArgumentType::String(StringType::SingleWord))
                    .execute(HomeCommand),
            )
            .execute(HomeCommand);
        context.register_command(home, "haruu.home.use".to_string()).await;

        let delhome = Command::new(&["delhome".to_string()], "Xóa nhà đã đặt").then(
            CommandNode::argument("name", &ArgumentType::String(StringType::SingleWord))
                .execute(DelHomeCommand),
        );
        context.register_command(delhome, "haruu.home.del".to_string()).await;

        let homes = Command::new(&["homes".to_string()], "Xem danh sách nhà của bạn")
            .execute(HomesCommand);
        context.register_command(homes, "haruu.home.list".to_string()).await;

        let tpa = Command::new(&["tpa".to_string()], "Gửi yêu cầu dịch chuyển tới người chơi").then(
            CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                .execute(TpaCommand),
        );
        context.register_command(tpa, "haruu.tpa.request".to_string()).await;

        let tpaccept = Command::new(&["tpaccept".to_string()], "Chấp nhận yêu cầu /tpa")
            .execute(TpAcceptCommand);
        context.register_command(tpaccept, "haruu.tpa.accept".to_string()).await;

        let tpdeny = Command::new(&["tpdeny".to_string()], "Từ chối yêu cầu /tpa")
            .execute(TpDenyCommand);
        context.register_command(tpdeny, "haruu.tpa.deny".to_string()).await;

        let spawn = Command::new(&["spawn".to_string()], "Dịch chuyển về khu vực Spawn")
            .execute(SpawnCommand);
        context.register_command(spawn, "haruu.spawn".to_string()).await;

        let rtp = Command::new(&["rtp".to_string()], "Dịch chuyển ngẫu nhiên trong 3000x3000")
            .execute(RtpCommand);
        context.register_command(rtp, "haruu.rtp".to_string()).await;
    }
}

pub fn register_events(context: &pumpkin_plugin_api::Context) {
    context.register_event_handler::<PlayerMoveEvent, _>(
        WarmupMoveHandler,
        EventPriority::Monitor,
        false,
    );
    context.register_event_handler::<PlayerLeaveEvent, _>(
        CombatQuitHandler,
        EventPriority::Highest,
        false,
    );
}
