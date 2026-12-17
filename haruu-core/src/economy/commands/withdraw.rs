use super::super::*;

pub(super) struct WithdrawCommand;
impl CommandHandler for WithdrawCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể rút tờ séc!"));
            return Ok(0);
        };
        let amount_raw = get_arg_str(&args, "amount");
        let Some(amount) = parse_money(&amount_raw) else {
            sender.send_error(prefixed_message("&cSố tiền rút không hợp lệ! Ví dụ: /withdraw 10k"));
            return Ok(0);
        };

        let uuid = player.get_id().to_string();
        let name = player.get_name();
        let deducted = with_state(|s| {
            let bal = s.ensure_account(&uuid, &name).balance;
            if bal < amount {
                return Err(format!("&cBạn không đủ tiền! Hiện có: &a${}", format_money(bal)));
            }
            if let Some(acc) = s.economy.accounts.get_mut(&uuid) {
                acc.balance -= amount;
            }
            s.save_economy();
            Ok(())
        });

        if let Err(err) = deducted {
            sender.send_error(prefixed_message(&err));
            return Ok(0);
        }

        let note = ItemStack::of("minecraft:paper", 1);
        let money_str = format_money(amount);
        note.set_custom_name(Some(legacy(&format!("&d&lTờ Séc HaruuMC &7(&a${money_str}&7)")))).await;
        note.set_lore(vec![
            legacy(&format!("&7Giá trị: &a${money_str}")),
            legacy(&format!("&7Người rút: &d{name}")),
            legacy("&eChuột phải để nạp tiền vào tài khoản!"),
        ]).await;
        note.set_enchantment_glint_override(Some(true)).await;

        let nbt = NbtTree {
            root: 0,
            tags: vec![
                NbtTag::Compound(vec![NbtEntry {
                    key: "amount".to_string(),
                    value: 1,
                }]),
                NbtTag::Double(amount),
            ],
        };
        note.set_custom_data(BANKNOTE_NS.to_string(), BANKNOTE_KEY.to_string(), nbt).await;

        if let Some(_leftover) = player.get_inventory().give_item(note, false).await {
            // Could not fit the banknote into the inventory: refund the withdrawn amount.
            let refunded = with_state(|s| {
                let acc = s.ensure_account(&uuid, &name);
                acc.balance += amount;
                let bal = acc.balance;
                s.save_economy();
                bal
            });
            player.send_system_message(
                prefixed_message(&format!(
                    "&cTúi đồ của bạn đã đầy, không thể tạo tờ séc! Đã hoàn lại &e${}&c vào tài khoản (số dư: &e${}&c).",
                    money_str,
                    format_money(refunded)
                )),
                true,
            );
            return Ok(0);
        }
        player.send_system_message(
            prefixed_message(&format!("&aĐã rút thành công tờ séc trị giá &e${money_str}&a!")),
            false,
        );
        Ok(1)
    }
}

