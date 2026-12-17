use super::*;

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
    refresh_confirm_button(player, &inv).await;

    player.open_gui(gui).await;
    let uuid = player.get_id().to_string();
    with_state(|s| {
        s.active_guis
            .insert(uuid, ActiveGui::SellBox { inventory: inv });
    });
}

/// Removes any items that were dragged/placed into the protected bottom bar slots.
async fn take_stray_protected_items(inv: &Inventory) -> Vec<ItemStack> {
    let pane_key = "minecraft:gray_stained_glass_pane";
    let mut stray = Vec::new();
    for slot in SELL_GUI_CONTENT_SLOTS..SELL_GUI_CONFIRM_SLOT {
        if let Some(item) = inv.get_item(slot)
            && normalize_key(&item.get_registry_key().await) != pane_key
        {
            inv.set_item(slot, None).await;
            stray.push(item);
        }
    }
    if let Some(item) = inv.get_item(SELL_GUI_CONFIRM_SLOT) {
        let key = normalize_key(&item.get_registry_key().await);
        if key != "minecraft:wooden_sword" {
            inv.set_item(SELL_GUI_CONFIRM_SLOT, None).await;
            stray.push(item);
        } else {
            let count = u32::from(item.get_count().await);
            if count > 1 {
                inv.set_item(SELL_GUI_CONFIRM_SLOT, None).await;
                stray.push(ItemStack::of(
                    "minecraft:wooden_sword",
                    u8::try_from(count - 1).unwrap_or(u8::MAX),
                ));
            }
        }
    }
    stray
}

/// Rebuilds slot 53 ("Click to Confirm" enchanted sword) lore from current items in slots 0..45.
pub async fn refresh_confirm_button(player: &Player, inv: &Inventory) {
    let stray = take_stray_protected_items(inv).await;
    for item in stray {
        player.get_inventory().give_item(item, true).await;
    }

    let mut entries: Vec<(String, u32, String)> = Vec::new();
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
        entries.push((key, count, display_name));
    }
    let price_options: Vec<Option<f64>> = with_state(|s| {
        entries
            .iter()
            .map(|(key, _, _)| {
                s.prices
                    .prices
                    .get(key)
                    .copied()
                    .filter(|price| price.is_finite() && *price > 0.0)
            })
            .collect()
    });

    let mut lines: Vec<String> = Vec::new();
    let mut total_value = 0.0_f64;
    let mut unsellable_count = 0_u32;
    for ((_, count, display_name), unit_price) in entries.into_iter().zip(price_options) {
        if let Some(unit_price) = unit_price {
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
    confirm.set_lore(lore).await;

    inv.set_item(SELL_GUI_CONFIRM_SLOT, Some(confirm)).await;
}

/// Executes batch sale when player clicks Slot 53 ("Click to Confirm").
pub async fn confirm_sell_box(player: &Player, inv: &Inventory) {
    let mut entries: Vec<(u32, ItemStack, String)> = Vec::new();
    for slot in 0..SELL_GUI_CONTENT_SLOTS {
        let Some(item) = inv.get_item(slot) else {
            continue;
        };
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
    let mut sold_count = 0_u32;
    let mut returned: Vec<ItemStack> = Vec::new();
    for ((slot, item, _), unit_price) in entries.into_iter().zip(price_options) {
        if let Some(unit_price) = unit_price {
            let cnt = u32::from(item.get_count().await);
            total_earned += unit_price * f64::from(cnt);
            sold_count += cnt;
        } else {
            returned.push(item);
        }
        inv.set_item(slot, None).await;
    }
    returned.extend(take_stray_protected_items(inv).await);

    if sold_count == 0 {
        // Put any unsellable items back into the GUI slots if they clicked Confirm with nothing sellable
        for (idx, item) in returned.into_iter().enumerate() {
            if (idx as u32) < SELL_GUI_CONTENT_SLOTS {
                inv.set_item(idx as u32, Some(item)).await;
            } else {
                player.get_inventory().give_item(item, true).await;
            }
        }
        refresh_confirm_button(player, inv).await;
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
    returned.extend(take_stray_protected_items(inv).await);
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

pub(super) fn format_money_exact(val: f64) -> String {
    if !val.is_finite() || val <= 0.0 {
        return "0".to_string();
    }
    if (val - val.round()).abs() < 0.005 {
        format!("{:.0}", val.round())
    } else {
        let s = format!("{:.2}", val);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}
