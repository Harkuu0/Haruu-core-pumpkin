use pumpkin_plugin_api::{
    EventPriority, ItemStack, ItemStackExt, Player, Server,
    command::{Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType},
    commands::CommandHandler,
    common::{Hand, NbtEntry, NbtTag, NbtTree},
    events::{
        EntityDamageByEntityEvent, EventHandler, EventRef, InteractAction, PlayerDeathEvent,
        PlayerInteractEvent, PlayerJoinEvent,
    },
};

use crate::{
    color::{legacy, prefixed_message},
    restrictions::is_op,
    state::{now_secs, normalize_key, with_state},
};

const BANKNOTE_NS: &str = "haruu";
const BANKNOTE_KEY: &str = "banknote";

/// Smart DonutSMP-style compact money formatting: `1.5K`, `240K`, `3.2M`, `1.1B`
#[must_use]
pub fn format_money(amount: f64) -> String {
    if !amount.is_finite() {
        return "0".to_string();
    }
    let sign = if amount < 0.0 { "-" } else { "" };
    let abs = amount.abs();
    let (divisor, suffix) = if abs >= 1_000_000_000_000.0 {
        (1_000_000_000_000.0, "T")
    } else if abs >= 1_000_000_000.0 {
        (1_000_000_000.0, "B")
    } else if abs >= 1_000_000.0 {
        (1_000_000.0, "M")
    } else if abs >= 1_000.0 {
        (1_000.0, "K")
    } else {
        (1.0, "")
    };
    let scaled = abs / divisor;
    let formatted = if suffix.is_empty() {
        if (scaled - scaled.round()).abs() < 0.005 {
            format!("{:.0}", scaled)
        } else {
            let s = format!("{:.2}", scaled);
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        }
    } else {
        let s = format!("{:.1}", scaled);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    format!("{sign}{formatted}{suffix}")
}

/// Parses human-friendly amounts like `100`, `1.5k`, `2.5M`, `1B`.
#[must_use]
pub fn parse_money(raw: &str) -> Option<f64> {
    let s = raw.trim().replace(',', "").to_lowercase();
    if s.is_empty() {
        return None;
    }
    let (num_part, mult) = if let Some(rest) = s.strip_suffix('t') {
        (rest, 1_000_000_000_000.0)
    } else if let Some(rest) = s.strip_suffix('b') {
        (rest, 1_000_000_000.0)
    } else if let Some(rest) = s.strip_suffix('m') {
        (rest, 1_000_000.0)
    } else if let Some(rest) = s.strip_suffix('k') {
        (rest, 1_000.0)
    } else {
        (s.as_str(), 1.0)
    };
    let val: f64 = num_part.parse().ok()?;
    let total = val * mult;
    if total.is_finite() && total > 0.0 {
        Some(total)
    } else {
        None
    }
}

fn get_arg_str(args: &ConsumedArgs, key: &str) -> String {
    match args.get_value(key) {
        Arg::Simple(s) | Arg::Msg(s) => s,
        _ => String::new(),
    }
}

// -----------------------------------------------------------------------------
// Commands
// -----------------------------------------------------------------------------

struct BalanceSelfCommand;
impl CommandHandler for BalanceSelfCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_message(prefixed_message("&cHãy dùng: /bal <tên_người_chơi>"));
            return Ok(0);
        };
        let uuid = player.get_id().to_string();
        let name = player.get_name();
        let (bal, bounty) = with_state(|s| {
            let acc = s.ensure_account(&uuid, &name);
            (acc.balance, acc.bounty)
        });
        sender.send_message(prefixed_message(&format!(
            "&fSố dư của bạn: &a${} &7(Truy nã: &c${}&7)",
            format_money(bal),
            format_money(bounty)
        )));
        Ok(1)
    }
}

