use std::sync::Arc;

use pumpkin_plugin_api::{
    ItemStack, ItemStackExt, Player, Screen,
    command::{Command, CommandError, CommandNode, CommandSender, ConsumedArgs},
    commands::CommandHandler,
    gui::Gui,
    inventory::Inventory,
    sounds::{Sound, SoundCategory},
};

use crate::{
    ah_gui::pretty_item_name,
    color::{legacy, prefixed_message},
    economy::format_money,
    shop_gui::gray_pane,
    state::{ActiveGui, normalize_key, with_state},
};

pub const SELL_GUI_CONTENT_SLOTS: u32 = 45;
pub const SELL_GUI_CONFIRM_SLOT: u32 = 53;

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

pub async fn open_sell_gui(player: &Player) {
    let gui = Gui::new(Screen::Generic9x6, legacy("&e&lSell Menu"));
    gui.set_allow_grab_items(true).await;
    gui.set_allow_put_items(true).await;

    // Bottom bar slots 45..52: Gray stained glass pane separator
    let pane = gray_pane().await;
    for slot in SELL_GUI_CONTENT_SLOTS..SELL_GUI_CONFIRM_SLOT {
        gui.set_item(slot, pane.clone().await).await;
    }

    let inv = Arc::new(gui.get_inventory().await);
    refresh_confirm_button(&inv).await;

    player.open_gui(gui).await;
    let uuid = player.get_id().to_string();
    with_state(|s| {
        s.active_guis
            .insert(uuid, ActiveGui::SellBox { inventory: inv });
    });
}

/// Rebuilds slot 53 ("Click to Confirm" enchanted sword) lore from current items in slots 0..45.
pub async fn refresh_confirm_button(inv: &Inventory) {
    let prices = with_state(|s| s.prices.prices.clone());
    let mut lines: Vec<String> = Vec::new();
    let mut total_value = 0.0_f64;
    let mut unsellable_count = 0_u32;

    for slot in 0..SELL_GUI_CONTENT_SLOTS {
        let Some(item) = inv.get_item(slot) else {
            continue;
        };
        let key = normalize_key(&item.get_registry_key().await);
        let count = u32::from(item.get_count().await);
        let display_name = match item.get_custom_name().await {
            Some(tc) => {
                let t = tc.get_text();
                if t.is_empty() {
                    pretty_item_name(&key)
                } else {
                    t
                }
            }
            None => pretty_item_name(&key),
        };

        if let Some(&unit_price) = prices.get(&key)
            && unit_price > 0.0
        {
            let subtotal = unit_price * f64::from(count);
            total_value += subtotal;
            lines.push(format!(
                "&7{count}x &c{display_name}: &e${}",
                format_money_exact(subtotal)
            ));
        } else {
            unsellable_count += count;
        }
    }

    // Ensure bottom separator panes remain intact in case of drag/shift edge cases
    let pane = gray_pane().await;
    for slot in SELL_GUI_CONTENT_SLOTS..SELL_GUI_CONFIRM_SLOT {
        let needs_pane = match inv.get_item(slot) {
            Some(existing) => normalize_key(&existing.get_registry_key().await) != "minecraft:gray_stained_glass_pane",
            None => true,
        };
        if needs_pane {
            inv.set_item(slot, Some(pane.clone().await)).await;
        }
    }

    let confirm = ItemStack::of("minecraft:wooden_sword", 1);
    confirm
        .set_custom_name(Some(legacy("&e&lClick to Confirm")))
        .await;
    confirm.set_enchantment_glint_override(Some(true)).await;

    let mut lore = Vec::new();
    if lines.is_empty() {
        lore.push(legacy("&7Bỏ vật phẩm vào các ô trống phía trên"));
    } else {
        for l in lines.iter().take(12) {
            lore.push(legacy(l));
        }
        if lines.len() > 12 {
            lore.push(legacy(&format!("&7... và {} mục khác", lines.len() - 12)));
        }
    }
    if unsellable_count > 0 {
        lore.push(legacy(&format!(
            "&8({unsellable_count} vật phẩm không bán được sẽ hoàn trả)"
        )));
    }
    lore.push(legacy(&format!(
        "&f&lTotal: &b${}",
        format_money_exact(total_value)
    )));
    confirm.set_lore(&lore).await;

    inv.set_item(SELL_GUI_CONFIRM_SLOT, Some(confirm)).await;
}

