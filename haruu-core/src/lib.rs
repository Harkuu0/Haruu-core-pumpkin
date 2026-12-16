pub mod ah_gui;
pub mod color;
pub mod economy;
pub mod hud;
pub mod restrictions;
pub mod sell_gui;
pub mod shop_gui;
pub mod state;
pub mod survival;

use std::{path::PathBuf, sync::Arc};

use pumpkin_plugin_api::{
    Context, EventPriority, Plugin, PluginMetadata, Result, Server,
    command::{Command, CommandError, CommandNode, CommandSender, ConsumedArgs},
    commands::CommandHandler,
    events::{EventHandler, EventRef, InventoryClickEvent, InventoryCloseEvent, InventoryDragEvent},
    inventory::Inventory,
    permission::{Permission, PermissionDefault, PermissionLevel},
    register_plugin, scheduler,
};

use crate::{
    color::prefixed_message,
    restrictions::is_op,
    state::{ActiveGui, SpawnPoint, with_state},
};

struct HaruuReloadCommand;
impl CommandHandler for HaruuReloadCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let allowed = if is_op(&sender) {
            true
        } else {
            sender.has_permission("haruu.admin.reload".to_string()).await
        };
        if !allowed {
            sender.send_error(prefixed_message("&cBạn không có quyền sử dụng /haruu reload!"));
            return Ok(0);
        }

        match with_state(|s| s.reload_configs()) {
            Ok(()) => {
                sender.send_message(prefixed_message(
                    "&aĐã nạp lại toàn bộ cấu hình (&fconfig.json&a, &fshop.json&a, &fprices.json&a)!",
                ));
                Ok(1)
            }
            Err(e) => {
                sender.send_error(prefixed_message(&format!("&cLỗi nạp lại cấu hình: {e}")));
                Ok(0)
            }
        }
    }
}

struct HaruuSetSpawnCommand;
impl CommandHandler for HaruuSetSpawnCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let allowed = if is_op(&sender) {
            true
        } else {
            sender.has_permission("haruu.admin.setspawn".to_string()).await
        };
        if !allowed {
            sender.send_error(prefixed_message("&cBạn không có quyền đặt Spawn!"));
            return Ok(0);
        }
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng /haruu setspawn!"));
            return Ok(0);
        };

        let pos = player.get_position();
        let yaw = player.get_yaw();
        let pitch = player.get_pitch();
        let world_name = player.get_world().get_name();

        with_state(|s| {
            s.config.spawn = Some(SpawnPoint {
                world: world_name.clone(),
                x: pos.0,
                y: pos.1,
                z: pos.2,
                yaw,
                pitch,
            });
            s.save_config();
        });

        player.send_system_message(
            prefixed_message(&format!(
                "&aĐã đặt điểm Spawn HaruuMC tại &f{world_name} ({:.1}, {:.1}, {:.1})&a!",
                pos.0, pos.1, pos.2
            )),
            false,
        );
        Ok(1)
    }
}

