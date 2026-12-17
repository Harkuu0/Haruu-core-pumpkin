use super::*;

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
            let fee = if s.config.ah_listing_fee.is_finite() {
                s.config.ah_listing_fee.max(0.0)
            } else {
                0.0
            };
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
        let pending_opt = with_state(|s| s.pending_sign_search.get(&uuid).cloned());
        let Some(pending) = pending_opt else {
            return;
        };

        // Must be the temporary sign we placed for this player, and not stale.
        let loc = pkt.location;
        let matches_pos = loc.0 == pending.sign_pos.x
            && loc.1 == pending.sign_pos.y
            && loc.2 == pending.sign_pos.z;
        let now = now_secs();
        if !matches_pos || now.saturating_sub(pending.created_at) > 120 {
            with_state(|s| {
                s.pending_sign_search.remove(&uuid);
            });
            ev.cancelled = true;
            let _ = event.set(ev);
            if let Ok(ev2) = event.get() {
                ev2.player.reset_block_change(pending.sign_pos);
            }
            return;
        }
        with_state(|s| {
            s.pending_sign_search.remove(&uuid);
        });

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
        let _ = event.set(ev);
        let Ok(ev2) = event.get() else { return };
        let player = ev2.player;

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

