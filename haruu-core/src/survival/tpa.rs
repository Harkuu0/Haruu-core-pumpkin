use super::*;

// -----------------------------------------------------------------------------
// TPA Commands: /tpa, /tpaccept, /tpdeny
// -----------------------------------------------------------------------------

pub(super) struct TpaCommand;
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

pub(super) struct TpAcceptCommand;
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

        if let Some(rem) = with_state(|s| s.is_combat_tagged(&target_uuid)) {
            target.send_system_message(
                prefixed_message(&format!(
                    "&cKhông thể nhận /tpa khi đang trong Combat Tag ({rem}s)!"
                )),
                true,
            );
            return Ok(0);
        }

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

        let Some(req_uuid) = parse_uuid(&req.requester_uuid) else {
            return Ok(0);
        };
        let Some(requester) = server.get_player_by_uuid(req_uuid) else {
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

pub(super) struct TpDenyCommand;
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
        if let Some(req_uuid) = parse_uuid(&req.requester_uuid)
            && let Some(requester) = server.get_player_by_uuid(req_uuid)
        {
            requester.send_system_message(
                prefixed_message(&format!("&c&l{target_name} &cđã từ chối yêu cầu /tpa của bạn.")),
                false,
            );
        }
        Ok(1)
    }
}
