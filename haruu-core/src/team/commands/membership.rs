use super::super::*;

// -----------------------------------------------------------------------------

pub(super) struct TeamCommand;
impl CommandHandler for TeamCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng lệnh team!"));
            return Ok(0);
        };
        let uuid = player.get_id().to_string();
        let info = with_state(|s| s.teams.team_of(&uuid).cloned());
        let Some(team) = info else {
            player.send_system_message(
                prefixed_message(
                    "&d&l✦ TEAM ✦ &fBạn chưa có team. Dùng &d/team create <tên> &fđể tạo (3-12 ký tự, a-z 0-9 _).",
                ),
                false,
            );
            player.send_system_message(
                prefixed_message("&7Lệnh: &f/team create|invite|join|leave|kick|disband|chat|info|ff"),
                false,
            );
            return Ok(0);
        };
        let leader = team.leader == uuid;
        let role = if leader { "&d&lLEADER" } else { "&7Thành viên" };
        player.send_system_message(
            prefixed_message(&format!(
                "&d&l✦ TEAM &d{} &8| &fVai trò: {role} &8| &fThành viên: &b{}/{} &8| &fFriendly Fire: {}",
                team.name,
                team.members.len(),
                MAX_TEAM_MEMBERS,
                if team.friendly_fire { "&aBẬT" } else { "&cTẮT" }
            )),
            false,
        );
        for member_uuid in &team.members {
            let name = crate::state::parse_uuid(member_uuid)
                .and_then(|id| server.get_player_by_uuid(id))
                .map_or_else(|| member_uuid.clone(), |p| p.get_name());
            let mark = if member_uuid == &team.leader { "&d★ " } else { "&7• " };
            player.send_system_message(
                prefixed_message(&format!("{mark}&f{name}")),
                false,
            );
        }
        Ok(1)
    }
}

pub(super) struct TeamCreateCommand;
impl CommandHandler for TeamCreateCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể tạo team!"));
            return Ok(0);
        };
        let raw_name = get_arg_str(&args, "name");
        let name = raw_name.trim();
        if !valid_team_name(name) {
            player.send_system_message(
                prefixed_message("&cTên team phải dài 3-12 ký tự, chỉ gồm chữ, số và dấu _!"),
                false,
            );
            return Ok(0);
        }
        let key = name.to_lowercase();
        let uuid = player.get_id().to_string();
        let result = with_state(|s| {
            if s.teams.player_team.contains_key(&uuid) {
                return Err("Bạn đã ở trong một team rồi! Hãy &f/team leave &ctrước.");
            }
            if s.teams.teams.contains_key(&key) {
                return Err("Tên team này đã tồn tại!");
            }
            s.teams.teams.insert(
                key.clone(),
                TeamData {
                    name: name.to_string(),
                    leader: uuid.clone(),
                    members: vec![uuid.clone()],
                    friendly_fire: false,
                    created_at: now_secs(),
                },
            );
            s.teams.player_team.insert(uuid.clone(), key);
            s.save_teams();
            Ok(())
        });
        match result {
            Ok(()) => {
                player.send_system_message(
                    prefixed_message(&format!(
                        "&aĐã tạo team &d{name}&a! Dùng &f/team invite <player>&a để mời thành viên."
                    )),
                    false,
                );
                Ok(1)
            }
            Err(msg) => {
                player.send_system_message(prefixed_message(&format!("&c{msg}")), false);
                Ok(0)
            }
        }
    }
}

