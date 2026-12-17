use super::*;

struct RankInfoCommand;
impl CommandHandler for RankInfoCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message(
                "&cChỉ người chơi mới dùng được lệnh này! Dùng &f/rank list&c để xem danh sách rank.",
            ));
            return Ok(0);
        };
        let uuid = player.get_id().to_string();
        let name = player.get_name();
        show_rank(&sender, &uuid, &name);
        Ok(1)
    }
}

struct RankListCommand;
impl CommandHandler for RankListCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let mut ranks: Vec<RankData> = with_state(|s| s.ranks.ranks.values().cloned().collect());
        ranks.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.id.cmp(&b.id)));
        sender.send_message(prefixed_message("&d&l✦ DANH SÁCH RANK ✦"));
        for rank in ranks {
            sender.send_message(prefixed_message(&format!(
                "&8• &f{}&8(&d{}&8) &7ưu tiên &f{}",
                rank.prefix,
                rank.id,
                rank.priority
            )));
        }
        Ok(1)
    }
}

struct RankSetCommand;
impl CommandHandler for RankSetCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        if !can_admin(&sender).await {
            sender.send_error(prefixed_message("&cBạn không có quyền quản lý rank!"));
            return Ok(0);
        }
        let target_name = get_arg_str(&args, "player");
        let rank_id = get_arg_str(&args, "rank").to_lowercase();
        let Some(uuid) = resolve_target_uuid(&server, &target_name) else {
            sender.send_error(prefixed_message("&cKhông tìm thấy người chơi đó!"));
            return Ok(0);
        };
        let result = with_state(|s| {
            if !s.ranks.ranks.contains_key(&rank_id) {
                return Err(format!("Rank &f{rank_id} &ckhông tồn tại!"));
            }
            s.ranks
                .player_ranks
                .insert(uuid.clone(), vec![rank_id.clone()]);
            s.save_ranks();
            Ok(())
        });
        match result {
            Ok(()) => {
                sender.send_message(prefixed_message(&format!(
                    "&aĐã đặt rank của &e{target_name} &athành &d{rank_id}&a."
                )));
                Ok(1)
            }
            Err(msg) => {
                sender.send_error(prefixed_message(&format!("&c{msg}")));
                Ok(0)
            }
        }
    }
}

struct RankAddCommand;
impl CommandHandler for RankAddCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        if !can_admin(&sender).await {
            sender.send_error(prefixed_message("&cBạn không có quyền quản lý rank!"));
            return Ok(0);
        }
        let target_name = get_arg_str(&args, "player");
        let rank_id = get_arg_str(&args, "rank").to_lowercase();
        let Some(uuid) = resolve_target_uuid(&server, &target_name) else {
            sender.send_error(prefixed_message("&cKhông tìm thấy người chơi đó!"));
            return Ok(0);
        };
        let result = with_state(|s| {
            if !s.ranks.ranks.contains_key(&rank_id) {
                return Err(format!("Rank &f{rank_id} &ckhông tồn tại!"));
            }
            let ids = s.ranks.player_ranks.entry(uuid.clone()).or_default();
            if !ids.contains(&rank_id) {
                ids.push(rank_id.clone());
            }
            s.save_ranks();
            Ok(())
        });
        match result {
            Ok(()) => {
                sender.send_message(prefixed_message(&format!(
                    "&aĐã thêm rank &d{rank_id} &acho &e{target_name}&a."
                )));
                Ok(1)
            }
            Err(msg) => {
                sender.send_error(prefixed_message(&format!("&c{msg}")));
                Ok(0)
            }
        }
    }
}

struct RankRemoveCommand;
impl CommandHandler for RankRemoveCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        if !can_admin(&sender).await {
            sender.send_error(prefixed_message("&cBạn không có quyền quản lý rank!"));
            return Ok(0);
        }
        let target_name = get_arg_str(&args, "player");
        let rank_id = get_arg_str(&args, "rank").to_lowercase();
        let Some(uuid) = resolve_target_uuid(&server, &target_name) else {
            sender.send_error(prefixed_message("&cKhông tìm thấy người chơi đó!"));
            return Ok(0);
        };
        let result = with_state(|s| {
            if !s.ranks.ranks.contains_key(&rank_id) {
                return Err(format!("Rank &f{rank_id} &ckhông tồn tại!"));
            }
            let Some(ids) = s.ranks.player_ranks.get_mut(&uuid) else {
                return Err("Người chơi không có rank này!".to_string());
            };
            let before = ids.len();
            ids.retain(|id| id != &rank_id);
            if ids.len() == before {
                return Err("Người chơi không có rank này!".to_string());
            }
            if ids.is_empty() {
                s.ranks.player_ranks.remove(&uuid);
            }
            s.save_ranks();
            Ok(())
        });
        match result {
            Ok(()) => {
                sender.send_message(prefixed_message(&format!(
                    "&aĐã xóa rank &d{rank_id} &akhỏi &e{target_name}&a."
                )));
                Ok(1)
            }
            Err(msg) => {
                sender.send_error(prefixed_message(&format!("&c{msg}")));
                Ok(0)
            }
        }
    }
}

