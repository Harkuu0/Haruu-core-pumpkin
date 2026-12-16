use std::collections::HashMap;

use pumpkin_plugin_api::{
    EventPriority, ItemStack, ItemStackExt, Player, Screen, Server,
    command::{Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType},
    commands::CommandHandler,
    common::{BlockPos, ClickType, NbtTree},
    events::{EventHandler, EventRef, PacketReceivedEvent},
    events_wit::ServerboundPacket,
    gui::Gui,
    java_packets::ServerboundPacket as JavaServerboundPacket,
    sounds::{Sound, SoundCategory},
    world,
};

use crate::{
    color::{legacy, prefixed_message},
    economy::{format_money, parse_money},
    shop_gui::gray_pane,
    state::{
        ActiveGui, AhBrowseState, AhSortMode, AuctionListing, PendingSignSearch, SerNbtTree,
        normalize_key, now_secs, with_state,
    },
};

pub struct AhCommand;
impl CommandHandler for AhCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể mở /ah!"));
            return Ok(0);
        };
        let uuid = player.get_id().to_string();
        if let Some(rem) = with_state(|s| s.is_combat_tagged(&uuid)) {
            player.send_system_message(
                prefixed_message(&format!("&cKhông thể mở /ah khi đang Combat Tag ({rem}s)!")),
                true,
            );
            return Ok(0);
        }
        let browse = with_state(|s| s.ah_browse.get(&uuid).cloned().unwrap_or_default());
        open_ah_main(&player, browse).await;
        Ok(1)
    }
}

pub struct AhSellCommand;
impl CommandHandler for AhSellCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng /ah sell!"));
            return Ok(0);
        };
        let uuid = player.get_id().to_string();
        if let Some(rem) = with_state(|s| s.is_combat_tagged(&uuid)) {
            player.send_system_message(
                prefixed_message(&format!("&cKhông thể đăng bán /ah khi đang Combat Tag ({rem}s)!")),
                true,
            );
            return Ok(0);
        }

        let raw_price = match args.get_value("price") {
            Arg::Simple(s) | Arg::Msg(s) => s,
            _ => String::new(),
        };
        let Some(price) = parse_money(&raw_price) else {
            player.send_system_message(
                prefixed_message("&cGiá tiền không hợp lệ! Ví dụ: /ah sell 500, 10k, 1.5m"),
                true,
            );
            return Ok(0);
        };

        let p_inv = player.get_inventory();
        let Some(item) = p_inv.get_main_hand() else {
            player.send_system_message(
                prefixed_message("&cBạn phải cầm vật phẩm trên tay chính để đăng bán!"),
                true,
            );
            return Ok(0);
        };

        let item_key = normalize_key(&item.get_registry_key().await);
        // Prevent selling banned CPvP items on AH too
        if item_key == "minecraft:end_crystal" || item_key == "minecraft:respawn_anchor" {
            player.send_system_message(
                prefixed_message("&cVật phẩm CPvP bị cấm giao dịch trên HaruuMC!"),
                true,
            );
            return Ok(0);
        }

        let count = item.get_count().await;
        let custom_name = match item.get_custom_name().await {
            Some(tc) => tc.get_text(),
            None => pretty_item_name(&item_key),
        };
        let nbt_tree = match item.to_nbt().await {
            Ok(Some(nbt)) => nbt,
            Ok(None) => {
                player.send_system_message(
                    prefixed_message("&cKhông thể đóng gói vật phẩm trống!"),
                    true,
                );
                return Ok(0);
            }
            Err(e) => {
                player.send_system_message(
                    prefixed_message(&format!("&cLỗi đọc dữ liệu vật phẩm: {e}")),
                    true,
                );
                return Ok(0);
            }
        };

        // Remove item from player's hand BEFORE adding to AH to prevent dupes
        p_inv.set_main_hand(None).await;

        let name = player.get_name();
        let fee_res = with_state(|s| {
            let fee = s.config.ah_listing_fee.max(0.0);
            let bal = s.ensure_account(&uuid, &name).balance;
            if fee > 0.0 && bal < fee {
                return Err(fee);
            }
            if fee > 0.0
                && let Some(acc) = s.economy.accounts.get_mut(&uuid)
            {
                acc.balance -= fee;
                s.save_economy();
            }
            let now = now_secs();
            let dur = s.config.ah_duration_seconds.max(60);
            let id = s.auctions.next_id;
            s.auctions.next_id = s.auctions.next_id.saturating_add(1);
            let listing = AuctionListing {
                id,
                seller_uuid: uuid.clone(),
                seller_name: name.clone(),
                price,
                item_key: item_key.clone(),
                display_name: custom_name.clone(),
                count,
                created_at: now,
                expires_at: now.saturating_add(dur),
                item_nbt: SerNbtTree::from(&nbt_tree),
            };
            s.auctions.listings.insert(id, listing);
            s.save_auctions();
            Ok((id, fee))
        });

        match fee_res {
            Ok((id, fee)) => {
                player.play_sound(Sound::EntityExperienceOrbPickup, SoundCategory::Ui, 0.8, 1.3);
                let fee_note = if fee > 0.0 {
                    format!(" &7(phí đăng: &e${}&7)", format_money(fee))
                } else {
                    String::new()
                };
                player.send_system_message(
                    prefixed_message(&format!(
                        "&aĐã đăng bán &e{count}x {custom_name} &7(#{id}) &avới giá &e${}&a!{fee_note}",
                        format_money(price)
                    )),
                    false,
                );
            }
            Err(fee) => {
                // Refund item if fee check failed
                let restored = ItemStack::from_nbt(&nbt_tree)
                    .unwrap_or_else(|| ItemStack::of(&item_key, count));
                player.get_inventory().give_item(restored, true).await;
                player.send_system_message(
                    prefixed_message(&format!(
                        "&cKhông đủ tiền trả phí đăng bán (&e${}&c)!",
                        format_money(fee)
                    )),
                    true,
                );
            }
        }
        Ok(1)
    }
}

