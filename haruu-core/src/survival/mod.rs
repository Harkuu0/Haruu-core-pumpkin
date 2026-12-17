use std::{
    sync::{Mutex, atomic::{AtomicBool, Ordering}},
    time::{SystemTime, UNIX_EPOCH},
};

use pumpkin_plugin_api::{
    EventPriority, Player, Server,
    command::{Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType},
    commands::CommandHandler,
    common::{BlockPos, Position},
    events::{EventHandler, EventRef, PlayerLeaveEvent, PlayerMoveEvent},
    scheduler,
    host::sounds::{Sound, SoundCategory},
};

use crate::{
    color::{legacy, prefixed_message},
    state::{HomeLocation, MAX_HOMES, PendingTeleport, TpaRequest, now_secs, parse_uuid, with_state},
};

static WARMUP_ACTIVE: AtomicBool = AtomicBool::new(false);
static WARMUP_KEYS: Mutex<Vec<u128>> = Mutex::new(Vec::new());

fn player_key(player: &Player) -> u128 {
    let id = player.get_id();
    (u128::from(id.high) << 64) | u128::from(id.low)
}

fn register_warmup_key(key: u128) {
    let mut keys = WARMUP_KEYS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !keys.contains(&key) {
        keys.push(key);
    }
    WARMUP_ACTIVE.store(true, Ordering::Relaxed);
}

fn unregister_warmup_key(key: u128) {
    let mut keys = WARMUP_KEYS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    keys.retain(|k| *k != key);
    if keys.is_empty() {
        WARMUP_ACTIVE.store(false, Ordering::Relaxed);
    }
}

fn is_warming_up(key: u128) -> bool {
    if !WARMUP_ACTIVE.load(Ordering::Relaxed) {
        return false;
    }
    WARMUP_KEYS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .contains(&key)
}

fn get_arg_str(args: &ConsumedArgs, key: &str) -> String {
    match args.get_value(key) {
        Arg::Simple(s) | Arg::Msg(s) => s,
        _ => String::new(),
    }
}

fn clean_home_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        "home".to_string()
    } else {
        trimmed.to_lowercase()
    }
}
mod events;
mod homes;
mod spawn;
mod teleport;
mod tpa;

pub use teleport::start_teleport_warmup;

use homes::{DelHomeCommand, HomeCommand, HomesCommand, SetHomeCommand};
use spawn::{RtpCommand, SpawnCommand};
use tpa::{TpaCommand, TpAcceptCommand, TpDenyCommand};

// -----------------------------------------------------------------------------
// Registration
// -----------------------------------------------------------------------------

pub fn register_commands(context: &pumpkin_plugin_api::Context) -> impl std::future::Future<Output = ()> + '_ {
    async move {
        let sethome = Command::new(&["sethome".to_string()], crate::i18n::translate("Đặt vị trí nhà (tối đa 5)").as_str())
            .then(
                CommandNode::argument("name", &ArgumentType::String(StringType::SingleWord))
                    .execute(SetHomeCommand),
            )
            .execute(SetHomeCommand);
        context.register_command(sethome, "haruu.home.set".to_string()).await;

        let home = Command::new(&["home".to_string()], crate::i18n::translate("Dịch chuyển về nhà").as_str())
            .then(
                CommandNode::argument("name", &ArgumentType::String(StringType::SingleWord))
                    .execute(HomeCommand),
            )
            .execute(HomeCommand);
        context.register_command(home, "haruu.home.use".to_string()).await;

        let delhome = Command::new(&["delhome".to_string()], crate::i18n::translate("Xóa nhà đã đặt").as_str()).then(
            CommandNode::argument("name", &ArgumentType::String(StringType::SingleWord))
                .execute(DelHomeCommand),
        );
        context.register_command(delhome, "haruu.home.del".to_string()).await;

        let homes = Command::new(&["homes".to_string()], crate::i18n::translate("Xem danh sách nhà của bạn").as_str())
            .execute(HomesCommand);
        context.register_command(homes, "haruu.home.list".to_string()).await;

        let tpa = Command::new(&["tpa".to_string()], crate::i18n::translate("Gửi yêu cầu dịch chuyển tới người chơi").as_str()).then(
            CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                .execute(TpaCommand),
        );
        context.register_command(tpa, "haruu.tpa.request".to_string()).await;

        let tpaccept = Command::new(&["tpaccept".to_string()], crate::i18n::translate("Chấp nhận yêu cầu /tpa").as_str())
            .execute(TpAcceptCommand);
        context.register_command(tpaccept, "haruu.tpa.accept".to_string()).await;

        let tpdeny = Command::new(&["tpdeny".to_string()], crate::i18n::translate("Từ chối yêu cầu /tpa").as_str())
            .execute(TpDenyCommand);
        context.register_command(tpdeny, "haruu.tpa.deny".to_string()).await;

        let spawn = Command::new(&["spawn".to_string()], crate::i18n::translate("Dịch chuyển về khu vực Spawn").as_str())
            .execute(SpawnCommand);
        context.register_command(spawn, "haruu.spawn".to_string()).await;

        let rtp = Command::new(&["rtp".to_string()], crate::i18n::translate("Dịch chuyển ngẫu nhiên an toàn").as_str())
            .execute(RtpCommand);
        context.register_command(rtp, "haruu.rtp".to_string()).await;
    }
}

pub fn register_events(context: &pumpkin_plugin_api::Context) {
    context.register_event_handler::<PlayerMoveEvent, _>(
        events::WarmupMoveHandler,
        EventPriority::Lowest,
        false,
    );
    context.register_event_handler::<PlayerLeaveEvent, _>(
        events::CombatQuitHandler,
        EventPriority::Highest,
        false,
    );
}
