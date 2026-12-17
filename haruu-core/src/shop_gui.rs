use pumpkin_plugin_api::{
    ItemStack, ItemStackExt, Player, Screen,
    command::{Command, CommandError, CommandSender, ConsumedArgs},
    commands::CommandHandler,
    common::ClickType,
    gui::Gui,
    host::sounds::{Sound, SoundCategory},
};

use crate::{
    color::{legacy, prefixed_message},
    economy::format_money,
    state::{ActiveGui, ShopItemConfig, with_state},
};

pub struct ShopCommand;

impl CommandHandler for ShopCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: pumpkin_plugin_api::Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể mở /shop!"));
            return Ok(0);
        };
        let uuid = player.get_id().to_string();
        if let Some(rem) = with_state(|s| s.is_combat_tagged(&uuid)) {
            player.send_system_message(
                prefixed_message(&format!("&cKhông thể mở Shop khi đang Combat Tag ({rem}s)!")),
                true,
            );
            return Ok(0);
        }
        open_shop_main(&player).await;
        Ok(1)
    }
}

pub fn register_commands(context: &pumpkin_plugin_api::Context) -> impl std::future::Future<Output = ()> + '_ {
    async move {
        let cmd = Command::new(&["shop".to_string()], crate::i18n::translate("Mở cửa hàng HaruuMC").as_str()).execute(ShopCommand);
        context.register_command(cmd, "haruu.shop".to_string()).await;
    }
}

pub async fn open_shop_main(player: &Player) {
    let shop = with_state(|s| s.shop.clone());
    let gui = Gui::new(Screen::Generic9x3, legacy(&shop.main_title));
    gui.set_allow_grab_items(false).await;
    gui.set_allow_put_items(false).await;

    // Fill background with gray stained glass pane
    let filler = gray_pane().await;
    for slot in 0..27u32 {
        gui.set_item(slot, filler.clone().await).await;
    }

    for cat in &shop.categories {
        if cat.slot < 27 {
            let item = ItemStack::of(&cat.icon, 1);
            item.set_custom_name(Some(legacy(&cat.name))).await;
            let mut lore_lines = Vec::with_capacity(cat.lore.len() + 1);
            for line in &cat.lore {
                lore_lines.push(legacy(line));
            }
            lore_lines.push(legacy("&eNhấp để mở danh mục!"));
            item.set_lore(lore_lines).await;
            gui.set_item(cat.slot, item).await;
        }
    }

    player.open_gui(gui).await;
    let uuid = player.get_id().to_string();
    with_state(|s| {
        s.active_guis.insert(uuid, ActiveGui::ShopMain);
    });
}

pub async fn open_shop_category(player: &Player, category_id: &str) {
    let cat_opt = with_state(|s| {
        s.shop
            .categories
            .iter()
            .find(|c| c.id == category_id)
            .cloned()
    });
    let Some(cat) = cat_opt else {
        open_shop_main(player).await;
        return;
    };

    let clean_name = strip_legacy_codes(&cat.name);
    let title = format!("&5SHOP - {clean_name}");
    let gui = Gui::new(Screen::Generic9x3, legacy(&title));
    gui.set_allow_grab_items(false).await;
    gui.set_allow_put_items(false).await;

    let filler = gray_pane().await;
    for slot in 0..27u32 {
        gui.set_item(slot, filler.clone().await).await;
    }

    for entry in &cat.items {
        if entry.slot < 27 {
            let item = ItemStack::of(&entry.material, 1);
            item.set_custom_name(Some(legacy(&entry.name))).await;
            let price_str = format_money(entry.price);
            let stack_price = format_money(entry.price * 64.0);
            let mut lore = Vec::with_capacity(entry.lore.len() + 3);
            for l in &entry.lore {
                lore.push(legacy(l));
            }
            lore.push(legacy(&format!("&7Giá 1 cái: &a${price_str}")));
            lore.push(legacy(&format!("&7Giá 1 stack (64): &a${stack_price}")));
            lore.push(legacy("&eNhấp để chọn mua!"));
            item.set_lore(lore).await;
            gui.set_item(entry.slot, item).await;
        }
    }

    // Slot 18 (bottom-left): Red stained glass pane to go back to /shop
    let back = ItemStack::of("minecraft:red_stained_glass_pane", 1);
    back.set_custom_name(Some(legacy("&c&lQuay lại /shop"))).await;
    back.set_lore(vec![legacy("&7Bấm để trở về menu chính")]).await;
    gui.set_item(18, back).await;

    player.open_gui(gui).await;
    let uuid = player.get_id().to_string();
    with_state(|s| {
        s.active_guis.insert(
            uuid,
            ActiveGui::ShopCategory {
                category_id: category_id.to_string(),
            },
        );
    });
}