struct BalanceOtherCommand;
impl CommandHandler for BalanceOtherCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let target_name = get_arg_str(&args, "player");
        if target_name.is_empty() {
            return BalanceSelfCommand.handle(sender, server, args).await;
        }
        let online_player = server.get_player_by_name(&target_name);
        let result = with_state(|s| {
            if let Some(p) = &online_player {
                let acc = s.ensure_account(&p.get_id().to_string(), &p.get_name());
                Some((acc.name.clone(), acc.balance, acc.bounty))
            } else {
                s.resolve_uuid(&target_name).and_then(|uuid| {
                    s.economy
                        .accounts
                        .get(&uuid)
                        .map(|a| (a.name.clone(), a.balance, a.bounty))
                })
            }
        });
        match result {
            Some((name, bal, bounty)) => {
                sender.send_message(prefixed_message(&format!(
                    "&fSố dư của &d{name}&f: &a${} &7(Truy nã: &c${}&7)",
                    format_money(bal),
                    format_money(bounty)
                )));
                Ok(1)
            }
            None => {
                sender.send_error(prefixed_message(&format!(
                    "&cKhông tìm thấy dữ liệu người chơi &e{target_name}&c!"
                )));
                Ok(0)
            }
        }
    }
}

struct PayCommand;
impl CommandHandler for PayCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng lệnh này!"));
            return Ok(0);
        };
        let target_name = get_arg_str(&args, "player");
        let amount_raw = get_arg_str(&args, "amount");
        let Some(amount) = parse_money(&amount_raw) else {
            sender.send_error(prefixed_message("&cSố tiền không hợp lệ! Ví dụ: /pay Steve 1.5k"));
            return Ok(0);
        };

        let sender_uuid = player.get_id().to_string();
        let sender_name = player.get_name();
        if target_name.eq_ignore_ascii_case(&sender_name) {
            sender.send_error(prefixed_message("&cBạn không thể tự chuyển tiền cho chính mình!"));
            return Ok(0);
        }

        let online_target = server.get_player_by_name(&target_name);
        let outcome = with_state(|s| {
            let target_uuid = if let Some(p) = &online_target {
                let uid = p.get_id().to_string();
                s.ensure_account(&uid, &p.get_name());
                uid
            } else if let Some(uid) = s.resolve_uuid(&target_name) {
                uid
            } else {
                return Err(format!("&cKhông tìm thấy người chơi &e{target_name}&c!"));
            };

            if target_uuid == sender_uuid {
                return Err("&cBạn không thể tự chuyển tiền cho chính mình!".to_string());
            }

            let sender_bal = s.ensure_account(&sender_uuid, &sender_name).balance;
            if sender_bal < amount {
                return Err(format!(
                    "&cBạn không đủ tiền! Hiện có: &a${}",
                    format_money(sender_bal)
                ));
            }

            if let Some(acc) = s.economy.accounts.get_mut(&sender_uuid) {
                acc.balance -= amount;
            }
            let target_display = if let Some(acc) = s.economy.accounts.get_mut(&target_uuid) {
                acc.balance += amount;
                acc.name.clone()
            } else {
                target_name.clone()
            };
            s.save_economy();
            Ok(target_display)
        });

        match outcome {
            Ok(t_name) => {
                let money_str = format_money(amount);
                player.send_system_message(
                    prefixed_message(&format!("&aBạn đã chuyển &e${money_str} &acho &d{t_name}&a!")),
                    false,
                );
                if let Some(t) = online_target {
                    t.send_system_message(
                        prefixed_message(&format!("&aBạn nhận được &e${money_str} &atừ &d{sender_name}&a!")),
                        false,
                    );
                }
                Ok(1)
            }
            Err(err_msg) => {
                sender.send_error(prefixed_message(&err_msg));
                Ok(0)
            }
        }
    }
}

struct BaltopCommand;
impl CommandHandler for BaltopCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let page_raw = get_arg_str(&args, "page");
        let page = page_raw.parse::<usize>().unwrap_or(1).max(1);

        let (entries, total_pages) = with_state(|s| {
            let mut list: Vec<(String, f64)> = s
                .economy
                .accounts
                .values()
                .map(|a| (a.name.clone(), a.balance))
                .collect();
            list.sort_by(|a, b| b.1.total_cmp(&a.1));
            let per_page = 10usize;
            let total_pages = list.len().div_ceil(per_page).max(1);
            let clamped = page.min(total_pages);
            let start = (clamped - 1) * per_page;
            let slice = list.into_iter().skip(start).take(per_page).enumerate().map(|(i, (n, b))| (start + i + 1, n, b)).collect::<Vec<_>>();
            (slice, (clamped, total_pages))
        });

        sender.send_message(prefixed_message(&format!(
            "&d&lBẢNG XẾP HẠNG ĐẠI GIA &7(Trang {}/{})",
            total_pages.0, total_pages.1
        )));
        if entries.is_empty() {
            sender.send_message(legacy("&7Chưa có dữ liệu tài khoản nào."));
        } else {
            for (rank, name, bal) in entries {
                sender.send_message(legacy(&format!(
                    "&5#{rank} &f{name} &7- &a${}",
                    format_money(bal)
                )));
            }
        }
        Ok(1)
    }
}