struct GuiClickDispatcher;
impl EventHandler<InventoryClickEvent> for GuiClickDispatcher {
    async fn handle(&self, server: Server, event: EventRef<'_, InventoryClickEvent>) {
        let Ok(mut ev) = event.get() else { return };
        let uuid = ev.player.get_id().to_string();

        // Peek current GUI state synchronously; cancel read-only GUIs before dispatching
        enum GuiDispatch {
            None,
            SellBox(Arc<Inventory>),
            ReadOnly(ActiveGui),
        }

        let dispatch = with_state(|s| match s.active_guis.get(&uuid) {
            None => GuiDispatch::None,
            Some(ActiveGui::SellBox { inventory }) => GuiDispatch::SellBox(Arc::clone(inventory)),
            Some(ActiveGui::ShopMain) => GuiDispatch::ReadOnly(ActiveGui::ShopMain),
            Some(ActiveGui::ShopCategory { category_id }) => {
                GuiDispatch::ReadOnly(ActiveGui::ShopCategory {
                    category_id: category_id.clone(),
                })
            }
            Some(ActiveGui::ShopConfirm { category_id, item }) => {
                GuiDispatch::ReadOnly(ActiveGui::ShopConfirm {
                    category_id: category_id.clone(),
                    item: item.clone(),
                })
            }
            Some(ActiveGui::AhMain {
                page,
                sort,
                query,
                slot_listings,
            }) => GuiDispatch::ReadOnly(ActiveGui::AhMain {
                page: *page,
                sort: *sort,
                query: query.clone(),
                slot_listings: slot_listings.clone(),
            }),
            Some(ActiveGui::AhConfirm {
                listing_id,
                return_state,
            }) => GuiDispatch::ReadOnly(ActiveGui::AhConfirm {
                listing_id: *listing_id,
                return_state: return_state.clone(),
            }),
            Some(ActiveGui::AhMyListings {
                slot_listings,
                return_state,
            }) => GuiDispatch::ReadOnly(ActiveGui::AhMyListings {
                slot_listings: slot_listings.clone(),
                return_state: return_state.clone(),
            }),
        });

        match dispatch {
            GuiDispatch::None => {}
            GuiDispatch::SellBox(inv) => {
                let raw_slot = ev.raw_slot;
                if raw_slot >= sell_gui::SELL_GUI_CONTENT_SLOTS as i16
                    && raw_slot <= sell_gui::SELL_GUI_CONFIRM_SLOT as i16
                {
                    ev.cancelled = true;
                    let player = ev.player.clone();
                    let _ = event.set(ev);
                    if raw_slot == sell_gui::SELL_GUI_CONFIRM_SLOT as i16 {
                        sell_gui::confirm_sell_box(&player, &inv).await;
                    }
                } else {
                    // Schedule a 1-tick post-click refresh of Slot 53 ("Click to Confirm")
                    let uuid_task = uuid.clone();
                    scheduler::schedule_delayed_task(1, move |_| async move {
                        let inv_opt = with_state(|s| match s.active_guis.get(&uuid_task) {
                            Some(ActiveGui::SellBox { inventory }) => Some(Arc::clone(inventory)),
                            _ => None,
                        });
                        if let Some(inv_ref) = inv_opt {
                            sell_gui::refresh_confirm_button(&inv_ref).await;
                        }
                    });
                }
            }
            GuiDispatch::ReadOnly(gui_state) => {
                ev.cancelled = true;
                let player = ev.player.clone();
                let raw_slot = ev.raw_slot;
                let click_type = ev.click_type;
                let _ = event.set(ev);

                // Only handle clicks inside the top virtual container (raw_slot >= 0 and < container size)
                let top_size: i16 = match &gui_state {
                    ActiveGui::ShopMain | ActiveGui::ShopCategory { .. } => 27,
                    ActiveGui::ShopConfirm { .. } | ActiveGui::AhConfirm { .. } => 9,
                    ActiveGui::AhMain { .. } | ActiveGui::AhMyListings { .. } => 54,
                    ActiveGui::SellBox { .. } => 54,
                };
                if raw_slot < 0 || raw_slot >= top_size {
                    return;
                }

                match gui_state {
                    ActiveGui::ShopMain
                    | ActiveGui::ShopCategory { .. }
                    | ActiveGui::ShopConfirm { .. } => {
                        shop_gui::handle_shop_click(&player, raw_slot, click_type, gui_state).await;
                    }
                    ActiveGui::AhMain { .. }
                    | ActiveGui::AhConfirm { .. }
                    | ActiveGui::AhMyListings { .. } => {
                        ah_gui::handle_ah_click(&player, &server, raw_slot, click_type, gui_state)
                            .await;
                    }
                    ActiveGui::SellBox { .. } => {}
                }
            }
        }
    }
}

struct GuiDragDispatcher;
impl EventHandler<InventoryDragEvent> for GuiDragDispatcher {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryDragEvent>) {
        let Ok(mut ev) = event.get() else { return };
        let uuid = ev.player.get_id().to_string();
        let (is_read_only, is_sell_box) = with_state(|s| match s.active_guis.get(&uuid) {
            None => (false, false),
            Some(ActiveGui::SellBox { .. }) => (false, true),
            Some(_) => (true, false),
        });
        if is_read_only {
            ev.cancelled = true;
            let _ = event.set(ev);
        } else if is_sell_box {
            let uuid_task = uuid.clone();
            scheduler::schedule_delayed_task(1, move |_| async move {
                let inv_opt = with_state(|s| match s.active_guis.get(&uuid_task) {
                    Some(ActiveGui::SellBox { inventory }) => Some(Arc::clone(inventory)),
                    _ => None,
                });
                if let Some(inv_ref) = inv_opt {
                    sell_gui::refresh_confirm_button(&inv_ref).await;
                }
            });
        }
    }
}

struct GuiCloseDispatcher;
impl EventHandler<InventoryCloseEvent> for GuiCloseDispatcher {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryCloseEvent>) {
        let Ok(ev) = event.get() else { return };
        let uuid = ev.player.get_id().to_string();
        let removed = with_state(|s| s.active_guis.remove(&uuid));
        if let Some(ActiveGui::SellBox { inventory }) = removed {
            sell_gui::handle_sell_box_close(&ev.player, &inventory).await;
        }
    }
}

