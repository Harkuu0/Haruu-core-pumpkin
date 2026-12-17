use super::*;
use super::ui::open_sell_gui;

pub struct SellCommand;
impl CommandHandler for SellCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: pumpkin_plugin_api::Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng /sell!"));
            return Ok(0);
        };
        let uuid = player.get_id().to_string();
        if let Some(rem) = with_state(|s| s.is_combat_tagged(&uuid)) {
            player.send_system_message(
                prefixed_message(&format!("&cKhông thể dùng /sell khi đang Combat Tag ({rem}s)!")),
                true,
            );
            return Ok(0);
        }

        open_sell_gui(&player).await;
        Ok(1)
    }
}


pub struct SellHandCommand;
impl CommandHandler for SellHandCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: pumpkin_plugin_api::Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng /sell hand!"));
            return Ok(0);
        };
        let uuid = player.get_id().to_string();
        if let Some(rem) = with_state(|s| s.is_combat_tagged(&uuid)) {
            player.send_system_message(
                prefixed_message(&format!("&cKhông thể bán đồ khi đang Combat Tag ({rem}s)!")),
                true,
            );
            return Ok(0);
        }

        let p_inv = player.get_inventory();
        let Some(item) = p_inv.get_main_hand() else {
            player.send_system_message(
                prefixed_message("&cTay chính của bạn đang trống!"),
                true,
            );
            return Ok(0);
        };

        let key = normalize_key(&item.get_registry_key().await);
        let count = item.get_count().await;
        let unit_price = with_state(|s| s.prices.prices.get(&key).copied());

        let Some(price) = unit_price else {
            player.send_system_message(
                prefixed_message("&cVật phẩm này không có trong danh sách thu mua (prices.json)!"),
                true,
            );
            return Ok(0);
        };
        if !price.is_finite() || price <= 0.0 {
            player.send_system_message(
                prefixed_message("&cGiá thu mua vật phẩm này không hợp lệ!"),
                true,
            );
            return Ok(0);
        }

        let earned = price * f64::from(count);
        p_inv.set_main_hand(None).await;
        let name = player.get_name();
        with_state(|s| {
            s.ensure_account(&uuid, &name).balance += earned;
            s.save_economy();
        });
        player.play_sound(Sound::EntityExperienceOrbPickup, SoundCategory::Ui, 0.8, 1.2);
        player.send_system_message(
            prefixed_message(&format!(
                "&aĐã bán &e{count}x {key} &athu về &e${}&a!",
                format_money(earned)
            )),
            false,
        );
        Ok(1)
    }
}

pub struct SellAllCommand;
impl CommandHandler for SellAllCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: pumpkin_plugin_api::Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng /sellall!"));
            return Ok(0);
        };
        let uuid = player.get_id().to_string();
        if let Some(rem) = with_state(|s| s.is_combat_tagged(&uuid)) {
            player.send_system_message(
                prefixed_message(&format!("&cKhông thể bán đồ khi đang Combat Tag ({rem}s)!")),
                true,
            );
            return Ok(0);
        }

        let p_inv = player.get_inventory();
        let storage = p_inv.as_inventory();
        let items = storage.get_all_items();
        let mut entries: Vec<(usize, ItemStack, String)> = Vec::new();
        for (slot, maybe_item) in items.into_iter().enumerate() {
            let Some(item) = maybe_item else { continue };
            let key = normalize_key(&item.get_registry_key().await);
            entries.push((slot, item, key));
        }
        let price_options: Vec<Option<f64>> = with_state(|s| {
            entries
                .iter()
                .map(|(_, _, key)| {
                    s.prices
                        .prices
                        .get(key)
                        .copied()
                        .filter(|price| price.is_finite() && *price > 0.0)
                })
                .collect()
        });

        let mut total_earned = 0.0_f64;
        let mut total_items = 0_u32;

        for ((slot, item, _), unit_price) in entries.into_iter().zip(price_options) {
            if let Some(unit_price) = unit_price {
                let cnt = u32::from(item.get_count().await);
                total_earned += unit_price * f64::from(cnt);
                total_items += cnt;
                storage.set_item(slot as u32, None).await;
            }
        }

        if total_items == 0 {
            player.send_system_message(
                prefixed_message("&eKhông có vật phẩm nào hợp lệ để bán trong túi đồ!"),
                true,
            );
            return Ok(0);
        }

        let name = player.get_name();
        with_state(|s| {
            s.ensure_account(&uuid, &name).balance += total_earned;
            s.save_economy();
        });
        player.play_sound(Sound::EntityExperienceOrbPickup, SoundCategory::Ui, 0.8, 1.2);
        player.send_system_message(
            prefixed_message(&format!(
                "&aĐã bán toàn bộ &e{total_items} vật phẩm &avà nhận &e${}&a!",
                format_money(total_earned)
            )),
            false,
        );
        Ok(1)
    }
}

#[must_use]
pub fn register_commands(context: &pumpkin_plugin_api::Context) -> impl std::future::Future<Output = ()> + '_ {
    async move {
        let sell = Command::new(&["sell".to_string()], crate::i18n::translate("Mở giao diện bán đồ hoặc bán vật phẩm trên tay").as_str())
            .then(CommandNode::literal("hand").execute(SellHandCommand))
            .execute(SellCommand);
        context.register_command(sell, "haruu.sell".to_string()).await;

        let sellall = Command::new(&["sellall".to_string()], crate::i18n::translate("Bán toàn bộ vật phẩm hợp lệ trong túi đồ").as_str())
            .execute(SellAllCommand);
        context.register_command(sellall, "haruu.sellall".to_string()).await;
    }
}
