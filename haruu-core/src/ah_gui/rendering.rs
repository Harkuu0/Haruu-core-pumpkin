use super::*;

pub(super) async fn open_sign_search_gui(player: &Player, return_state: AhBrowseState) {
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
                created_at: now_secs(),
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

pub(super) async fn render_listing_item(listing: &AuctionListing, now: u64, is_mine: bool) -> ItemStack {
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