struct BountyPlaceCommand;
impl CommandHandler for BountyPlaceCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể treo thưởng!"));
            return Ok(0);
        };
        let target_name = get_arg_str(&args, "player");
        let amount_raw = get_arg_str(&args, "amount");
        let Some(amount) = parse_money(&amount_raw) else {
            sender.send_error(prefixed_message("&cSố tiền truy nã không hợp lệ!"));
            return Ok(0);
        };

        let sender_uuid = player.get_id().to_string();
        let sender_name = player.get_name();
        let online_target = server.get_player_by_name(&target_name);

        let res = with_state(|s| {
            let target_uuid = if let Some(p) = &online_target {
                let uid = p.get_id().to_string();
                s.ensure_account(&uid, &p.get_name());
                uid
            } else if let Some(uid) = s.resolve_uuid(&target_name) {
                uid
            } else {
                return Err(format!("&cKhông tìm thấy người chơi &e{target_name}&c!"));
            };

            let bal = s.ensure_account(&sender_uuid, &sender_name).balance;
            if bal < amount {
                return Err(format!("&cBạn không đủ tiền! Hiện có: &a${}", format_money(bal)));
            }

            if let Some(acc) = s.economy.accounts.get_mut(&sender_uuid) {
                acc.balance -= amount;
            }
            let (t_name, new_bounty) = if let Some(acc) = s.economy.accounts.get_mut(&target_uuid) {
                acc.bounty += amount;
                (acc.name.clone(), acc.bounty)
            } else {
                (target_name.clone(), amount)
            };
            s.save_economy();
            Ok((t_name, new_bounty))
        });

        match res {
            Ok((t_name, total_bounty)) => {
                server
                    .broadcast_message(
                        prefixed_message(&format!(
                            "&d{sender_name} &fđã treo thưởng &c${} &flên đầu &e{t_name}&f! (Tổng truy nã: &c${}&f)",
                            format_money(amount),
                            format_money(total_bounty)
                        )),
                        prefixed_message(""),
                    )
                    .await;
                Ok(1)
            }
            Err(e) => {
                sender.send_error(prefixed_message(&e));
                Ok(0)
            }
        }
    }
}

struct BountiesCommand;
impl CommandHandler for BountiesCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let page = get_arg_str(&args, "page").parse::<usize>().unwrap_or(1).max(1);
        let (list, cur, total) = with_state(|s| {
            let mut items: Vec<(String, f64)> = s
                .economy
                .accounts
                .values()
                .filter(|a| a.bounty > 0.0)
                .map(|a| (a.name.clone(), a.bounty))
                .collect();
            items.sort_by(|a, b| b.1.total_cmp(&a.1));
            let per_page = 10usize;
            let total_pages = items.len().div_ceil(per_page).max(1);
            let cur = page.min(total_pages);
            let slice = items
                .into_iter()
                .skip((cur - 1) * per_page)
                .take(per_page)
                .collect::<Vec<_>>();
            (slice, cur, total_pages)
        });

        sender.send_message(prefixed_message(&format!(
            "&c&lDANH SÁCH TRUY NÃ &7(Trang {cur}/{total})"
        )));
        if list.is_empty() {
            sender.send_message(legacy("&7Hiện chưa có ai bị treo thưởng truy nã."));
        } else {
            for (idx, (name, bounty)) in list.into_iter().enumerate() {
                sender.send_message(legacy(&format!(
                    "&c#{} &f{name} &7- &e${}",
                    (cur - 1) * 10 + idx + 1,
                    format_money(bounty)
                )));
            }
        }
        Ok(1)
    }
}

struct WithdrawCommand;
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
        note.set_lore(&[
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
        note.set_custom_data(BANKNOTE_NS, BANKNOTE_KEY, &nbt).await;

        player.get_inventory().give_item(note, true).await;
        player.send_system_message(
            prefixed_message(&format!("&aĐã rút thành công tờ séc trị giá &e${money_str}&a!")),
            false,
        );
        Ok(1)
    }
}

struct EcoAdminCommand {
    action: EcoAction,
}

