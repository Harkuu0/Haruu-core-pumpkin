use super::super::*;

// -----------------------------------------------------------------------------
// Commands
// -----------------------------------------------------------------------------

pub(super) struct BalanceSelfCommand;
impl CommandHandler for BalanceSelfCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_message(prefixed_message("&cHãy dùng: /bal <tên_người_chơi>"));
            return Ok(0);
        };
        let uuid = player.get_id().to_string();
        let name = player.get_name();
        let (bal, bounty) = with_state(|s| {
            let acc = s.ensure_account(&uuid, &name);
            (acc.balance, acc.bounty)
        });
        sender.send_message(prefixed_message(&format!(
            "&fSố dư của bạn: &a${} &7(Truy nã: &c${}&7)",
            format_money(bal),
            format_money(bounty)
        )));
        Ok(1)
    }
}

pub(super) struct BalanceOtherCommand;
impl CommandHandler for BalanceOtherCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let target_name = get_arg_str(&args, "player");
        if target_name.is_empty() {
            return BalanceSelfCommand.handle(sender, server, args).await;
        }
        let online_player = server.get_player_by_name(&target_name);
        let result = with_state(|s| {
            if let Some(p) = &online_player {
                let acc = s.ensure_account(&p.get_id().to_string(), &p.get_name());
                Some((acc.name.clone(), acc.balance, acc.bounty))
            } else {
                s.resolve_uuid(&target_name).and_then(|uuid| {
                    s.economy
                        .accounts
                        .get(&uuid)
                        .map(|a| (a.name.clone(), a.balance, a.bounty))
                })
            }
        });
        match result {
            Some((name, bal, bounty)) => {
                sender.send_message(prefixed_message(&format!(
                    "&fSố dư của &d{name}&f: &a${} &7(Truy nã: &c${}&7)",
                    format_money(bal),
                    format_money(bounty)
                )));
                Ok(1)
            }
            None => {
                sender.send_error(prefixed_message(&format!(
                    "&cKhông tìm thấy dữ liệu người chơi &e{target_name}&c!"
                )));
                Ok(0)
            }
        }
    }
}

pub(super) struct PayCommand;
impl CommandHandler for PayCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng lệnh này!"));
            return Ok(0);
        };
        let target_name = get_arg_str(&args, "player");
        let amount_raw = get_arg_str(&args, "amount");
        let Some(amount) = parse_money(&amount_raw) else {
            sender.send_error(prefixed_message("&cSố tiền không hợp lệ! Ví dụ: /pay Steve 1.5k"));
            return Ok(0);
        };

        let sender_uuid = player.get_id().to_string();
        let sender_name = player.get_name();
        if target_name.eq_ignore_ascii_case(&sender_name) {
            sender.send_error(prefixed_message("&cBạn không thể tự chuyển tiền cho chính mình!"));
            return Ok(0);
        }

        let online_target = server.get_player_by_name(&target_name);
        let outcome = with_state(|s| {
            let target_uuid = if let Some(p) = &online_target {
                let uid = p.get_id().to_string();
                s.ensure_account(&uid, &p.get_name());
                uid
            } else if let Some(uid) = s.resolve_uuid(&target_name) {
                uid
            } else {
                return Err(format!("&cKhông tìm thấy người chơi &e{target_name}&c!"));
            };

            if target_uuid == sender_uuid {
                return Err("&cBạn không thể tự chuyển tiền cho chính mình!".to_string());
            }

            let sender_bal = s.ensure_account(&sender_uuid, &sender_name).balance;
            if sender_bal < amount {
                return Err(format!(
                    "&cBạn không đủ tiền! Hiện có: &a${}",
                    format_money(sender_bal)
                ));
            }

            if let Some(acc) = s.economy.accounts.get_mut(&sender_uuid) {
                acc.balance -= amount;
            }
            let target_display = if let Some(acc) = s.economy.accounts.get_mut(&target_uuid) {
                acc.balance += amount;
                acc.name.clone()
            } else {
                target_name.clone()
            };
            s.save_economy();
            Ok(target_display)
        });

        match outcome {
            Ok(t_name) => {
                let money_str = format_money(amount);
                player.send_system_message(
                    prefixed_message(&format!("&aBạn đã chuyển &e${money_str} &acho &d{t_name}&a!")),
                    false,
                );
                if let Some(t) = online_target {
                    t.send_system_message(
                        prefixed_message(&format!("&aBạn nhận được &e${money_str} &atừ &d{sender_name}&a!")),
                        false,
                    );
                }
                Ok(1)
            }
            Err(err_msg) => {
                sender.send_error(prefixed_message(&err_msg));
                Ok(0)
            }
        }
    }
}

pub(super) struct BaltopCommand;
impl CommandHandler for BaltopCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let page_raw = get_arg_str(&args, "page");
        let page = page_raw.parse::<usize>().unwrap_or(1).max(1);

        let (entries, total_pages) = with_state(|s| {
            let mut list: Vec<(&str, f64)> = s
                .economy
                .accounts
                .values()
                .map(|a| (a.name.as_str(), a.balance))
                .collect();
            list.sort_by(|a, b| b.1.total_cmp(&a.1));
            let per_page = 10usize;
            let total_pages = list.len().div_ceil(per_page).max(1);
            let clamped = page.min(total_pages);
            let start = (clamped - 1) * per_page;
            let slice = list
                .into_iter()
                .skip(start)
                .take(per_page)
                .enumerate()
                .map(|(i, (n, b))| (start + i + 1, n.to_string(), b))
                .collect::<Vec<_>>();
            (slice, (clamped, total_pages))
        });

        sender.send_message(prefixed_message(&format!(
            "&d&lBẢNG XẾP HẠNG ĐẠI GIA &7(Trang {}/{})",
            total_pages.0, total_pages.1
        )));
        if entries.is_empty() {
            sender.send_message(legacy("&7Chưa có dữ liệu tài khoản nào."));
        } else {
            for (rank, name, bal) in entries {
                sender.send_message(legacy(&format!(
                    "&5#{rank} &f{name} &7- &a${}",
                    format_money(bal)
                )));
            }
        }
        Ok(1)
    }
}

