use pumpkin_plugin_api::{
    EventPriority, Server,
    command::{Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType},
    commands::CommandHandler,
    events::{EntityDamageByEntityEvent, EventHandler, EventRef},
};

use crate::{
    color::prefixed_message,
    state::{HaruuState, TeamData, now_secs, with_state},
};

const MAX_TEAM_MEMBERS: usize = 12;

fn get_arg_str(args: &ConsumedArgs, key: &str) -> String {
    match args.get_value(key) {
        Arg::Simple(s) | Arg::Msg(s) => s,
        _ => String::new(),
    }
}

fn valid_team_name(name: &str) -> bool {
    let len = name.chars().count();
    (3..=12).contains(&len)
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn notify_team(
    server: &Server,
    team: &TeamData,
    message: &str,
    exclude_uuid: Option<&str>,
) {
    for member_uuid in &team.members {
        if exclude_uuid == Some(member_uuid.as_str()) {
            continue;
        }
        if let Some(uuid) = crate::state::parse_uuid(member_uuid)
            && let Some(player) = server.get_player_by_uuid(uuid)
        {
            player.send_system_message(prefixed_message(message), false);
        }
    }
}

fn team_key_of(s: &HaruuState, uuid: &str) -> Option<String> {
    s.teams.player_team.get(uuid).cloned()
}

// -----------------------------------------------------------------------------
// Command handlers

mod commands;
mod events;

pub use commands::register_commands;
pub use events::register_events;