#[derive(Clone, Copy)]
enum EcoAction {
    Give,
    Take,
    Set,
    Reset,
}

impl CommandHandler for EcoAdminCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let allowed = if is_op(&sender) {
            true
        } else {
            sender.has_permission("haruu.admin.eco".to_string()).await
        };
        if !allowed {
            sender.send_error(prefixed_message("&cBạn không có quyền sử dụng /eco!"));
            return Ok(0);
        }

        let target_name = get_arg_str(&args, "player");
        let amount = if matches!(self.action, EcoAction::Reset) {
            0.0
        } else {
            let raw = get_arg_str(&args, "amount");
            match parse_money(&raw) {
                Some(v) => v,
                None => {
                    sender.send_error(prefixed_message("&cSố tiền không hợp lệ!"));
                    return Ok(0);
                }
            }
        };

        let online_target = server.get_player_by_name(&target_name);
        let res = with_state(|s| {
            let uuid = if let Some(p) = &online_target {
                let uid = p.get_id().to_string();
                s.ensure_account(&uid, &p.get_name());
                uid
            } else if let Some(uid) = s.resolve_uuid(&target_name) {
                uid
            } else {
                return Err(format!("&cKhông tìm thấy người chơi &e{target_name}&c!"));
            };

            let start_bal = s.config.starting_balance;
            let acc = s.economy.accounts.get_mut(&uuid).expect("account exists");
            match self.action {
                EcoAction::Give => acc.balance += amount,
                EcoAction::Take => acc.balance = (acc.balance - amount).max(0.0),
                EcoAction::Set => acc.balance = amount,
                EcoAction::Reset => acc.balance = start_bal,
            }
            let out = (acc.name.clone(), acc.balance);
            s.save_economy();
            Ok(out)
        });

        match res {
            Ok((name, new_bal)) => {
                sender.send_message(prefixed_message(&format!(
                    "&aĐã cập nhật số dư của &d{name} &athành &e${}&a.",
                    format_money(new_bal)
                )));
                Ok(1)
            }
            Err(e) => {
                sender.send_error(prefixed_message(&e));
                Ok(0)
            }
        }
    }
}

// -----------------------------------------------------------------------------
// Events: Join account init, Banknote redeem, Kill/Death/Bounty tracking
// -----------------------------------------------------------------------------

pub fn register_events(context: &pumpkin_plugin_api::Context) {
    context.register_event_handler::<PlayerJoinEvent, _>(JoinAccountHandler, EventPriority::Normal, false);
    context.register_event_handler::<PlayerInteractEvent, _>(BanknoteRedeemHandler, EventPriority::Normal, true);
    context.register_event_handler::<EntityDamageByEntityEvent, _>(PvpDamageTracker, EventPriority::Normal, false);
    context.register_event_handler::<PlayerDeathEvent, _>(DeathBountyHandler, EventPriority::Normal, false);
}

struct JoinAccountHandler;
impl EventHandler<PlayerJoinEvent> for JoinAccountHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        let Ok(ev) = event.get() else { return };
        let uuid = ev.player.get_id().to_string();
        let name = ev.player.get_name();
        with_state(|s| {
            s.ensure_account(&uuid, &name);
            s.save_economy();
        });
    }
}

struct BanknoteRedeemHandler;
impl EventHandler<PlayerInteractEvent> for BanknoteRedeemHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerInteractEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled
            || !matches!(
                ev.action,
                InteractAction::RightClickAir | InteractAction::RightClickBlock
            )
        {
            return;
        }
        let hand = ev.hand;
        let Some(item) = ev.player.get_item_in_hand(hand) else {
            return;
        };
        let key = normalize_key(&item.get_registry_key().await);
        if key != "minecraft:paper" {
            return;
        }
        let Some(nbt) = item.get_custom_data(BANKNOTE_NS, BANKNOTE_KEY).await else {
            return;
        };
        let Some(amount) = extract_banknote_amount(&nbt) else {
            return;
        };
        if !amount.is_finite() || amount <= 0.0 {
            return;
        }

        ev.cancelled = true;
        let _ = event.set(ev);

        // Consume 1 banknote
        let count = item.get_count().await;
        if count <= 1 {
            ev_player_set_hand_empty(&event, hand).await;
        } else {
            item.set_count(count - 1).await;
            if let Ok(ev2) = event.get() {
                ev2.player.set_item_in_hand(hand, Some(item)).await;
            }
        }

        if let Ok(ev2) = event.get() {
            let uuid = ev2.player.get_id().to_string();
            let name = ev2.player.get_name();
            let new_bal = with_state(|s| {
                let acc = s.ensure_account(&uuid, &name);
                acc.balance += amount;
                let b = acc.balance;
                s.save_economy();
                b
            });
            ev2.player.send_system_message(
                prefixed_message(&format!(
                    "&aĐã nạp &e${} &atừ tờ séc! Số dư mới: &e${}",
                    format_money(amount),
                    format_money(new_bal)
                )),
                false,
            );
        }
    }
}

