use pumpkin_plugin_api::{
    DamageType, EntityType, EventPriority, Server,
    command::{Command, CommandError, CommandSender, ConsumedArgs},
    commands::CommandHandler,
    common::Hand,
    events::{
        BlockExplodeEvent, BlockPlaceEvent, EntityDamageByEntityEvent, EntityDamageEvent,
        EntityExplodeEvent, EntityPlaceEvent, EntitySpawnEvent, EventHandler, EventRef,
        PlayerChangeWorldEvent, PlayerInteractEvent, PlayerPortalEvent,
        PortalCreateEvent,
    },
    events_wit::InteractAction,
    world::BlockPos,
};

use crate::{color::prefixed_message, state::{matches_key, with_state}};

pub fn is_op(sender: &CommandSender) -> bool {
    sender.is_console() || sender.has_permission_level(pumpkin_plugin_api::command_wit::PermissionLevel::Two)
}

pub fn is_player_op(player: &pumpkin_plugin_api::Player) -> bool {
    use pumpkin_plugin_api::permission::PermissionLevel;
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
            sender
                .has_permission("Haruu-Core:haruu.admin.lockend".to_string())
                .await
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
        let lockend = Command::new(&["lockend".to_string()], crate::i18n::translate("Bật/tắt khóa chiều không gian The End").as_str())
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

        let crystal_base = matches_key(&ev.block, "minecraft:obsidian")
            || matches_key(&ev.block, "minecraft:bedrock");
        let respawn_anchor = matches_key(&ev.block, "minecraft:respawn_anchor");
        let portal_frame = matches_key(&ev.block, "minecraft:end_portal_frame");
        if !crystal_base && !respawn_anchor && !portal_frame {
            return;
        }

        if respawn_anchor {
            ev.cancelled = true;
            ev.player.send_system_message(
                prefixed_message("&cRespawn Anchor đã bị vô hiệu hóa để chống CPvP!"),
                true,
            );
            let _ = event.set(ev);
            return;
        }

        let main_item = ev.player.get_item_in_hand(Hand::Right);
        let off_item = ev.player.get_item_in_hand(Hand::Left);

        if crystal_base
            && (matches_item_key(main_item.as_ref(), "minecraft:end_crystal").await
                || matches_item_key(off_item.as_ref(), "minecraft:end_crystal").await)
        {
            ev.cancelled = true;
            ev.player.send_system_message(
                prefixed_message("&cEnd Crystal đã bị cấm trên HaruuMC (Eco-Sword & Mace SMP)!"),
                true,
            );
            let _ = event.set(ev);
            return;
        }

        // Lock The End: block inserting Ender Eye into End Portal Frame
        if portal_frame && with_state(|s| s.config.end_locked) {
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

struct BlockPlaceRestrictionHandler;

impl EventHandler<BlockPlaceEvent> for BlockPlaceRestrictionHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, BlockPlaceEvent>) {
        let Ok(mut ev) = event.get() else { return };
        if ev.cancelled {
            return;
        }
        if matches_key(&ev.block_placed, "minecraft:end_crystal") {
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
        if matches_key(&ev.block_name, "minecraft:end_crystal") {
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
        if matches_key(&ev.entity_type, "minecraft:end_crystal") {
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
        let dim = ev.target_world.get_dimension();
        let pos: BlockPos = ev.block_pos;
        let block = ev.target_world.get_block(pos);
        if matches_key(&block.name, "minecraft:respawn_anchor")
            && !contains_ascii_case_insensitive(&dim, "nether")
        {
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
        if with_state(|s| s.config.end_locked)
            && contains_ascii_case_insensitive(&ev.portal_type, "end")
        {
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
        let bname = &block.name;
        if contains_ascii_case_insensitive(bname, "end_portal")
            || contains_ascii_case_insensitive(bname, "end_gateway")
        {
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
        let dest_dim = ev.new_world.get_dimension();
        let dest_name = ev.new_world.get_name();
        if (contains_ascii_case_insensitive(&dest_dim, "the_end")
            || contains_ascii_case_insensitive(&dest_name, "the_end"))
            && !is_player_op(&ev.player)
        {
            ev.cancelled = true;
            ev.player.send_system_message(
                prefixed_message("&cKhông thể vào The End vì chiều không gian này đang bị khóa!"),
                false,
            );
            let _ = event.set(ev);
        }
    }
}

fn contains_ascii_case_insensitive(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let hay = haystack.as_bytes();
    let nd = needle.as_bytes();
    nd.len() <= hay.len() && hay.windows(nd.len()).any(|w| w.eq_ignore_ascii_case(nd))
}

async fn matches_item_key(stack: Option<&pumpkin_plugin_api::ItemStack>, expected: &str) -> bool {
    let Some(item) = stack else { return false };
    let key = item.get_registry_key().await;
    matches_key(&key, expected)
}
