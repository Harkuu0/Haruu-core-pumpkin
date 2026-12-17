use super::super::*;

pub(super) struct EcoAdminCommand {
    pub(super) action: EcoAction,
}

#[derive(Clone, Copy)]
pub(super) enum EcoAction {
    Give,
    Take,
    Set,
    Reset,
}

impl CommandHandler for EcoAdminCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let allowed = if is_op(&sender) {
            true
        } else {
            sender
                .has_permission("Haruu-Core:haruu.admin.eco".to_string())
                .await
        };
        if !allowed {
            sender.send_error(prefixed_message("&cBạn không có quyền sử dụng /eco!"));
            return Ok(0);
        }

        let target_name = get_arg_str(&args, "player");
        let amount = if matches!(self.action, EcoAction::Reset) {
            0.0
        } else {
            let raw = get_arg_str(&args, "amount");
            match parse_money(&raw) {
                Some(v) => v,
                None => {
                    sender.send_error(prefixed_message("&cSố tiền không hợp lệ!"));
                    return Ok(0);
                }
            }
        };

        let online_target = server.get_player_by_name(&target_name);
        let res = with_state(|s| {
            let uuid = if let Some(p) = &online_target {
                let uid = p.get_id().to_string();
                s.ensure_account(&uid, &p.get_name());
                uid
            } else if let Some(uid) = s.resolve_uuid(&target_name) {
                uid
            } else {
                return Err(format!("&cKhông tìm thấy người chơi &e{target_name}&c!"));
            };

            let start_bal = s.config.starting_balance;
            let acc = s.economy.accounts.get_mut(&uuid).expect("account exists");
            match self.action {
                EcoAction::Give => acc.balance += amount,
                EcoAction::Take => acc.balance = (acc.balance - amount).max(0.0),
                EcoAction::Set => acc.balance = amount,
                EcoAction::Reset => acc.balance = start_bal,
            }
            let out = (acc.name.clone(), acc.balance);
            s.save_economy();
            Ok(out)
        });

        match res {
            Ok((name, new_bal)) => {
                sender.send_message(prefixed_message(&format!(
                    "&aĐã cập nhật số dư của &d{name} &athành &e${}&a.",
                    format_money(new_bal)
                )));
                Ok(1)
            }
            Err(e) => {
                sender.send_error(prefixed_message(&e));
                Ok(0)
            }
        }
    }
}