async fn ev_player_set_hand_empty(event: &EventRef<'_, PlayerInteractEvent>, hand: Hand) {
    if let Ok(ev) = event.get() {
        ev.player.set_item_in_hand(hand, None).await;
    }
}

fn extract_banknote_amount(tree: &NbtTree) -> Option<f64> {
    let root = tree.tags.get(tree.root as usize)?;
    if let NbtTag::Compound(entries) = root {
        for e in entries {
            if e.key == "amount"
                && let Some(NbtTag::Double(val)) = tree.tags.get(e.value as usize)
            {
                return Some(*val);
            }
        }
    }
    None
}

struct PvpDamageTracker;
impl EventHandler<EntityDamageByEntityEvent> for PvpDamageTracker {
    async fn handle(&self, server: Server, event: EventRef<'_, EntityDamageByEntityEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled || ev.damage <= 0.0 {
            return;
        }
        let Some(victim_ent) = ev.target_world.get_entity_by_id(ev.entity_id) else {
            return;
        };
        let victim_uuid = victim_ent.get_uuid().to_string();
        let Some(victim_player) = server.get_player_by_uuid(victim_ent.get_uuid()) else {
            return;
        };

        let attacker: Option<Player> = if let Some(shooter) = ev.shooter_uuid {
            server.get_player_by_uuid(shooter)
        } else if let Some(damager_ent) = ev.target_world.get_entity_by_id(ev.damager_id) {
            server.get_player_by_uuid(damager_ent.get_uuid())
        } else {
            None
        };

        let Some(attacker_player) = attacker else {
            return;
        };
        let attacker_uuid = attacker_player.get_id().to_string();
        if attacker_uuid == victim_uuid {
            return;
        }

        let attacker_name = attacker_player.get_name();
        let victim_name = victim_player.get_name();
        let now = now_secs();

        let (newly_v, newly_a, tag_secs) = with_state(|s| {
            let tag_secs = s.config.combat_tag_seconds;
            let exp = now + tag_secs;
            let v_was = s.is_combat_tagged(&victim_uuid).is_some();
            let a_was = s.is_combat_tagged(&attacker_uuid).is_some();

            s.combat_tags.insert(
                victim_uuid.clone(),
                crate::state::CombatTag {
                    expires_at: exp,
                    last_attacker_uuid: Some(attacker_uuid.clone()),
                },
            );
            s.combat_tags.insert(
                attacker_uuid.clone(),
                crate::state::CombatTag {
                    expires_at: exp,
                    last_attacker_uuid: Some(victim_uuid.clone()),
                },
            );
            (!v_was, !a_was, tag_secs)
        });

        if newly_v {
            victim_player.send_system_message(
                prefixed_message(&format!(
                    "&cBạn đang trong giao tranh với &e{attacker_name} &c({tag_secs}s)! Đừng thoát game!"
                )),
                true,
            );
        }
        if newly_a {
            attacker_player.send_system_message(
                prefixed_message(&format!(
                    "&cBạn đang trong giao tranh với &e{victim_name} &c({tag_secs}s)!"
                )),
                true,
            );
        }
    }
}

