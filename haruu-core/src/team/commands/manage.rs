use super::super::*;

pub(super) struct TeamLeaveCommand;
impl CommandHandler for TeamLeaveCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể rời team!"));
            return Ok(0);
        };
        let uuid = player.get_id().to_string();
        let result = with_state(|s| {
            let Some(key) = team_key_of(s, &uuid) else {
                return Err("Bạn chưa ở trong team nào!".to_string());
            };
            let Some(team) = s.teams.teams.get_mut(&key) else {
                s.teams.player_team.remove(&uuid);
                return Err("Team không còn tồn tại!".to_string());
            };
            let team_name = team.name.clone();
            team.members.retain(|m| m != &uuid);
            s.teams.player_team.remove(&uuid);
            let mut disbanded = false;
            if team.members.is_empty() {
                s.teams.teams.remove(&key);
                disbanded = true;
            } else if team.leader == uuid {
                let new_leader = team.members[0].clone();
                team.leader.clone_from(&new_leader);
            }
            let snapshot = s.teams.teams.get(&key).cloned();
            s.save_teams();
            Ok((team_name, disbanded, snapshot))
        });
        match result {
            Ok((team_name, disbanded, snapshot)) => {
                player.send_system_message(
                    prefixed_message(&format!(
                        "&aBạn đã rời team &d{team_name}&a.{}",
                        if disbanded { " Team đã giải tán." } else { "" }
                    )),
                    false,
                );
                if !disbanded && let Some(team) = snapshot {
                    notify_team(
                        &server,
                        &team,
                        &format!("&e{} &cđã rời team.", player.get_name()),
                        None,
                    );
                }
                Ok(1)
            }
            Err(msg) => {
                player.send_system_message(prefixed_message(&format!("&c{msg}")), false);
                Ok(0)
            }
        }
    }
}

pub(super) struct TeamKickCommand;
impl CommandHandler for TeamKickCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể kick thành viên!"));
            return Ok(0);
        };
        let target_name = get_arg_str(&args, "player");
        let uuid = player.get_id().to_string();
        let Some(target) = server.get_player_by_name(&target_name) else {
            player.send_system_message(prefixed_message("&cNgười chơi đó không online!"), false);
            return Ok(0);
        };
        let target_uuid = target.get_id().to_string();
        if target_uuid == uuid {
            player.send_system_message(
                prefixed_message("&cBạn không thể tự kick chính mình! Dùng &f/team leave&c."),
                false,
            );
            return Ok(0);
        }
        let result = with_state(|s| {
            let Some(key) = team_key_of(s, &uuid) else {
                return Err("Bạn chưa ở trong team nào!".to_string());
            };
            let Some(team) = s.teams.teams.get_mut(&key) else {
                return Err("Team không tồn tại!".to_string());
            };
            if team.leader != uuid {
                return Err("Chỉ trưởng team mới có thể kick thành viên!".to_string());
            }
            if !team.members.contains(&target_uuid) {
                return Err("Người chơi này không ở trong team của bạn!".to_string());
            }
            team.members.retain(|m| m != &target_uuid);
            let team_name = team.name.clone();
            let snapshot = team.clone();
            s.teams.player_team.remove(&target_uuid);
            s.save_teams();
            Ok((team_name, snapshot))
        });
        match result {
            Ok((team_name, team)) => {
                player.send_system_message(
                    prefixed_message(&format!(
                        "&aĐã kick &e{target_name} &akhỏi team &d{team_name}&a."
                    )),
                    false,
                );
                target.send_system_message(
                    prefixed_message(&format!("&cBạn đã bị kick khỏi team &d{team_name}&c.")),
                    false,
                );
                notify_team(
                    &server,
                    &team,
                    &format!("&e{target_name} &cđã bị kick khỏi team."),
                    Some(&uuid),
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

pub(super) struct TeamDisbandCommand;
impl CommandHandler for TeamDisbandCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể giải tán team!"));
            return Ok(0);
        };
        let uuid = player.get_id().to_string();
        let result = with_state(|s| {
            let Some(key) = team_key_of(s, &uuid) else {
                return Err("Bạn chưa ở trong team nào!".to_string());
            };
            let Some(team) = s.teams.teams.get(&key).cloned() else {
                return Err("Team không tồn tại!".to_string());
            };
            if team.leader != uuid {
                return Err("Chỉ trưởng team mới có thể giải tán team!".to_string());
            }
            s.teams.teams.remove(&key);
            for member in &team.members {
                s.teams.player_team.remove(member);
            }
            for invites in s.teams.invites.values_mut() {
                invites.retain(|k| k != &key);
            }
            s.save_teams();
            Ok(team)
        });
        match result {
            Ok(team) => {
                player.send_system_message(
                    prefixed_message(&format!("&cĐã giải tán team &d{}&c!", team.name)),
                    false,
                );
                notify_team(
                    &server,
                    &team,
                    &format!("&cTeam &d{} &cđã bị giải tán!", team.name),
                    Some(&uuid),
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

