use std::{
    sync::{
        OnceLock,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use pumpkin_plugin_api::{
    ChunkBuffer, Dimension, EventPriority, Player, Server, World,
    command::{Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType},
    commands::CommandHandler,
    common::BlockPos,
    events::{
        EventHandler, EventRef, PlayerChatEvent, PlayerCommandPreprocessEvent, PlayerInteractEvent,
        PlayerJoinEvent, PlayerLeaveEvent,
    },
    host::world::WorldSpawnLocation,
    worldgen::{ChunkGenerator, register_chunk_generator},
};

use crate::{
    color::prefixed_message,
    restrictions::is_op,
    settings::AuthMode,
    state::{AuthRecord, AuthSession, AuthStage, HaruuState, with_state},
};

const MODE_PREMIUM: &str = "premium";
const MODE_OFFLINE: &str = "offline";

static SALT_SEQ: AtomicU64 = AtomicU64::new(1);
static PENDING_AUTH: AtomicUsize = AtomicUsize::new(0);

fn refresh_pending_auth(s: &HaruuState) {
    let pending = s
        .auth_sessions
        .values()
        .filter(|session| session.stage != AuthStage::Authenticated)
        .count();
    PENDING_AUTH.store(pending, Ordering::Relaxed);
}

fn set_session(s: &mut HaruuState, uuid: String, session: AuthSession) {
    s.auth_sessions.insert(uuid, session);
    refresh_pending_auth(s);
}

fn remove_session(s: &mut HaruuState, uuid: &str) {
    s.auth_sessions.remove(uuid);
    refresh_pending_auth(s);
}

fn get_arg_str(args: &ConsumedArgs, key: &str) -> String {
    match args.get_value(key) {
        Arg::Simple(s) | Arg::Msg(s) => s,
        _ => String::new(),
    }
}

fn session_stage(s: &HaruuState, uuid: &str) -> AuthStage {
    s.auth_sessions
        .get(uuid)
        .map_or(AuthStage::Authenticated, |session| session.stage)
}

fn is_pending_in_state(s: &HaruuState, uuid: &str) -> bool {
    s.auth_sessions
        .get(uuid)
        .is_some_and(|session| session.stage != AuthStage::Authenticated)
}

#[must_use]
pub fn current_auth_mode() -> AuthMode {
    with_state(|s| s.settings.auth.mode)
}

#[must_use]
pub fn is_pending_uuid(uuid: &str) -> bool {
    if PENDING_AUTH.load(Ordering::Relaxed) == 0 {
        return false;
    }
    with_state(|s| {
        s.settings.auth.mode != AuthMode::Off && is_pending_in_state(s, uuid)
    })
}

pub async fn apply_mode_reload(server: &Server) {
    if current_auth_mode() != AuthMode::Off {
        return;
    }
    for player in server.get_all_players() {
        let uuid = player.get_id().to_string();
        let was_pending = with_state(|s| {
            let pending = is_pending_in_state(s, &uuid);
            if pending {
                remove_session(s, &uuid);
            }
            pending
        });
        if was_pending {
            world::release_from_login_world(&player, server).await;
        }
    }
}

mod commands;
mod crypto;
mod events;
mod gui_bridge;
mod prompts;
mod world;

pub use commands::{ResetPasswordCommand, register_commands};
pub(crate) use gui_bridge::{complete_gui_login, complete_gui_register};
pub use events::register_events;
pub(crate) use world::kick_auth;