pub struct AhSearchCommand;
impl CommandHandler for AhSearchCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng /ah search!"));
            return Ok(0);
        };
        let uuid = player.get_id().to_string();
        if let Some(rem) = with_state(|s| s.is_combat_tagged(&uuid)) {
            player.send_system_message(
                prefixed_message(&format!("&cKhông thể mở /ah khi đang Combat Tag ({rem}s)!")),
                true,
            );
            return Ok(0);
        }

        let query_raw = match args.get_value("query") {
            Arg::Simple(s) | Arg::Msg(s) => s,
            _ => String::new(),
        };
        let trimmed = query_raw.trim();
        let new_query = if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("clear") {
            None
        } else {
            Some(trimmed.to_string())
        };

        let browse = with_state(|s| {
            let entry = s.ah_browse.entry(uuid.clone()).or_default();
            entry.query = new_query;
            entry.page = 1;
            entry.clone()
        });
        open_ah_main(&player, browse).await;
        Ok(1)
    }
}

pub struct SignSearchPacketHandler;
impl EventHandler<PacketReceivedEvent> for SignSearchPacketHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PacketReceivedEvent>) {
        let Ok(mut ev) = event.get() else { return };
        let ServerboundPacket::Java(JavaServerboundPacket::SUpdateSign(pkt)) = &ev.packet else {
            return;
        };

        let uuid = ev.player.get_id().to_string();
        let pending_opt = with_state(|s| s.pending_sign_search.remove(&uuid));
        let Some(pending) = pending_opt else {
            return;
        };

        let combined = [
            pkt.line_1.trim(),
            pkt.line_2.trim(),
            pkt.line_3.trim(),
            pkt.line_4.trim(),
        ]
        .into_iter()
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");

        ev.cancelled = true;
        let player = ev.player.clone();
        let _ = event.set(ev);

        // Restore the client-side temporary oak_sign block immediately
        player.reset_block_change(pending.sign_pos);

        let mut browse = pending.return_state;
        browse.page = 1;
        browse.query = if combined.is_empty() || combined.eq_ignore_ascii_case("clear") {
            None
        } else {
            Some(combined)
        };

