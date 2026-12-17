use super::super::*;

pub(super) struct TeamChatCommand;
impl CommandHandler for TeamChatCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể chat team!"));
            return Ok(0);
        };
        let message = get_arg_str(&args, "message");
        let uuid = player.get_id().to_string();
        let team = with_state(|s| s.teams.team_of(&uuid).cloned());
        let Some(team) = team else {
            player.send_system_message(prefixed_message("&cBạn chưa có team!"), false);
            return Ok(0);
        };
        let name = player.get_name();
        let text = format!(
            "&8[&dTEAM &8- &d{}&8] &f{name}&7: &f{message}",
            team.name
        );
        for member_uuid in &team.members {
            if let Some(member_id) = crate::state::parse_uuid(member_uuid)
                && let Some(member) = server.get_player_by_uuid(member_id)
            {
                member.send_system_message(prefixed_message(&text), false);
            }
        }
        Ok(1)
    }
}

pub(super) struct TeamFfCommand;
impl CommandHandler for TeamFfCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể đổi friendly fire!"));
            return Ok(0);
        };
        let mode = get_arg_str(&args, "mode").to_lowercase();
        let enabled = match mode.as_str() {
            "on" | "true" | "bật" | "bat" => true,
            "off" | "false" | "tắt" | "tat" => false,
            _ => {
                player.send_system_message(
                    prefixed_message("&cCách dùng: &f/team ff <on|off>"),
                    false,
                );
                return Ok(0);
            }
        };
        let uuid = player.get_id().to_string();
        let result = with_state(|s| {
            let Some(key) = team_key_of(s, &uuid) else {
                return Err("Bạn chưa ở trong team nào!".to_string());
            };
            let Some(team) = s.teams.teams.get_mut(&key) else {
                return Err("Team không tồn tại!".to_string());
            };
            if team.leader != uuid {
                return Err("Chỉ trưởng team mới có thể đổi friendly fire!".to_string());
            }
            team.friendly_fire = enabled;
            let snapshot = team.clone();
            s.save_teams();
            Ok(snapshot)
        });
        match result {
            Ok(team) => {
                let msg = if enabled {
                    format!("&aFriendly Fire của team &d{}&a đã &aBẬT&a.", team.name)
                } else {
                    format!("&cFriendly Fire của team &d{}&c đã &cTẮT&c.", team.name)
                };
                notify_team(&server, &team, &msg, None);
                Ok(1)
            }
            Err(msg) => {
                player.send_system_message(prefixed_message(&format!("&c{msg}")), false);
                Ok(0)
            }
        }
    }
}

