use super::*;

// -----------------------------------------------------------------------------
// Home Commands: /sethome, /home, /delhome, /homes
// -----------------------------------------------------------------------------

pub(super) struct SetHomeCommand;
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

pub(super) struct HomeCommand;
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

pub(super) struct DelHomeCommand;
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

pub(super) struct HomesCommand;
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