        let browse_clone = browse.clone();
        with_state(|s| {
            s.ah_browse.insert(uuid, browse_clone);
        });

        open_ah_main(&player, browse).await;
    }
}

pub fn register_commands(context: &pumpkin_plugin_api::Context) -> impl std::future::Future<Output = ()> + '_ {
    async move {
        let ah = Command::new(&["ah".to_string(), "auction".to_string()], "Mở Chợ Đấu Giá HaruuMC")
            .then(
                CommandNode::literal("sell").then(
                    CommandNode::argument("price", &ArgumentType::String(StringType::SingleWord))
                        .execute(AhSellCommand),
                ),
            )
            .then(
                CommandNode::literal("search").then(
                    CommandNode::argument("query", &ArgumentType::String(StringType::Greedy))
                        .execute(AhSearchCommand),
                ),
            )
            .execute(AhCommand);
        context.register_command(ah, "haruu.ah".to_string()).await;
    }
}

pub fn register_events(context: &pumpkin_plugin_api::Context) {
    context.register_event_handler::<PacketReceivedEvent, _>(
        SignSearchPacketHandler,
        EventPriority::Highest,
        true,
    );
}

pub async fn open_ah_main(player: &Player, mut browse: AhBrowseState) {
    let uuid = player.get_id().to_string();
    let now = now_secs();

    let (mut filtered, my_count, seller_counts) = with_state(|s| {
        s.prune_expired_auctions();
        let mut seller_counts: HashMap<String, usize> = HashMap::new();
        for l in s.auctions.listings.values() {
            *seller_counts.entry(l.seller_uuid.clone()).or_insert(0) += 1;
        }

        let query_lower = browse.query.as_ref().map(|q| q.to_lowercase());
        let my_count = s
            .auctions
            .listings
            .values()
            .filter(|l| l.seller_uuid == uuid)
            .count();

        let list: Vec<AuctionListing> = s
            .auctions
            .listings
            .values()
            .filter(|l| {
                if let Some(ref q) = query_lower {
                    l.item_key.to_lowercase().contains(q)
                        || l.display_name.to_lowercase().contains(q)
                        || l.seller_name.to_lowercase().contains(q)
                } else {
                    true
                }
            })
            .cloned()
            .collect();

        (list, my_count, seller_counts)
    });

    // Apply chosen sort mode
    let query_lower = browse.query.as_ref().map(|q| q.to_lowercase());
    filtered.sort_by(|a, b| match browse.sort {
        AhSortMode::HighestPrice => b
            .price
            .total_cmp(&a.price)
            .then_with(|| b.created_at.cmp(&a.created_at)),
        AhSortMode::LowestPrice => a
            .price
            .total_cmp(&b.price)
            .then_with(|| b.created_at.cmp(&a.created_at)),
        AhSortMode::MostListedNewest => {
            let ca = seller_counts.get(&a.seller_uuid).copied().unwrap_or(0);
            let cb = seller_counts.get(&b.seller_uuid).copied().unwrap_or(0);
            b.created_at.cmp(&a.created_at).then_with(|| cb.cmp(&ca))
        }
        AhSortMode::MostRelevant => {
            if let Some(ref q) = query_lower {
                let score = |l: &AuctionListing| -> u8 {
                    let key_short = l.item_key.strip_prefix("minecraft:").unwrap_or(&l.item_key);
                    let dn = l.display_name.to_lowercase();
                    if key_short == q || dn == *q {
                        3
                    } else if key_short.starts_with(q) || dn.starts_with(q) {
                        2
                    } else {
                        1
                    }
                };
                score(b)
                    .cmp(&score(a))
                    .then_with(|| b.created_at.cmp(&a.created_at))
            } else {
                b.created_at
                    .cmp(&a.created_at)
                    .then_with(|| a.price.total_cmp(&b.price))
            }
        }
    });

    let total_items = filtered.len();
    let total_pages = (total_items.max(1)).div_ceil(45);
    if browse.page < 1 {
        browse.page = 1;
    }
    if browse.page > total_pages {
        browse.page = total_pages;
    }

    let title_str = match &browse.query {
        Some(q) => format!("&5&lAH &8| &dTìm: &f{q}"),
        None => "&5&lHARUUMC &8| &dĐấu Giá (AH)".to_string(),
    };
    let gui = Gui::new(Screen::Generic9x6, legacy(&title_str));
    gui.set_allow_grab_items(false).await;
    gui.set_allow_put_items(false).await;

    let mut slot_listings = HashMap::new();
    let start = (browse.page - 1) * 45;
    for (idx, listing) in filtered.iter().skip(start).take(45).enumerate() {
        let display_item = render_listing_item(listing, now, listing.seller_uuid == uuid).await;
        gui.set_item(idx as u32, display_item).await;
        slot_listings.insert(idx, listing.id);
    }

    // Bottom navigation bar (slots 45..54)
    let filler = gray_pane().await;
    for slot in 45..54u32 {
        gui.set_item(slot, filler.clone().await).await;
    }

    // Slot 45: Previous page arrow
    if browse.page > 1 {
        let prev = ItemStack::of("minecraft:arrow", 1);
        prev.set_custom_name(Some(legacy("&e&l← Trang Trước"))).await;
        prev.set_lore(&[legacy(&format!(
            "&7Chuyển sang trang &e{}/{total_pages}",
            browse.page - 1
        ))])
            .await;
        gui.set_item(45, prev).await;
    }

    // Slot 48: Hopper - Sort Modes
    let hopper = ItemStack::of("minecraft:hopper", 1);
    hopper.set_custom_name(Some(legacy("&6&lChế Độ Sắp Xếp"))).await;
    let modes = [
        AhSortMode::HighestPrice,
        AhSortMode::LowestPrice,
        AhSortMode::MostListedNewest,
        AhSortMode::MostRelevant,
    ];
    let mut sort_lore: Vec<_> = modes
        .into_iter()
        .map(|m| {
            if m == browse.sort {
                legacy(&format!("&a▸ &f{}", m.label()))
            } else {
                legacy(&format!("&7  {}", m.label()))
            }
        })
        .collect();
    sort_lore.push(legacy("&eNhấp để chuyển chế độ!"));
    hopper.set_lore(&sort_lore).await;
    gui.set_item(48, hopper).await;

    // Slot 49: Nether Star - Page & Total items info
    let star = ItemStack::of("minecraft:nether_star", 1);
    star.set_custom_name(Some(legacy("&d&lThông Tin Đấu Giá"))).await;
    let query_label = browse.query.as_deref().unwrap_or("Không có");
    star.set_lore(&[
        legacy(&format!("&7Trang {}/{}", browse.page, total_pages)),
        legacy(&format!("&7Tổng số vật phẩm trong GUI: &b{total_items}")),
        legacy(&format!("&7Tìm kiếm hiện tại: &f{query_label}")),
    ])
    .await;
    gui.set_item(49, star).await;

    // Slot 50: Writable Book - Sign GUI search
    let book = ItemStack::of("minecraft:writable_book", 1);
    book.set_custom_name(Some(legacy("&b&lTìm Kiếm Vật Phẩm"))).await;
    book.set_lore(&[
        legacy("&eChuột trái: &fMở bảng gỗ nhập tên tiếng Anh"),
        legacy("&eChuột phải: &fXóa bộ lọc tìm kiếm"),
        legacy("&7Ví dụ: &fdiamond_sword, mace, totem"),
    ])
    .await;
    gui.set_item(50, book).await;

    // Slot 51: Ender Chest - My Listings
    let ec = ItemStack::of("minecraft:ender_chest", 1);
    ec.set_custom_name(Some(legacy("&5&lVật Phẩm Đang Bán"))).await;
    ec.set_lore(&[
        legacy(&format!("&7Bạn đang treo: &e{my_count} vật phẩm")),
        legacy("&eNhấp để xem & thu hồi vật phẩm!"),
    ])
    .await;
    gui.set_item(51, ec).await;

    // Slot 53: Next page arrow
    if browse.page < total_pages {
        let next = ItemStack::of("minecraft:arrow", 1);
        next.set_custom_name(Some(legacy("&e&lTrang Sau →"))).await;
        next.set_lore(&[legacy(&format!(
            "&7Chuyển sang trang &e{}/{total_pages}",
            browse.page + 1
        ))])
            .await;
        gui.set_item(53, next).await;
    }

    player.open_gui(gui).await;
    let browse_save = browse.clone();
    with_state(|s| {
        s.ah_browse.insert(uuid.clone(), browse_save);
        s.active_guis.insert(
            uuid,
            ActiveGui::AhMain {
                page: browse.page,
                sort: browse.sort,
                query: browse.query,
                slot_listings,
            },
        );
    });
}