struct DeathBountyHandler;
impl EventHandler<PlayerDeathEvent> for DeathBountyHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerDeathEvent>) {
        let Ok(ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        let victim_uuid = ev.player.get_id().to_string();
        let victim_name = ev.player.get_name();
        let now = now_secs();

        let bounty_payout = with_state(|s| {
            s.ensure_account(&victim_uuid, &victim_name).deaths += 1;
            let killer_uuid = s.combat_tags.remove(&victim_uuid).and_then(|tag| {
                if tag.expires_at >= now {
                    tag.last_attacker_uuid
                } else {
                    None
                }
            });

            if let Some(k_uuid) = killer_uuid {
                let bounty = {
                    let v_acc = s.economy.accounts.get_mut(&victim_uuid)?;
                    let b = v_acc.bounty;
                    v_acc.bounty = 0.0;
                    b
                };
                if let Some(k_acc) = s.economy.accounts.get_mut(&k_uuid) {
                    k_acc.kills += 1;
                    k_acc.balance += bounty;
                    let k_name = k_acc.name.clone();
                    s.save_economy();
                    return Some((k_uuid, k_name, bounty));
                }
            }
            s.save_economy();
            None
        });

        if let Some((_, killer_name, bounty)) = bounty_payout
            && bounty > 0.0
        {
            server
                .broadcast_message(
                    prefixed_message(&format!(
                        "&d{killer_name} &fđã hạ gục &e{victim_name} &fvà nhận trọn tiền truy nã &a${}&f!",
                        format_money(bounty)
                    )),
                    prefixed_message(""),
                )
                .await;
        }
    }
}

pub fn register_commands(context: &pumpkin_plugin_api::Context) -> impl std::future::Future<Output = ()> + '_ {
    async move {
        let bal = Command::new(
            &["bal".to_string(), "balance".to_string()],
            "Xem số dư tài khoản",
        )
        .then(
            CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                .execute(BalanceOtherCommand),
        )
        .execute(BalanceSelfCommand);
        context.register_command(bal, "haruu.economy.balance".to_string()).await;

        let pay = Command::new(&["pay".to_string()], "Chuyển tiền cho người chơi khác").then(
            CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord)).then(
                CommandNode::argument("amount", &ArgumentType::String(StringType::SingleWord))
                    .execute(PayCommand),
            ),
        );
        context.register_command(pay, "haruu.economy.pay".to_string()).await;

        let baltop = Command::new(&["baltop".to_string()], "Bảng xếp hạng đại gia")
            .then(
                CommandNode::argument("page", &ArgumentType::String(StringType::SingleWord))
                    .execute(BaltopCommand),
            )
            .execute(BaltopCommand);
        context.register_command(baltop, "haruu.economy.baltop".to_string()).await;

        let bounty = Command::new(&["bounty".to_string()], "Treo thưởng truy nã người chơi").then(
            CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord)).then(
                CommandNode::argument("amount", &ArgumentType::String(StringType::SingleWord))
                    .execute(BountyPlaceCommand),
            ),
        );
        context.register_command(bounty, "haruu.economy.bounty".to_string()).await;

        let bounties = Command::new(&["bounties".to_string()], "Xem danh sách truy nã")
            .then(
                CommandNode::argument("page", &ArgumentType::String(StringType::SingleWord))
                    .execute(BountiesCommand),
            )
            .execute(BountiesCommand);
        context.register_command(bounties, "haruu.economy.bounties".to_string()).await;

        let withdraw = Command::new(&["withdraw".to_string()], "Rút tiền thành tờ séc").then(
            CommandNode::argument("amount", &ArgumentType::String(StringType::SingleWord))
                .execute(WithdrawCommand),
        );
        context.register_command(withdraw, "haruu.economy.withdraw".to_string()).await;

        let eco = Command::new(&["eco".to_string()], "Quản trị kinh tế (Admin)")
            .then(
                CommandNode::literal("give").then(
                    CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                        .then(
                            CommandNode::argument("amount", &ArgumentType::String(StringType::SingleWord))
                                .execute(EcoAdminCommand { action: EcoAction::Give }),
                        ),
                ),
            )
            .then(
                CommandNode::literal("take").then(
                    CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                        .then(
                            CommandNode::argument("amount", &ArgumentType::String(StringType::SingleWord))
                                .execute(EcoAdminCommand { action: EcoAction::Take }),
                        ),
                ),
            )
            .then(
                CommandNode::literal("set").then(
                    CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                        .then(
                            CommandNode::argument("amount", &ArgumentType::String(StringType::SingleWord))
                                .execute(EcoAdminCommand { action: EcoAction::Set }),
                        ),
                ),
            )
            .then(
                CommandNode::literal("reset").then(
                    CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                        .execute(EcoAdminCommand { action: EcoAction::Reset }),
                ),
            );
        context.register_command(eco, "haruu.admin.eco".to_string()).await;
    }
}
