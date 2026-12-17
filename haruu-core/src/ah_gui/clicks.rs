use super::*;

pub async fn handle_ah_click(
    player: &Player,
    server: &Server,
    slot: i16,
    click_type: ClickType,
    gui_state: ActiveGui,
) {
    if slot < 0 {
        return;
    }
    let slot_usize = slot as usize;
    let uuid = player.get_id().to_string();
    let name = player.get_name();

    match gui_state {
        ActiveGui::AhMain {
            page,
            sort,
            query,
            slot_listings,
        } => {
            let browse = AhBrowseState {
                page,
                sort,
                query: query.clone(),
            };
            match slot_usize {
                0..=44 => {
                    let Some(&listing_id) = slot_listings.get(&slot_usize) else {
                        return;
                    };
                    let listing_opt = with_state(|s| s.auctions.listings.get(&listing_id).cloned());
                    let Some(listing) = listing_opt else {
                        player.send_system_message(
                            prefixed_message("&cVật phẩm này vừa được mua hoặc đã hết hạn!"),
                            true,
                        );
                        open_ah_main(player, browse).await;
                        return;
                    };
                    if listing.seller_uuid == uuid {
                        player.play_sound(Sound::EntityVillagerNo, SoundCategory::Ui, 0.7, 1.0);
                        player.send_system_message(
                            prefixed_message("&eĐây là vật phẩm của bạn! Hãy vào mục Ender Chest để thu hồi."),
                            true,
                        );
                        return;
                    }
                    player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.7, 1.2);
                    open_ah_confirm(player, &listing, browse).await;
                }
                45 => {
                    if page > 1 {
                        player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.7, 1.0);
                        open_ah_main(
                            player,
                            AhBrowseState {
                                page: page - 1,
                                sort,
                                query,
                            },
                        )
                        .await;
                    }
                }
                48 => {
                    player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.7, 1.2);
                    open_ah_main(
                        player,
                        AhBrowseState {
                            page: 1,
                            sort: sort.next(),
                            query,
                        },
                    )
                    .await;
                }
                50 => {
                    if matches!(click_type, ClickType::Right | ClickType::ShiftRight) {
                        player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.7, 1.0);
                        open_ah_main(
                            player,
                            AhBrowseState {
                                page: 1,
                                sort,
                                query: None,
                            },
                        )
                        .await;
                    } else {
                        // Left-click: open temporary Sign Editor GUI to type search query
                        player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.7, 1.2);
                        open_sign_search_gui(player, browse).await;
                    }
                }
                51 => {
                    player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.7, 1.2);
                    open_ah_my_listings(player, browse, 1).await;
                }
                53 => {
                    player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.7, 1.0);
                    open_ah_main(
                        player,
                        AhBrowseState {
                            page: page + 1,
                            sort,
                            query,
                        },
                    )
                    .await;
                }
                _ => {}
            }
        }
        ActiveGui::AhConfirm {
            listing_id,
            return_state,
        } => {
            if slot_usize == 8 {
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.7, 0.9);
                open_ah_main(player, return_state).await;
                return;
            }
            if slot_usize == 6 {
                // ATOMIC ANTI-DUPE TRANSACTION: remove listing first while checking funds
                let purchase_res: Result<AuctionListing, String> = with_state(|s| {
                    s.prune_expired_auctions();
                    let Some(existing) = s.auctions.listings.get(&listing_id).cloned() else {
                        return Err("Vật phẩm này đã được người khác mua hoặc vừa hết hạn!".into());
                    };
                    if existing.seller_uuid == uuid {
                        return Err("Bạn không thể tự mua vật phẩm của chính mình!".into());
                    }
                    if !existing.price.is_finite() || existing.price <= 0.0 {
                        return Err("Giá vật phẩm không hợp lệ!".into());
                    }
                    let bal = s.ensure_account(&uuid, &name).balance;
                    if bal < existing.price {
                        return Err(format!(
                            "Không đủ tiền! Cần ${} (hiện có ${}).",
                            format_money(existing.price),
                            format_money(bal)
                        ));
                    }
                    // Atomic removal BEFORE any balance mutation or item grant
                    let removed = s
                        .auctions
                        .listings
                        .remove(&listing_id)
                        .ok_or_else(|| "Vật phẩm không còn tồn tại!".to_string())?;
                    if let Some(buyer_acc) = s.economy.accounts.get_mut(&uuid) {
                        buyer_acc.balance -= removed.price;
                    }
                    s.ensure_account(&removed.seller_uuid, &removed.seller_name).balance +=
                        removed.price;
                    s.save_auctions();
                    s.save_economy();
                    Ok(removed)
                });

                match purchase_res {
                    Ok(bought) => {
                        let stack = ItemStack::from_nbt(&NbtTree::from(&bought.item_nbt))
                            .unwrap_or_else(|| ItemStack::of(&bought.item_key, bought.count));
                        player.get_inventory().give_item(stack, true).await;
                        player.play_sound(
                            Sound::EntityExperienceOrbPickup,
                            SoundCategory::Ui,
                            0.8,
                            1.2,
                        );
                        player.send_system_message(
                            prefixed_message(&format!(
                                "&aĐã mua &e{}x {} &atừ &f{} &avới giá &e${}&a!",
                                bought.count,
                                bought.display_name,
                                bought.seller_name,
                                format_money(bought.price)
                            )),
                            false,
                        );

                        if let Some(seller_uuid) = parse_uuid(&bought.seller_uuid)
                            && let Some(seller) = server.get_player_by_uuid(seller_uuid)
                        {
                            seller.send_system_message(
                                prefixed_message(&format!(
                                    "&f{name} &ađã mua &e{}x {} &acủa bạn với giá &e+${}&a!",
                                    bought.count,
                                    bought.display_name,
                                    format_money(bought.price)
                                )),
                                false,
                            );
                        }
                        open_ah_main(player, return_state).await;
                    }
                    Err(msg) => {
                        player.play_sound(Sound::EntityVillagerNo, SoundCategory::Ui, 0.8, 1.0);
                        player.send_system_message(prefixed_message(&format!("&c{msg}")), true);
                        open_ah_main(player, return_state).await;
                    }
                }
            }
        }
        ActiveGui::AhMyListings {
            page,
            slot_listings,
            return_state,
        } => {
            if slot_usize == 45 {
                if page > 1 {
                    player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.7, 1.0);
                    open_ah_my_listings(player, return_state, page - 1).await;
                }
                return;
            }
            if slot_usize == 49 {
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.7, 1.0);
                open_ah_main(player, return_state).await;
                return;
            }
            if slot_usize == 53 {
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.7, 1.0);
                open_ah_my_listings(player, return_state, page + 1).await;
                return;
            }
            if let Some(&listing_id) = slot_listings.get(&slot_usize) {
                if !matches!(click_type, ClickType::Right | ClickType::ShiftRight) {
                    player.send_system_message(
                        prefixed_message("&eHãy nhấn &fChuột Phải &eđể hủy bán và thu hồi vật phẩm!"),
                        true,
                    );
                    return;
                }
                let reclaimed = with_state(|s| {
                    let matches_owner = s
                        .auctions
                        .listings
                        .get(&listing_id)
                        .is_some_and(|l| l.seller_uuid == uuid);
                    if !matches_owner {
                        return None;
                    }
                    let removed = s.auctions.listings.remove(&listing_id)?;
                    s.save_auctions();
                    Some(removed)
                });
                if let Some(listing) = reclaimed {
                    let stack = ItemStack::from_nbt(&NbtTree::from(&listing.item_nbt))
                        .unwrap_or_else(|| ItemStack::of(&listing.item_key, listing.count));
                    player.get_inventory().give_item(stack, true).await;
                    player.play_sound(Sound::EntityItemPickup, SoundCategory::Ui, 0.8, 1.1);
                    player.send_system_message(
                        prefixed_message(&format!(
                            "&aĐã thu hồi &e{}x {} &avề túi đồ!",
                            listing.count, listing.display_name
                        )),
                        false,
                    );
                }
                open_ah_my_listings(player, return_state, page).await;
            }
        }
        _ => {}
    }
}