pub async fn open_ah_confirm(player: &Player, listing: &AuctionListing, return_state: AhBrowseState) {
    let gui = Gui::new(Screen::Generic9x1, legacy("&5&lConfirm Purchase"));
    gui.set_allow_grab_items(false).await;
    gui.set_allow_put_items(false).await;

    let filler = gray_pane().await;
    for slot in [0u32, 1, 3, 4, 5, 7] {
        gui.set_item(slot, filler.clone().await).await;
    }

    let price_str = format_money(listing.price);

    // Slot 2: Item preview
    let preview = ItemStack::from_nbt(&NbtTree::from(&listing.item_nbt))
        .unwrap_or_else(|| ItemStack::of(&listing.item_key, listing.count));
    preview
        .add_lore(legacy(&format!("&7Người bán: &f{}", listing.seller_name)))
        .await;
    preview
        .add_lore(legacy(&format!("&7Giá mua: &a${price_str}")))
        .await;
    gui.set_item(2, preview).await;

    // Slot 6: Lime stained glass pane - Confirm
    let confirm = ItemStack::of("minecraft:lime_stained_glass_pane", 1);
    confirm.set_custom_name(Some(legacy("&a&lXÁC NHẬN MUA"))).await;
    confirm
        .set_lore(&[
            legacy(&format!("&7Giá tiền: &a${price_str}")),
            legacy("&eNhấp để mua vật phẩm này!"),
        ])
        .await;
    gui.set_item(6, confirm).await;

    // Slot 8: Red stained glass pane - Cancel
    let cancel = ItemStack::of("minecraft:red_stained_glass_pane", 1);
    cancel.set_custom_name(Some(legacy("&c&lHỦY BỎ"))).await;
    cancel
        .set_lore(&[legacy("&7Quay lại danh sách /ah")])
        .await;
    gui.set_item(8, cancel).await;

    player.open_gui(gui).await;
    let uuid = player.get_id().to_string();
    with_state(|s| {
        s.active_guis.insert(
            uuid,
            ActiveGui::AhConfirm {
                listing_id: listing.id,
                return_state,
            },
        );
    });
}