pub(super) struct TeamInviteCommand;
impl CommandHandler for TeamInviteCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể mời thành viên!"));
            return Ok(0);
        };
        let target_name = get_arg_str(&args, "player");
        let uuid = player.get_id().to_string();
        let team_key = with_state(|s| team_key_of(s, &uuid));
        let Some(team_key) = team_key else {
            player.send_system_message(prefixed_message("&cBạn chưa có team!"), false);
            return Ok(0);
        };
        let is_leader = with_state(|s| {
            s.teams
                .teams
                .get(&team_key)
                .is_some_and(|team| team.leader == uuid)
        });
        if !is_leader {
            player.send_system_message(
                prefixed_message("&cChỉ trưởng team mới có thể mời thành viên!"),
                false,
            );
            return Ok(0);
        }
        let Some(target) = server.get_player_by_name(&target_name) else {
            player.send_system_message(prefixed_message("&cNgười chơi đó không online!"), false);
            return Ok(0);
        };
        let target_uuid = target.get_id().to_string();
        if target_uuid == uuid {
            player.send_system_message(prefixed_message("&cBạn không thể tự mời chính mình!"), false);
            return Ok(0);
        }

        let result = with_state(|s| {
            let Some(team) = s.teams.teams.get(&team_key) else {
                return Err("Team không tồn tại!");
            };
            if team.members.contains(&target_uuid) {
                return Err("Người chơi này đã ở trong team của bạn!");
            }
            if team.members.len() >= MAX_TEAM_MEMBERS {
                return Err("Team đã đủ 12 thành viên!");
            }
            if s.teams.player_team.contains_key(&target_uuid) {
                return Err("Người chơi này đang ở trong một team khác!");
            }
            let team_name = team.name.clone();
            let invites = s.teams.invites.entry(target_uuid.clone()).or_default();
            if !invites.contains(&team_key) {
                invites.push(team_key.clone());
            }
            s.save_teams();
            Ok(team_name)
        });
        match result {
            Ok(team_name) => {
                player.send_system_message(
                    prefixed_message(&format!(
                        "&aĐã gửi lời mời vào team &d{team_name} &acho &e{}&a!",
                        target.get_name()
                    )),
                    false,
                );
                target.send_system_message(
                    prefixed_message(&format!(
                        "&dBạn được &e{} &dmời vào team &d{team_name}&d! Dùng &f/team join {team_name} &dđể tham gia.",
                        player.get_name()
                    )),
                    false,
                );
                Ok(1)
            }
            Err(msg) => {
                player.send_system_message(prefixed_message(&format!("&c{msg}")), false);
                Ok(0)
            }
        }
    }
}

pub(super) struct TeamJoinCommand;
impl CommandHandler for TeamJoinCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể tham gia team!"));
            return Ok(0);
        };
        let raw_name = get_arg_str(&args, "name");
        let key = raw_name.trim().to_lowercase();
        let uuid = player.get_id().to_string();
        let target_uuid = uuid.clone();

        let result = with_state(|s| {
            if s.teams.player_team.contains_key(&target_uuid) {
                return Err("Bạn đã ở trong một team rồi! Hãy &f/team leave &ctrước.".to_string());
            }
            let Some(invites) = s.teams.invites.get(&target_uuid) else {
                return Err("Bạn không có lời mời nào cho team này!".to_string());
            };
            if !invites.contains(&key) {
                return Err("Bạn không có lời mời vào team này!".to_string());
            }
            let Some(team) = s.teams.teams.get_mut(&key) else {
                return Err("Team không tồn tại!".to_string());
            };
            if team.members.len() >= MAX_TEAM_MEMBERS {
                return Err("Team đã đủ 12 thành viên!".to_string());
            }
            team.members.push(target_uuid.clone());
            let team_name = team.name.clone();
            let members = team.members.clone();
            let leader = team.leader.clone();
            s.teams.player_team.insert(target_uuid.clone(), key.clone());
            if let Some(invites) = s.teams.invites.get_mut(&target_uuid) {
                invites.retain(|k| k != &key);
            }
            s.save_teams();
            Ok((team_name, members, leader))
        });

        match result {
            Ok((team_name, members, _leader)) => {
                player.send_system_message(
                    prefixed_message(&format!(
                        "&aBạn đã tham gia team &d{team_name}&a! Chúc vui vẻ."
                    )),
                    false,
                );
                let team_snapshot = with_state(|s| s.teams.teams.get(&key).cloned());
                if let Some(team) = team_snapshot {
                    notify_team(
                        &server,
                        &team,
                        &format!("&e{} &ađã tham gia team!", player.get_name()),
                        Some(&uuid),
                    );
                }
                let _ = (members, target_uuid);
                Ok(1)
            }
            Err(msg) => {
                player.send_system_message(prefixed_message(&format!("&c{msg}")), false);
                Ok(0)
            }
        }
    }
}

