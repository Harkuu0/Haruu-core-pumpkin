pub use crate::perf::text::format_money;

use pumpkin_plugin_api::{
    EventPriority, ItemStack, ItemStackExt, Player, Server,
    command::{Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType},
    commands::CommandHandler,
    common::{Hand, NbtEntry, NbtTag, NbtTree},
    events_wit::InteractAction,
    events::{
        EntityDamageByEntityEvent, EventHandler, EventRef, PlayerDeathEvent,
        PlayerInteractEvent, PlayerJoinEvent,
    },
};

use crate::{
    color::{legacy, prefixed_message},
    restrictions::is_op,
    state::{matches_key, now_secs, with_state},
};

const BANKNOTE_NS: &str = "haruu";
const BANKNOTE_KEY: &str = "banknote";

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


mod commands;
mod events;

pub use commands::register_commands;
pub use events::register_events;