pub async fn open_ah_my_listings(player: &Player, return_state: AhBrowseState) {
    let uuid = player.get_id().to_string();
    let now = now_secs();
    let mine: Vec<AuctionListing> = with_state(|s| {
        s.prune_expired_auctions();
        let mut list: Vec<AuctionListing> = s
            .auctions
            .listings
            .values()
            .filter(|l| l.seller_uuid == uuid)
            .cloned()
            .collect();
        list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        list
    });

    let gui = Gui::new(Screen::Generic9x6, legacy("&5&lAH - Vật Phẩm Của Bạn"));
    gui.set_allow_grab_items(false).await;
    gui.set_allow_put_items(false).await;

    let mut slot_listings = HashMap::new();
    for (idx, listing) in mine.iter().take(45).enumerate() {
        let item = ItemStack::from_nbt(&NbtTree::from(&listing.item_nbt))
            .unwrap_or_else(|| ItemStack::of(&listing.item_key, listing.count));
        let rem = listing.expires_at.saturating_sub(now);
        let h = rem / 3600;
        let m = (rem % 3600) / 60;
        item.add_lore(legacy("&8&m------------------")).await;
        item.add_lore(legacy(&format!("&7Giá treo: &a${}", format_money(listing.price))))
            .await;
        item.add_lore(legacy(&format!("&7Còn lại: &e{h}h {m}m"))).await;
        item.add_lore(legacy("&cChuột phải để hủy bán & thu hồi!"))
            .await;
        gui.set_item(idx as u32, item).await;
        slot_listings.insert(idx, listing.id);
    }

    let filler = gray_pane().await;
    for slot in 45..54u32 {
        gui.set_item(slot, filler.clone().await).await;
    }

    // Slot 45 (bottom-left): Red stained glass pane to go back to /ah
    let back = ItemStack::of("minecraft:red_stained_glass_pane", 1);
    back.set_custom_name(Some(legacy("&c&lQuay lại /ah"))).await;
    back.set_lore(&[legacy("&7Bấm để trở về Đấu Giá")])
        .await;
    gui.set_item(45, back).await;

    player.open_gui(gui).await;
    with_state(|s| {
        s.active_guis.insert(
            uuid,
            ActiveGui::AhMyListings {
                slot_listings,
                return_state,
            },
        );
    });
}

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
                    open_ah_my_listings(player, browse).await;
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

                        if let Some(seller) = server.get_player_by_uuid(&bought.seller_uuid) {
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
            slot_listings,
            return_state,
        } => {
            if slot_usize == 45 {
                player.play_sound(Sound::UiButtonClick, SoundCategory::Ui, 0.7, 1.0);
                open_ah_main(player, return_state).await;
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
                open_ah_my_listings(player, return_state).await;
            }
        }
        _ => {}
    }
}

