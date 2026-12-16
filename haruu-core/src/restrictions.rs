use pumpkin_plugin_api::{
    DamageType, EntityType, EventPriority, Server,
    command::{Command, CommandError, CommandSender, ConsumedArgs},
    commands::CommandHandler,
    common::Hand,
    events::{
        BlockExplodeEvent, BlockPlaceEvent, EntityDamageByEntityEvent, EntityDamageEvent,
        EntityExplodeEvent, EntityPlaceEvent, EntitySpawnEvent, EventHandler, EventRef,
        InteractAction, PlayerChangeWorldEvent, PlayerInteractEvent, PlayerPortalEvent,
        PortalCreateEvent,
    },
    world::BlockPos,
};

use crate::{color::prefixed_message, state::{normalize_key, with_state}};

pub fn is_op(sender: &CommandSender) -> bool {
    sender.is_console() || sender.has_permission_level(pumpkin_plugin_api::command_wit::PermissionLevel::Two)
}

pub fn is_player_op(player: &pumpkin_plugin_api::Player) -> bool {
    use pumpkin_plugin_api::command_wit::PermissionLevel;
    matches!(
        player.get_permission_level(),
        PermissionLevel::Two | PermissionLevel::Three | PermissionLevel::Four
    )
}

/// `/lockend` - Toggle locking The End dimension
pub struct LockEndCommand;

impl CommandHandler for LockEndCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let allowed = if is_op(&sender) {
            true
        } else {
            sender.has_permission("haruu.admin.lockend".to_string()).await
        };
        if !allowed {
            sender.send_error(prefixed_message("&cBạn không có quyền sử dụng lệnh này!"));
            return Ok(0);
        }

        let locked = with_state(|s| {
            s.config.end_locked = !s.config.end_locked;
            s.save_config();
            s.config.end_locked
        });

        let status_msg = if locked {
            "&cChiều không gian &5The End &cđã bị &4KHÓA&c!"
        } else {
            "&aChiều không gian &5The End &ađã được &2MỞ KHÓA&a!"
        };
        server
            .broadcast_message(prefixed_message(status_msg), prefixed_message(""))
            .await;
        Ok(1)
    }
}

pub fn register_commands(context: &pumpkin_plugin_api::Context) -> impl std::future::Future<Output = ()> + '_ {
    async move {
        let lockend = Command::new(&["lockend".to_string()], "Bật/tắt khóa chiều không gian The End")
            .execute(LockEndCommand);
        context.register_command(lockend, "haruu.admin.lockend".to_string()).await;
    }
}

pub fn register_events(context: &pumpkin_plugin_api::Context) {
    context.register_event_handler::<PlayerInteractEvent, _>(InteractRestrictionHandler, EventPriority::High, true);
    context.register_event_handler::<BlockPlaceEvent, _>(BlockPlaceRestrictionHandler, EventPriority::High, true);
    context.register_event_handler::<EntityPlaceEvent, _>(EntityPlaceRestrictionHandler, EventPriority::High, true);
    context.register_event_handler::<EntitySpawnEvent, _>(EntitySpawnRestrictionHandler, EventPriority::High, true);
    context.register_event_handler::<EntityExplodeEvent, _>(EntityExplodeRestrictionHandler, EventPriority::High, true);
    context.register_event_handler::<BlockExplodeEvent, _>(BlockExplodeRestrictionHandler, EventPriority::High, true);
    context.register_event_handler::<EntityDamageEvent, _>(EntityDamageRestrictionHandler, EventPriority::High, true);
    context.register_event_handler::<EntityDamageByEntityEvent, _>(EntityDamageByEntityRestrictionHandler, EventPriority::High, true);
    context.register_event_handler::<PortalCreateEvent, _>(PortalCreateRestrictionHandler, EventPriority::High, true);
    context.register_event_handler::<PlayerPortalEvent, _>(PlayerPortalRestrictionHandler, EventPriority::High, true);
    context.register_event_handler::<PlayerChangeWorldEvent, _>(WorldChangeRestrictionHandler, EventPriority::High, true);
}

struct InteractRestrictionHandler;

impl EventHandler<PlayerInteractEvent> for InteractRestrictionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerInteractEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled || ev.action != InteractAction::RightClickBlock {
            return;
        }

        let block_key = normalize_key(&ev.block);
        let main_item = ev.player.get_item_in_hand(Hand::Right);
        let off_item = ev.player.get_item_in_hand(Hand::Left);

        let holding_crystal = matches_item_key(main_item.as_ref(), "minecraft:end_crystal").await
            || matches_item_key(off_item.as_ref(), "minecraft:end_crystal").await;

        if holding_crystal && (block_key == "minecraft:obsidian" || block_key == "minecraft:bedrock") {
            ev.cancelled = true;
            ev.player.send_system_message(
                prefixed_message("&cEnd Crystal đã bị cấm trên HaruuMC (Eco-Sword & Mace SMP)!"),
                true,
            );
            let _ = event.set(ev);
            return;
        }

        // Block charging or detonating Respawn Anchor
        if block_key == "minecraft:respawn_anchor" {
            ev.cancelled = true;
            ev.player.send_system_message(
                prefixed_message("&cRespawn Anchor đã bị vô hiệu hóa để chống CPvP!"),
                true,
            );
            let _ = event.set(ev);
            return;
        }

        // Lock The End: block inserting Ender Eye into End Portal Frame
        if block_key == "minecraft:end_portal_frame" {
            let end_locked = with_state(|s| s.config.end_locked);
            if end_locked {
                let holding_eye = matches_item_key(main_item.as_ref(), "minecraft:ender_eye").await
                    || matches_item_key(off_item.as_ref(), "minecraft:ender_eye").await;
                if holding_eye {
                    ev.cancelled = true;
                    ev.player.send_system_message(
                        prefixed_message("&cThe End hiện đang bị khóa bởi quản trị viên!"),
                        true,
                    );
                    let _ = event.set(ev);
                }
            }
        }
    }
}

