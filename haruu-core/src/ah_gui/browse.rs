use super::*;

pub async fn open_ah_main(player: &Player, mut browse: AhBrowseState) {
    let uuid = player.get_id().to_string();
    let now = now_secs();
    let sort = browse.sort;
    let query_lower = browse.query.as_ref().map(|q| q.to_lowercase());
    let requested_page = browse.page;

    let (page_listings, total_items, total_pages, my_count, page) = with_state(|s| {
        s.prune_expired_auctions();
        let mut seller_counts: HashMap<&str, usize> = HashMap::new();
        let mut my_count = 0usize;
        let mut entries: Vec<(&AuctionListing, u8)> = Vec::new();
        let query = query_lower.as_deref();
        for listing in s.auctions.listings.values() {
            *seller_counts
                .entry(listing.seller_uuid.as_str())
                .or_insert(0) += 1;
            if listing.seller_uuid == uuid {
                my_count += 1;
            }
            if let Some(query) = query
                && !contains_query(&listing.item_key, query)
                && !contains_query(&listing.display_name, query)
                && !contains_query(&listing.seller_name, query)
            {
                continue;
            }
            let score = if sort == AhSortMode::MostRelevant
                && let Some(query) = query
            {
                relevance_score(listing, query)
            } else {
                0
            };
            entries.push((listing, score));
        }

        entries.sort_by(|(a, score_a), (b, score_b)| match sort {
            AhSortMode::HighestPrice => b
                .price
                .total_cmp(&a.price)
                .then_with(|| b.created_at.cmp(&a.created_at)),
            AhSortMode::LowestPrice => a
                .price
                .total_cmp(&b.price)
                .then_with(|| b.created_at.cmp(&a.created_at)),
            AhSortMode::MostListedNewest => {
                let ca = seller_counts.get(a.seller_uuid.as_str()).copied().unwrap_or(0);
                let cb = seller_counts.get(b.seller_uuid.as_str()).copied().unwrap_or(0);
                b.created_at.cmp(&a.created_at).then_with(|| cb.cmp(&ca))
            }
            AhSortMode::MostRelevant => {
                if query_lower.is_some() {
                    score_b
                        .cmp(score_a)
                        .then_with(|| b.created_at.cmp(&a.created_at))
                } else {
                    b.created_at
                        .cmp(&a.created_at)
                        .then_with(|| a.price.total_cmp(&b.price))
                }
            }
        });

        let total_items = entries.len();
        let total_pages = (total_items.max(1)).div_ceil(45);
        let page = requested_page.clamp(1, total_pages);
        let start = (page - 1) * 45;
        let page_listings: Vec<AuctionListing> = entries
            .into_iter()
            .skip(start)
            .take(45)
            .map(|(listing, _)| listing.clone())
            .collect();
        (page_listings, total_items, total_pages, my_count, page)
    });
    browse.page = page;

    deliver_expired_auction_returns(player).await;

    let title_str = match &browse.query {
        Some(q) => format!("&5&lAH &8| &dTìm: &f{q}"),
        None => "&5&lHARUUMC &8| &dĐấu Giá (AH)".to_string(),
    };
    let gui = Gui::new(Screen::Generic9x6, legacy(&title_str));
    gui.set_allow_grab_items(false).await;
    gui.set_allow_put_items(false).await;

    let mut slot_listings = HashMap::new();
    for (idx, listing) in page_listings.iter().enumerate() {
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
        prev.set_lore(vec![legacy(&format!(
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
                legacy(&format!("&a▸ &f{}", crate::i18n::translate(m.label())))
            } else {
                legacy(&format!("&7  {}", crate::i18n::translate(m.label())))
            }
        })
        .collect();
    sort_lore.push(legacy("&eNhấp để chuyển chế độ!"));
    hopper.set_lore(sort_lore).await;
    gui.set_item(48, hopper).await;

    // Slot 49: Nether Star - Page & Total items info
    let star = ItemStack::of("minecraft:nether_star", 1);
    star.set_custom_name(Some(legacy("&d&lThông Tin Đấu Giá"))).await;
    let query_label = browse.query.as_deref().unwrap_or("Không có");
    star.set_lore(vec![
        legacy(&format!("&7Trang {}/{}", browse.page, total_pages)),
        legacy(&format!("&7Tổng số vật phẩm trong GUI: &b{total_items}")),
        legacy(&format!("&7Tìm kiếm hiện tại: &f{query_label}")),
    ])
    .await;
    gui.set_item(49, star).await;

    // Slot 50: Writable Book - Sign GUI search
    let book = ItemStack::of("minecraft:writable_book", 1);
    book.set_custom_name(Some(legacy("&b&lTìm Kiếm Vật Phẩm"))).await;
    book.set_lore(vec![
        legacy("&eChuột trái: &fMở bảng gỗ nhập tên tiếng Anh"),
        legacy("&eChuột phải: &fXóa bộ lọc tìm kiếm"),
        legacy("&7Ví dụ: &fdiamond_sword, mace, totem"),
    ])
    .await;
    gui.set_item(50, book).await;

    // Slot 51: Ender Chest - My Listings
    let ec = ItemStack::of("minecraft:ender_chest", 1);
    ec.set_custom_name(Some(legacy("&5&lVật Phẩm Đang Bán"))).await;
    ec.set_lore(vec![
        legacy(&format!("&7Bạn đang treo: &e{my_count} vật phẩm")),
        legacy("&eNhấp để xem & thu hồi vật phẩm!"),
    ])
    .await;
    gui.set_item(51, ec).await;

    // Slot 53: Next page arrow
    if browse.page < total_pages {
        let next = ItemStack::of("minecraft:arrow", 1);
        next.set_custom_name(Some(legacy("&e&lTrang Sau →"))).await;
        next.set_lore(vec![legacy(&format!(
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
        .set_lore(vec![
            legacy(&format!("&7Giá tiền: &a${price_str}")),
            legacy("&eNhấp để mua vật phẩm này!"),
        ])
        .await;
    gui.set_item(6, confirm).await;

    // Slot 8: Red stained glass pane - Cancel
    let cancel = ItemStack::of("minecraft:red_stained_glass_pane", 1);
    cancel.set_custom_name(Some(legacy("&c&lHỦY BỎ"))).await;
    cancel
        .set_lore(vec![legacy("&7Quay lại danh sách /ah")])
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

pub async fn open_ah_my_listings(player: &Player, return_state: AhBrowseState, page: usize) {
    let uuid = player.get_id().to_string();
    let now = now_secs();
    let (page_listings, total_pages, page) = with_state(|s| {
        s.prune_expired_auctions();
        let mut mine: Vec<&AuctionListing> = s
            .auctions
            .listings
            .values()
            .filter(|l| l.seller_uuid == uuid)
            .collect();
        mine.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        let total_pages = mine.len().max(1).div_ceil(45);
        let page = page.clamp(1, total_pages);
        let start = (page - 1) * 45;
        let page_listings: Vec<AuctionListing> = mine
            .into_iter()
            .skip(start)
            .take(45)
            .cloned()
            .collect();
        (page_listings, total_pages, page)
    });
    deliver_expired_auction_returns(player).await;

    let gui = Gui::new(Screen::Generic9x6, legacy("&5&lAH - Vật Phẩm Của Bạn"));
    gui.set_allow_grab_items(false).await;
    gui.set_allow_put_items(false).await;

    let mut slot_listings = HashMap::new();
    for (idx, listing) in page_listings.iter().enumerate() {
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

    // Slot 45: Previous page
    if page > 1 {
        let prev = ItemStack::of("minecraft:arrow", 1);
        prev.set_custom_name(Some(legacy("&e&l← Trang Trước"))).await;
        prev.set_lore(vec![legacy(&format!(
            "&7Chuyển sang trang &e{}/{total_pages}",
            page - 1
        ))])
            .await;
        gui.set_item(45, prev).await;
    }

    // Slot 49: Red stained glass pane to go back to /ah
    let back = ItemStack::of("minecraft:red_stained_glass_pane", 1);
    back.set_custom_name(Some(legacy("&c&lQuay lại /ah"))).await;
    back.set_lore(vec![legacy(&format!(
        "&7Bấm để trở về Đấu Giá &8(Trang {page}/{total_pages})"
    ))])
        .await;
    gui.set_item(49, back).await;

    // Slot 53: Next page
    if page < total_pages {
        let next = ItemStack::of("minecraft:arrow", 1);
        next.set_custom_name(Some(legacy("&e&lTrang Sau →"))).await;
        next.set_lore(vec![legacy(&format!(
            "&7Chuyển sang trang &e{}/{total_pages}",
            page + 1
        ))])
            .await;
        gui.set_item(53, next).await;
    }

    player.open_gui(gui).await;
    with_state(|s| {
        s.active_guis.insert(
            uuid,
            ActiveGui::AhMyListings {
                page,
                slot_listings,
                return_state,
            },
        );
    });
}