async fn open_sign_search_gui(player: &Player, return_state: AhBrowseState) {
    let uuid = player.get_id().to_string();
    let w = player.get_world();
    let pos = player.get_position();
    let min_y = w.get_min_y();
    let max_y = min_y + w.get_height() as i32;
    let sign_y = (pos.1.floor() as i32 + 2).clamp(min_y + 1, max_y - 2);
    let sign_pos = BlockPos {
        x: pos.0.floor() as i32,
        y: sign_y,
        z: pos.2.floor() as i32,
    };

    let Some(oak_sign) = world::get_block_by_name("minecraft:oak_sign") else {
        player.send_system_message(
            prefixed_message("&eKhông thể mở bảng gỗ! Hãy dùng &f/ah search <từ_khóa>"),
            false,
        );
        return;
    };
    let sign_state_id = world::get_default_state_from_block(&oak_sign).id;

    with_state(|s| {
        s.active_guis.remove(&uuid);
        s.pending_sign_search.insert(
            uuid,
            PendingSignSearch {
                sign_pos,
                return_state,
            },
        );
    });

    // Close inventory screen first? Sending fake block + open_sign_editor directly replaces client screen cleanly,
    // and we also close handled screen if player is on Java.
    player.close_inventory().await;
    player.send_block_change(sign_pos, sign_state_id);
    player.open_sign_editor(sign_pos, true);
    player.send_system_message(
        prefixed_message("&eNhập tên vật phẩm tiếng Anh (VD: &fmace&e, &fdiamond_sword&e) rồi nhấn Done!"),
        false,
    );
}

async fn render_listing_item(listing: &AuctionListing, now: u64, is_mine: bool) -> ItemStack {
    let item = ItemStack::from_nbt(&NbtTree::from(&listing.item_nbt))
        .unwrap_or_else(|| ItemStack::of(&listing.item_key, listing.count));
    let rem = listing.expires_at.saturating_sub(now);
    let hours = rem / 3600;
    let mins = (rem % 3600) / 60;

    item.add_lore(legacy("&8&m------------------")).await;
    item.add_lore(legacy(&format!("&7Người bán: &f{}", listing.seller_name)))
        .await;
    item.add_lore(legacy(&format!("&7Giá bán: &a${}", format_money(listing.price))))
        .await;
    item.add_lore(legacy(&format!("&7Còn lại: &e{hours}h {mins}m")))
        .await;
    if is_mine {
        item.add_lore(legacy("&7(Đây là vật phẩm của bạn)"))
            .await;
    } else {
        item.add_lore(legacy("&eNhấp để mua vật phẩm!")).await;
    }
    item
}

#[must_use]
pub fn pretty_item_name(key: &str) -> String {
    let raw = key.strip_prefix("minecraft:").unwrap_or(key);
    raw.split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
