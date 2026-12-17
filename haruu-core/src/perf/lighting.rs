use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

use pumpkin_plugin_api::{
    Player, Server,
    common::BlockPos,
    events::{EventHandler, EventRef, PlayerLeaveEvent},
    host::world::resolve_block_state,
    scheduler,
};

const HIGH_ALTITUDE_Y: f64 = 200.0;
const LIGHT_REFRESH_INTERVAL_TICKS: u64 = 20;

static BLOCK_STATE_IDS: OnceLock<Option<(u16, u16)>> = OnceLock::new();

#[derive(Clone, PartialEq, Eq)]
struct LightCacheEntry {
    world: String,
    x: i32,
    y: i32,
    z: i32,
}

static LIGHT_CACHE: OnceLock<Mutex<HashMap<String, LightCacheEntry>>> = OnceLock::new();

fn light_cache() -> &'static Mutex<HashMap<String, LightCacheEntry>> {
    LIGHT_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn block_state_ids() -> Option<(u16, u16)> {
    *BLOCK_STATE_IDS.get_or_init(|| {
        let air = resolve_block_state("minecraft:air", &[])?;
        let stone = resolve_block_state("minecraft:stone", &[])?;
        (air != stone).then_some((air, stone))
    })
}

pub fn register_events(context: &pumpkin_plugin_api::Context) {
    context.register_event_handler::<PlayerLeaveEvent, _>(
        LightingLeaveHandler,
        pumpkin_plugin_api::EventPriority::Lowest,
        false,
    );
}

struct LightingLeaveHandler;
impl EventHandler<PlayerLeaveEvent> for LightingLeaveHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(ev) = event.get() else { return };
        let uuid = ev.player.get_id().to_string();
        light_cache()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&uuid);
    }
}

pub fn start_lighting_task() {
    scheduler::schedule_repeating_task(
        LIGHT_REFRESH_INTERVAL_TICKS,
        LIGHT_REFRESH_INTERVAL_TICKS,
        |server| async move {
            refresh_high_altitude_lighting(&server).await;
        },
    );
}

async fn refresh_high_altitude_lighting(server: &Server) {
    let Some((air, stone)) = block_state_ids() else {
        return;
    };
    let players = server.get_all_players();
    let mut cache = light_cache()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for player in players {
        let uuid = player.get_id().to_string();
        let (x, y, z) = player.get_position();
        if y < HIGH_ALTITUDE_Y {
            cache.remove(&uuid);
            continue;
        }
        let bx = x.floor() as i32;
        let by = (y.floor() as i32).clamp(-63, 319);
        let bz = z.floor() as i32;
        let world = player.get_world().get_name();
        let entry = LightCacheEntry {
            world,
            x: bx,
            y: by,
            z: bz,
        };
        if cache.get(&uuid) == Some(&entry) {
            continue;
        }
        cache.insert(uuid, entry);
        refresh_block(&player, BlockPos { x: bx, y: by, z: bz }, air, stone);
        if by > -63 {
            refresh_block(&player, BlockPos { x: bx, y: by - 1, z: bz }, air, stone);
        }
    }
}

fn refresh_block(player: &Player, pos: BlockPos, air: u16, stone: u16) {
    let actual = player.get_world().get_block_state(pos).id;
    let fake = if actual == air { stone } else { air };
    player.send_block_change(pos, fake);
    player.reset_block_change(pos);
}