/// Executes batch sale when player clicks Slot 53 ("Click to Confirm").
pub async fn confirm_sell_box(player: &Player, inv: &Inventory) {
    let prices = with_state(|s| s.prices.prices.clone());
    let mut total_earned = 0.0_f64;
    let mut sold_count = 0_u32;
    let mut returned: Vec<ItemStack> = Vec::new();

    for slot in 0..SELL_GUI_CONTENT_SLOTS {
        let Some(item) = inv.get_item(slot) else {
            continue;
        };
        let key = normalize_key(&item.get_registry_key().await);
        if let Some(&unit_price) = prices.get(&key)
            && unit_price > 0.0
        {
            let cnt = u32::from(item.get_count().await);
            total_earned += unit_price * f64::from(cnt);
            sold_count += cnt;
            inv.set_item(slot, None).await;
        } else {
            returned.push(item);
            inv.set_item(slot, None).await;
        }
    }

    if sold_count == 0 {
        // Put any unsellable items back into the GUI slots if they clicked Confirm with nothing sellable
        for (idx, item) in returned.into_iter().enumerate() {
            inv.set_item(idx as u32, Some(item)).await;
        }
        refresh_confirm_button(inv).await;
        player.play_sound(Sound::EntityVillagerNo, SoundCategory::Ui, 0.8, 1.0);
        player.send_system_message(
            prefixed_message("&eChưa có vật phẩm nào hợp lệ để bán trong Sell Menu!"),
            true,
        );
        return;
    }

    // Remove SellBox state BEFORE closing inventory so InventoryCloseEvent won't double-return items
    let uuid = player.get_id().to_string();
    let name = player.get_name();
    with_state(|s| {
        s.active_guis.remove(&uuid);
        s.ensure_account(&uuid, &name).balance += total_earned;
        s.save_economy();
    });

    inv.clear().await;
    player.close_inventory().await;

    let returned_len = returned.len();
    for item in returned {
        player.get_inventory().give_item(item, true).await;
    }

    player.play_sound(Sound::EntityExperienceOrbPickup, SoundCategory::Ui, 0.8, 1.2);
    player.send_system_message(
        prefixed_message(&format!(
            "&aĐã bán &e{sold_count} vật phẩm &athu về &e${} &7(&a${}&7)!",
            format_money(total_earned),
            format_money_exact(total_earned)
        )),
        false,
    );

    if returned_len > 0 {
        player.send_system_message(
            prefixed_message(&format!(
                "&eĐã hoàn trả &f{returned_len} &evật phẩm không thể bán vào túi đồ."
            )),
            false,
        );
    }
}

/// Safely returns all items from slots 0..45 if player closes Sell Menu without confirming.
pub async fn handle_sell_box_close(player: &Player, inv: &Inventory) {
    let mut returned: Vec<ItemStack> = Vec::new();
    for slot in 0..SELL_GUI_CONTENT_SLOTS {
        if let Some(item) = inv.get_item(slot) {
            returned.push(item);
        }
    }
    inv.clear().await;

    let count = returned.len();
    for item in returned {
        player.get_inventory().give_item(item, true).await;
    }

    if count > 0 {
        player.send_system_message(
            prefixed_message("&eĐã hủy bán và hoàn trả vật phẩm về túi đồ của bạn."),
            false,
        );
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
        let prices = with_state(|s| s.prices.prices.clone());

        let mut total_earned = 0.0_f64;
        let mut total_items = 0_u32;

        for (slot, maybe_item) in items.into_iter().enumerate() {
            let Some(item) = maybe_item else { continue };
            let key = normalize_key(&item.get_registry_key().await);
            if let Some(&unit_price) = prices.get(&key)
                && unit_price > 0.0
            {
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
fn format_money_exact(val: f64) -> String {
    if !val.is_finite() || val <= 0.0 {
        return "0".to_string();
    }
    if (val - val.round()).abs() < 0.005 {
        format!("{:.1}", val.round())
    } else {
        let s = format!("{:.2}", val);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

pub fn register_commands(context: &pumpkin_plugin_api::Context) -> impl std::future::Future<Output = ()> + '_ {
    async move {
        let sell = Command::new(&["sell".to_string()], "Mở giao diện bán đồ hoặc bán vật phẩm trên tay")
            .then(CommandNode::literal("hand").execute(SellHandCommand))
            .execute(SellCommand);
        context.register_command(sell, "haruu.sell".to_string()).await;

        let sellall = Command::new(&["sellall".to_string()], "Bán toàn bộ vật phẩm hợp lệ trong túi đồ")
            .execute(SellAllCommand);
        context.register_command(sellall, "haruu.sellall".to_string()).await;
    }
}
