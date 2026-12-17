use super::*;

pub(super) fn lock_player(player: &Player) {
    player.set_movement_locked(true);
    player.set_invulnerable(true);
}

pub(super) fn unlock_player(player: &Player) {
    player.set_movement_locked(false);
    player.set_invulnerable(false);
}

const LOGIN_WORLD_NAME: &str = "haruu_login";
const LOGIN_SPAWN_X: i32 = 8;
const LOGIN_SPAWN_Y: i32 = 64;
const LOGIN_SPAWN_Z: i32 = 8;

static LOGIN_GENERATOR_ID: OnceLock<u32> = OnceLock::new();

struct LoginWorldGenerator;
impl ChunkGenerator for LoginWorldGenerator {
    async fn generate_surface(&self, chunk: ChunkBuffer) {
        if chunk.x() != 0 || chunk.z() != 0 {
            return;
        }
        let stone = pumpkin_plugin_api::Block::from_name("minecraft:stone")
            .map_or(1, |block| block.default_state_id);
        for x in 0..16 {
            for z in 0..16 {
                chunk.set_block(x, LOGIN_SPAWN_Y - 1, z, stone);
            }
        }
    }
}

fn login_generator_id() -> u32 {
    *LOGIN_GENERATOR_ID.get_or_init(|| register_chunk_generator(LoginWorldGenerator))
}

async fn ensure_login_world(server: &Server) -> World {
    let world = server
        .create_world(LOGIN_WORLD_NAME.to_string(), Dimension::Overworld)
        .await;
    world.set_chunk_generator(login_generator_id());
    world.set_spawn_location(WorldSpawnLocation {
        pos: BlockPos {
            x: LOGIN_SPAWN_X,
            y: LOGIN_SPAWN_Y,
            z: LOGIN_SPAWN_Z,
        },
        yaw: 0.0,
        pitch: 0.0,
    });
    world
}

pub(super) async fn enter_login_world(player: &Player, server: &Server) {
    lock_player(player);
    let world = ensure_login_world(server).await;
    player
        .teleport(
            (
                f64::from(LOGIN_SPAWN_X) + 0.5,
                f64::from(LOGIN_SPAWN_Y) + 0.2,
                f64::from(LOGIN_SPAWN_Z) + 0.5,
            ),
            Some(0.0),
            Some(0.0),
            world,
        )
        .await;
}

pub(super) async fn release_from_login_world(player: &Player, server: &Server) {
    unlock_player(player);
    if player.get_world().get_name() != LOGIN_WORLD_NAME {
        return;
    }

    let spawn_cfg = with_state(|s| s.config.spawn.clone());
    let (target_world, pos, yaw, pitch) = if let Some(sp) = spawn_cfg {
        if let Some(world) = server.get_world_by_name(&sp.world) {
            (world, (sp.x, sp.y, sp.z), sp.yaw, sp.pitch)
        } else {
            let world = server
                .get_world_by_name("minecraft:overworld")
                .unwrap_or_else(|| player.get_world());
            let loc = world.get_spawn_location();
            (
                world,
                (
                    f64::from(loc.pos.x) + 0.5,
                    f64::from(loc.pos.y) + 0.2,
                    f64::from(loc.pos.z) + 0.5,
                ),
                loc.yaw,
                loc.pitch,
            )
        }
    } else {
        let world = server
            .get_world_by_name("minecraft:overworld")
            .unwrap_or_else(|| player.get_world());
        let loc = world.get_spawn_location();
        (
            world,
            (
                f64::from(loc.pos.x) + 0.5,
                f64::from(loc.pos.y) + 0.2,
                f64::from(loc.pos.z) + 0.5,
            ),
            loc.yaw,
            loc.pitch,
        )
    };

    player.teleport(pos, Some(yaw), Some(pitch), target_world).await;
}

pub(crate) async fn kick_auth(player: &Player, reason: &str) {
    crate::auth_gui::kick_player(player, reason).await;
}