pub struct HaruuCorePlugin;

impl Plugin for HaruuCorePlugin {
    fn new() -> Self {
        Self
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "Haruu-Core".to_string(),
            version: "0.1.0".to_string(),
            authors: "HaruuMC".to_string(),
            description: "HaruuMC Eco-Sword & Mace SMP Core Plugin (haruumc.vn)".to_string(),
            dependencies: vec![],
            permissions: vec![pumpkin_plugin_api::permissions::FS_WRITE_DATA.to_string()],
        }
    }

    async fn on_load(&self, context: Context) -> Result<()> {
        let data_dir = PathBuf::from(context.get_data_folder());
        state::init_state(data_dir);

        register_permissions(&context).await;

        let haruu_cmd = Command::new(&["haruu".to_string()], "Lệnh quản trị Haruu-Core")
            .then(CommandNode::literal("reload").execute(HaruuReloadCommand))
            .then(CommandNode::literal("setspawn").execute(HaruuSetSpawnCommand));
        context
            .register_command(haruu_cmd, "haruu.admin.reload".to_string())
            .await;

        // Register module commands
        restrictions::register_commands(&context).await;
        economy::register_commands(&context).await;
        shop_gui::register_commands(&context).await;
        sell_gui::register_commands(&context).await;
        ah_gui::register_commands(&context).await;
        survival::register_commands(&context).await;

        // Register module events
        restrictions::register_events(&context);
        economy::register_events(&context);
        ah_gui::register_events(&context);
        hud::register_events(&context);
        survival::register_events(&context);

        // Register centralized GUI protection & close handlers
        context.register_event_handler::<InventoryClickEvent, _>(
            GuiClickDispatcher,
            EventPriority::Highest,
            true,
        );
        context.register_event_handler::<InventoryDragEvent, _>(
            GuiDragDispatcher,
            EventPriority::Highest,
            true,
        );
        context.register_event_handler::<InventoryCloseEvent, _>(
            GuiCloseDispatcher,
            EventPriority::Monitor,
            false,
        );

        // Start 1-second DonutSMP HUD & Tablist refresh task
        hud::start_hud_task();

        tracing::info!("Haruu-Core (HaruuMC - haruumc.vn) loaded successfully!");
        Ok(())
    }
}

async fn register_permissions(context: &Context) {
    let player_nodes = [
        ("haruu.economy.balance", "Xem số dư tài khoản"),
        ("haruu.economy.pay", "Chuyển tiền cho người chơi khác"),
        ("haruu.economy.baltop", "Xem bảng xếp hạng giàu có"),
        ("haruu.economy.bounty", "Treo thưởng truy nã"),
        ("haruu.economy.bounties", "Xem danh sách truy nã"),
        ("haruu.economy.withdraw", "Rút tiền thành tờ séc"),
        ("haruu.shop", "Mở cửa hàng HaruuMC"),
        ("haruu.sell", "Mở giao diện bán đồ"),
        ("haruu.sellall", "Bán nhanh toàn bộ túi đồ"),
        ("haruu.ah", "Sử dụng Chợ Đấu Giá"),
        ("haruu.home.set", "Đặt vị trí nhà"),
        ("haruu.home.use", "Dịch chuyển về nhà"),
        ("haruu.home.del", "Xóa nhà"),
        ("haruu.home.list", "Xem danh sách nhà"),
        ("haruu.tpa.request", "Gửi yêu cầu /tpa"),
        ("haruu.tpa.accept", "Chấp nhận /tpa"),
        ("haruu.tpa.deny", "Từ chối /tpa"),
        ("haruu.spawn", "Dịch chuyển về Spawn"),
        ("haruu.rtp", "Dịch chuyển ngẫu nhiên"),
    ];
    for (node, desc) in player_nodes {
        let _ = context
            .register_permission(Permission {
                node: node.to_string(),
                description: desc.to_string(),
                default: PermissionDefault::Allow,
                children: vec![],
            })
            .await;
    }

    let admin_nodes = [
        ("haruu.admin.lockend", "Khóa hoặc mở khóa chiều không gian The End"),
        ("haruu.admin.eco", "Quản trị kinh tế người chơi"),
        ("haruu.admin.reload", "Nạp lại cấu hình Haruu-Core"),
        ("haruu.admin.setspawn", "Đặt tọa độ Spawn HaruuMC"),
    ];
    for (node, desc) in admin_nodes {
        let _ = context
            .register_permission(Permission {
                node: node.to_string(),
                description: desc.to_string(),
                default: PermissionDefault::Op(PermissionLevel::Two),
                children: vec![],
            })
            .await;
    }
}

register_plugin!(HaruuCorePlugin);
