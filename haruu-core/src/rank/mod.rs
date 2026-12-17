use pumpkin_plugin_api::{
    Server,
    command::{Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType},
    commands::CommandHandler,
};

use crate::{
    color::prefixed_message,
    restrictions::is_op,
    state::{RankData, with_state},
};

fn get_arg_str(args: &ConsumedArgs, key: &str) -> String {
    match args.get_value(key) {
        Arg::Simple(s) | Arg::Msg(s) => s,
        _ => String::new(),
    }
}

async fn can_admin(sender: &CommandSender) -> bool {
    is_op(sender)
        || sender
            .has_permission("Haruu-Core:haruu.rank.admin".to_string())
            .await
}

fn resolve_target_uuid(server: &Server, name: &str) -> Option<String> {
    if let Some(player) = server.get_player_by_name(name) {
        return Some(player.get_id().to_string());
    }
    with_state(|s| s.resolve_uuid(name))
}

fn valid_rank_id(id: &str) -> bool {
    let len = id.chars().count();
    (1..=16).contains(&len)
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn show_rank(sender: &CommandSender, uuid: &str, name: &str) {
    let (ids, default_id, ranks) = with_state(|s| {
        (
            s.ranks.player_ranks.get(uuid).cloned().unwrap_or_default(),
            s.ranks.default_rank.clone(),
            s.ranks.ranks.clone(),
        )
    });
    let effective = if ids.is_empty() {
        default_id
    } else {
        ids.iter()
            .filter_map(|id| ranks.get(id))
            .max_by_key(|rank| rank.priority)
            .map_or(default_id, |rank| rank.id.clone())
    };
    let prefix = with_state(|s| s.ranks.prefix_for(uuid));
    let mut lines = vec![format!(
        "&d&l✦ RANK &8| &f{name} &8— &fRank chính: {}&f",
        ranks
            .get(&effective)
            .map_or_else(|| "&7Không có".to_string(), |r| r.prefix.clone())
    )];
    if ids.is_empty() {
        lines.push(format!("&7Các rank: &f{effective} &8(mặc định)"));
    } else {
        lines.push(format!("&7Các rank: &f{}", ids.join(", ")));
    }
    lines.push(format!("&7Hiển thị: {prefix}&f{name}"));
    for line in lines {
        sender.send_message(prefixed_message(&line));
    }
}


mod commands;

pub use commands::register_commands;
