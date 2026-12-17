use super::super::*;

pub(super) struct BountyPlaceCommand;
impl CommandHandler for BountyPlaceCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể treo thưởng!"));
            return Ok(0);
        };
        let target_name = get_arg_str(&args, "player");
        let amount_raw = get_arg_str(&args, "amount");
        let Some(amount) = parse_money(&amount_raw) else {
            sender.send_error(prefixed_message("&cSố tiền truy nã không hợp lệ!"));
            return Ok(0);
        };

        let sender_uuid = player.get_id().to_string();
        let sender_name = player.get_name();
        let online_target = server.get_player_by_name(&target_name);

        let res = with_state(|s| {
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
                return Err("&cBạn không thể tự treo thưởng truy nã lên chính mình!".to_string());
            }

            let bal = s.ensure_account(&sender_uuid, &sender_name).balance;
            if bal < amount {
                return Err(format!("&cBạn không đủ tiền! Hiện có: &a${}", format_money(bal)));
            }

            if let Some(acc) = s.economy.accounts.get_mut(&sender_uuid) {
                acc.balance -= amount;
            }
            let (t_name, new_bounty) = if let Some(acc) = s.economy.accounts.get_mut(&target_uuid) {
                acc.bounty += amount;
                (acc.name.clone(), acc.bounty)
            } else {
                (target_name.clone(), amount)
            };
            s.save_economy();
            Ok((t_name, new_bounty))
        });

        match res {
            Ok((t_name, total_bounty)) => {
                server
                    .broadcast_message(
                        prefixed_message(&format!(
                            "&d{sender_name} &fđã treo thưởng &c${} &flên đầu &e{t_name}&f! (Tổng truy nã: &c${}&f)",
                            format_money(amount),
                            format_money(total_bounty)
                        )),
                        prefixed_message(""),
                    )
                    .await;
                Ok(1)
            }
            Err(e) => {
                sender.send_error(prefixed_message(&e));
                Ok(0)
            }
        }
    }
}

pub(super) struct BountiesCommand;
impl CommandHandler for BountiesCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let page = get_arg_str(&args, "page").parse::<usize>().unwrap_or(1).max(1);
        let (list, cur, total) = with_state(|s| {
            let mut items: Vec<(&str, f64)> = s
                .economy
                .accounts
                .values()
                .filter(|a| a.bounty > 0.0)
                .map(|a| (a.name.as_str(), a.bounty))
                .collect();
            items.sort_by(|a, b| b.1.total_cmp(&a.1));
            let per_page = 10usize;
            let total_pages = items.len().div_ceil(per_page).max(1);
            let cur = page.min(total_pages);
            let slice = items
                .into_iter()
                .skip((cur - 1) * per_page)
                .take(per_page)
                .map(|(name, bounty)| (name.to_string(), bounty))
                .collect::<Vec<_>>();
            (slice, cur, total_pages)
        });

        sender.send_message(prefixed_message(&format!(
            "&c&lDANH SÁCH TRUY NÃ &7(Trang {cur}/{total})"
        )));
        if list.is_empty() {
            sender.send_message(legacy("&7Hiện chưa có ai bị treo thưởng truy nã."));
        } else {
            for (idx, (name, bounty)) in list.into_iter().enumerate() {
                sender.send_message(legacy(&format!(
                    "&c#{} &f{name} &7- &e${}",
                    (cur - 1) * 10 + idx + 1,
                    format_money(bounty)
                )));
            }
        }
        Ok(1)
    }
}