struct BlockPlaceRestrictionHandler;

impl EventHandler<BlockPlaceEvent> for BlockPlaceRestrictionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockPlaceEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        let placed = normalize_key(&ev.block_placed);
        if placed == "minecraft:end_crystal" {
            ev.cancelled = true;
            ev.player.send_system_message(
                prefixed_message("&cEnd Crystal bị cấm tuyệt đối trên máy chủ!"),
                true,
            );
            let _ = event.set(ev);
        }
    }
}

struct EntityPlaceRestrictionHandler;

impl EventHandler<EntityPlaceEvent> for EntityPlaceRestrictionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, EntityPlaceEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        let et = normalize_key(&ev.entity_type);
        if et == "minecraft:end_crystal" {
            ev.cancelled = true;
            let _ = event.set(ev);
        }
    }
}

struct EntitySpawnRestrictionHandler;

impl EventHandler<EntitySpawnEvent> for EntitySpawnRestrictionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, EntitySpawnEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        let et = normalize_key(&ev.entity_type);
        if et == "minecraft:end_crystal" {
            ev.cancelled = true;
            let _ = event.set(ev);
        }
    }
}

struct EntityExplodeRestrictionHandler;

impl EventHandler<EntityExplodeEvent> for EntityExplodeRestrictionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, EntityExplodeEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        if let Some(entity) = ev.target_world.get_entity_by_id(ev.entity_id)
            && entity.get_type() == EntityType::EndCrystal
        {
            ev.cancelled = true;
            let _ = event.set(ev);
        }
    }
}

struct BlockExplodeRestrictionHandler;

impl EventHandler<BlockExplodeEvent> for BlockExplodeRestrictionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockExplodeEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        // Prevent Respawn Anchor explosions in non-Nether dimensions
        let dim = ev.target_world.get_dimension().to_lowercase();
        let pos: BlockPos = ev.block_pos;
        let block = ev.target_world.get_block(pos);
        if normalize_key(&block.name) == "minecraft:respawn_anchor" && !dim.contains("nether") {
            ev.cancelled = true;
            let _ = event.set(ev);
        }
    }
}

struct EntityDamageRestrictionHandler;

impl EventHandler<EntityDamageEvent> for EntityDamageRestrictionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, EntityDamageEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        // Force Respawn Anchor / bad respawn point explosion damage to 0.0
        if ev.damage_type == DamageType::BadRespawnPoint {
            ev.damage = 0.0;
            ev.cancelled = true;
            let _ = event.set(ev);
        }
    }
}

struct EntityDamageByEntityRestrictionHandler;

impl EventHandler<EntityDamageByEntityEvent> for EntityDamageByEntityRestrictionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, EntityDamageByEntityEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        if let Some(damager) = ev.target_world.get_entity_by_id(ev.damager_id)
            && damager.get_type() == EntityType::EndCrystal
        {
            ev.damage = 0.0;
            ev.cancelled = true;
            let _ = event.set(ev);
        }
    }
}

struct PortalCreateRestrictionHandler;

impl EventHandler<PortalCreateEvent> for PortalCreateRestrictionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PortalCreateEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        if with_state(|s| s.config.end_locked) && ev.portal_type.to_lowercase().contains("end") {
            ev.cancelled = true;
            let _ = event.set(ev);
        }
    }
}

struct PlayerPortalRestrictionHandler;

impl EventHandler<PlayerPortalEvent> for PlayerPortalRestrictionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerPortalEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled || !with_state(|s| s.config.end_locked) {
            return;
        }
        let world = ev.player.get_world();
        let block = world.get_block(ev.from_pos);
        let bname = normalize_key(&block.name);
        if bname.contains("end_portal") || bname.contains("end_gateway") {
            ev.cancelled = true;
            ev.player.send_system_message(
                prefixed_message("&cThe End hiện đang bị khóa!"),
                true,
            );
            let _ = event.set(ev);
        }
    }
}

struct WorldChangeRestrictionHandler;

impl EventHandler<PlayerChangeWorldEvent> for WorldChangeRestrictionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerChangeWorldEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled || !with_state(|s| s.config.end_locked) {
            return;
        }
        let dest_dim = ev.new_world.get_dimension().to_lowercase();
        let dest_name = ev.new_world.get_name().to_lowercase();
        if (dest_dim.contains("the_end") || dest_name.contains("the_end")) && !is_player_op(&ev.player) {
            ev.cancelled = true;
            ev.player.send_system_message(
                prefixed_message("&cKhông thể vào The End vì chiều không gian này đang bị khóa!"),
                false,
            );
            let _ = event.set(ev);
        }
    }
}

async fn matches_item_key(stack: Option<&pumpkin_plugin_api::ItemStack>, expected: &str) -> bool {
    let Some(item) = stack else { return false };
    let key = item.get_registry_key().await;
    normalize_key(&key) == expected
}