pub async fn open_shop_confirm(player: &Player, category_id: &str, item_cfg: &ShopItemConfig) {
    let gui = Gui::new(Screen::Generic9x1, legacy("&5&lConfirm Purchase"));
    gui.set_allow_grab_items(false).await;
    gui.set_allow_put_items(false).await;

    let filler = gray_pane().await;
    for slot in [0u32, 1, 3, 4, 5, 7] {
        gui.set_item(slot, filler.clone().await).await;
    }

    let unit_str = format_money(item_cfg.price);
    let stack_str = format_money(item_cfg.price * 64.0);

    // Slot 2: Preview item
    let preview = ItemStack::of(&item_cfg.material, 1);
    preview.set_custom_name(Some(legacy(&item_cfg.name))).await;
    preview
        .set_lore(vec![
            legacy(&format!("&7Đơn giá (1 cái): &a${unit_str}")),
            legacy(&format!("&7Giá 1 stack (64): &a${stack_str}")),
        ])
        .await;
    gui.set_item(2, preview).await;

    // Slot 6: Lime stained glass pane - Confirm
    let confirm = ItemStack::of("minecraft:lime_stained_glass_pane", 1);
    confirm.set_custom_name(Some(legacy("&a&lXÁC NHẬN MUA"))).await;
    confirm
        .set_lore(vec![
            legacy(&format!("&eChuột trái: &fMua &a1 cái &7(&a${unit_str}&7)")),
            legacy(&format!("&eChuột phải: &fMua &a64 cái &7(&a${stack_str}&7)")),
        ])
        .await;
    gui.set_item(6, confirm).await;

    // Slot 8: Red stained glass pane - Cancel
    let cancel = ItemStack::of("minecraft:red_stained_glass_pane", 1);
    cancel.set_custom_name(Some(legacy("&c&lHỦY BỎ"))).await;
    cancel
        .set_lore(vec![legacy("&7Bấm để quay lại danh mục Shop")])
        .await;
    gui.set_item(8, cancel).await;

    player.open_gui(gui).await;
    let uuid = player.get_id().to_string();
    with_state(|s| {
        s.active_guis.insert(
            uuid,
            ActiveGui::ShopConfirm {
                category_id: category_id.to_string(),
                item: item_cfg.clone(),
            },
        );
    });
}