struct RankCreateCommand;
impl CommandHandler for RankCreateCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        if !can_admin(&sender).await {
            sender.send_error(prefixed_message("&cBạn không có quyền quản lý rank!"));
            return Ok(0);
        }
        let rank_id = get_arg_str(&args, "rank").to_lowercase();
        let priority_raw = get_arg_str(&args, "priority");
        let prefix = get_arg_str(&args, "prefix");
        if !valid_rank_id(&rank_id) {
            sender.send_error(prefixed_message(
                "&cID rank phải dài 1-16 ký tự, chỉ gồm chữ, số và dấu _!",
            ));
            return Ok(0);
        }
        let Ok(priority) = priority_raw.parse::<i32>() else {
            sender.send_error(prefixed_message("&cƯu tiên phải là một số nguyên!"));
            return Ok(0);
        };
        if prefix.trim().is_empty() {
            sender.send_error(prefixed_message("&cPrefix không được để trống!"));
            return Ok(0);
        }
        let result = with_state(|s| {
            if s.ranks.ranks.contains_key(&rank_id) {
                return Err(format!("Rank &f{rank_id} &cđã tồn tại!"));
            }
            s.ranks.ranks.insert(
                rank_id.clone(),
                RankData {
                    id: rank_id.clone(),
                    prefix: prefix.clone(),
                    priority,
                },
            );
            s.save_ranks();
            Ok(())
        });
        match result {
            Ok(()) => {
                sender.send_message(prefixed_message(&format!(
                    "&aĐã tạo rank &d{rank_id} &avới prefix {prefix}&a (ưu tiên {priority})."
                )));
                Ok(1)
            }
            Err(msg) => {
                sender.send_error(prefixed_message(&format!("&c{msg}")));
                Ok(0)
            }
        }
    }
}

struct RankPrefixCommand;
impl CommandHandler for RankPrefixCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        if !can_admin(&sender).await {
            sender.send_error(prefixed_message("&cBạn không có quyền quản lý rank!"));
            return Ok(0);
        }
        let rank_id = get_arg_str(&args, "rank").to_lowercase();
        let prefix = get_arg_str(&args, "prefix");
        if prefix.trim().is_empty() {
            sender.send_error(prefixed_message("&cPrefix không được để trống!"));
            return Ok(0);
        }
        let result = with_state(|s| {
            let Some(rank) = s.ranks.ranks.get_mut(&rank_id) else {
                return Err(format!("Rank &f{rank_id} &ckhông tồn tại!"));
            };
            rank.prefix = prefix.clone();
            s.save_ranks();
            Ok(())
        });
        match result {
            Ok(()) => {
                sender.send_message(prefixed_message(&format!(
                    "&aĐã đổi prefix rank &d{rank_id} &athành {prefix}&a."
                )));
                Ok(1)
            }
            Err(msg) => {
                sender.send_error(prefixed_message(&format!("&c{msg}")));
                Ok(0)
            }
        }
    }
}

pub fn register_commands(
    context: &pumpkin_plugin_api::Context,
) -> impl std::future::Future<Output = ()> + '_ {
    async move {
        let rank = Command::new(&["rank".to_string()], crate::i18n::translate("Xem và quản lý rank").as_str())
            .execute(RankInfoCommand)
            .then(CommandNode::literal("list").execute(RankListCommand))
            .then(
                CommandNode::literal("set").then(
                    CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                        .then(
                            CommandNode::argument(
                                "rank",
                                &ArgumentType::String(StringType::SingleWord),
                            )
                            .execute(RankSetCommand),
                        ),
                ),
            )
            .then(
                CommandNode::literal("add").then(
                    CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                        .then(
                            CommandNode::argument(
                                "rank",
                                &ArgumentType::String(StringType::SingleWord),
                            )
                            .execute(RankAddCommand),
                        ),
                ),
            )
            .then(
                CommandNode::literal("remove").then(
                    CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                        .then(
                            CommandNode::argument(
                                "rank",
                                &ArgumentType::String(StringType::SingleWord),
                            )
                            .execute(RankRemoveCommand),
                        ),
                ),
            )
            .then(
                CommandNode::literal("create").then(
                    CommandNode::argument("rank", &ArgumentType::String(StringType::SingleWord))
                        .then(
                            CommandNode::argument(
                                "priority",
                                &ArgumentType::String(StringType::SingleWord),
                            )
                            .then(
                                CommandNode::argument(
                                    "prefix",
                                    &ArgumentType::String(StringType::Greedy),
                                )
                                .execute(RankCreateCommand),
                            ),
                        ),
                ),
            )
            .then(
                CommandNode::literal("prefix").then(
                    CommandNode::argument("rank", &ArgumentType::String(StringType::SingleWord))
                        .then(
                            CommandNode::argument(
                                "prefix",
                                &ArgumentType::String(StringType::Greedy),
                            )
                            .execute(RankPrefixCommand),
                        ),
                ),
            );
        context
            .register_command(rank, "haruu.rank".to_string())
            .await;
    }
}