pub async fn handle_shop_click(
    player: &Player,
    slot: i16,
    click_type: ClickType,
    gui_state: ActiveGui,
) {
    if slot < 0 {
        return;
    }
    let slot_u32 = slot as u32;
    let uuid = player.get_id().to_string();
    let name = player.get_name();

    match gui_state {
        ActiveGui::ShopMain => {
            if let Some(cat_id) = with_state(|s| {
                s.shop
                    .categories
                    .iter()
                    .find(|c| c.slot == slot_u32)
                    .map(|c| c.id.clone())
            }) {
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.7, 1.2);
                open_shop_category(player, &cat_id).await;
            }
        }
        ActiveGui::ShopCategory { category_id } => {
            if slot_u32 == 18 {
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.7, 1.0);
                open_shop_main(player).await;
                return;
            }
            let item_opt = with_state(|s| {
                s.shop
                    .categories
                    .iter()
                    .find(|c| c.id == category_id)
                    .and_then(|c| c.items.iter().find(|i| i.slot == slot_u32).cloned())
            });
            if let Some(item_cfg) = item_opt {
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.7, 1.2);
                open_shop_confirm(player, &category_id, &item_cfg).await;
            }
        }
        ActiveGui::ShopConfirm { category_id, item } => {
            if slot_u32 == 8 {
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.7, 0.9);
                open_shop_category(player, &category_id).await;
                return;
            }
            if slot_u32 == 6 {
                if !item.price.is_finite() || item.price <= 0.0 {
                    player.play_sound(Sound::EntityVillagerNo, SoundCategory::Ui, 0.8, 1.0);
                    player.send_system_message(
                        prefixed_message("&cGiá vật phẩm này không hợp lệ, vui lòng báo quản trị viên!"),
                        true,
                    );
                    return;
                }
                let qty: u8 = match click_type {
                    ClickType::Right | ClickType::ShiftRight => 64,
                    _ => 1,
                };
                let total_cost = item.price * f64::from(qty);
                if !total_cost.is_finite() || total_cost <= 0.0 {
                    player.play_sound(Sound::EntityVillagerNo, SoundCategory::Ui, 0.8, 1.0);
                    player.send_system_message(
                        prefixed_message("&cTổng giá trị giao dịch không hợp lệ!"),
                        true,
                    );
                    return;
                }
                let paid = with_state(|s| {
                    let bal = s.ensure_account(&uuid, &name).balance;
                    if bal < total_cost {
                        return Err(bal);
                    }
                    if let Some(acc) = s.economy.accounts.get_mut(&uuid) {
                        acc.balance -= total_cost;
                    }
                    s.save_economy();
                    Ok(())
                });

                match paid {
                    Ok(()) => {
                        let bought = ItemStack::of(&item.material, qty);
                        let max_stack = bought.get_max_count().await.max(1);
                        if qty <= max_stack {
                            player.get_inventory().give_item(bought, true).await;
                        } else {
                            // Split cleanly into max-stack-sized items (e.g. Ender Pearls max 16, Totem max 1)
                            let mut rem = qty;
                            while rem > 0 {
                                let give_amt = rem.min(max_stack);
                                player
                                    .get_inventory()
                                    .give_item(ItemStack::of(&item.material, give_amt), true)
                                    .await;
                                rem -= give_amt;
                            }
                        }
                        player.play_sound(Sound::EntityExperienceOrbPickup, SoundCategory::Ui, 0.8, 1.2);
                        player.send_system_message(
                            prefixed_message(&format!(
                                "&aĐã mua &e{qty}x {} &avới giá &e${}&a!",
                                strip_legacy_codes(&item.name),
                                format_money(total_cost)
                            )),
                            false,
                        );
                        open_shop_category(player, &category_id).await;
                    }
                    Err(bal) => {
                        player.play_sound(Sound::EntityVillagerNo, SoundCategory::Ui, 0.8, 1.0);
                        player.send_system_message(
                            prefixed_message(&format!(
                                "&cKhông đủ tiền! Cần &e${} &c(hiện có &a${}&c).",
                                format_money(total_cost),
                                format_money(bal)
                            )),
                            true,
                        );
                    }
                }
            }
        }
        _ => {}
    }
}

pub async fn gray_pane() -> ItemStack {
    let pane = ItemStack::of("minecraft:gray_stained_glass_pane", 1);
    pane.set_custom_name(Some(legacy("&r"))).await;
    pane
}

#[must_use]
pub fn strip_legacy_codes(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '&' || c == '§' {
            let _ = chars.next();
        } else {
            out.push(c);
        }
    }
    out
}
