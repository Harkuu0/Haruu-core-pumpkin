pub mod admin;
pub mod ah_gui;
pub mod auth;
pub mod auth_gui;
pub mod color;
pub mod economy;
pub mod gui_dispatch;
pub mod hud;
pub mod i18n;
pub mod motd;
pub mod perf;
pub mod rank;
pub mod restrictions;
pub mod sell_gui;
pub mod settings;
pub mod shop_gui;
pub mod state;
pub mod survival;
pub mod team;

use std::path::PathBuf;

use pumpkin_plugin_api::{
    Context, Plugin, PluginMetadata, Result,
    permission::{Permission, PermissionDefault, PermissionLevel},
    register_plugin,
};
pub struct HaruuCorePlugin;

impl Plugin for HaruuCorePlugin {
    fn new() -> Self {
        Self
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "Haruu-Core".to_string(),
            version: "0.1.0".to_string(),
            authors: vec!["HaruuMC".to_string()],
            description: "HaruuMC Eco-Sword & Mace SMP Core Plugin".to_string(),
            dependencies: vec![],
            permissions: vec![pumpkin_plugin_api::permissions::FS_WRITE_DATA.to_string()],
        }
    }

    async fn on_load(&self, context: Context) -> Result<()> {
        let data_dir = PathBuf::from(context.get_data_folder());
        state::init_state(data_dir);

        register_permissions(&context);

        admin::register_commands(&context).await;

        let features = state::with_state(|s| s.settings.features.clone());

        // Register module commands
        if features.restrictions {
            restrictions::register_commands(&context).await;
        }
        if features.economy {
            economy::register_commands(&context).await;
        }
        if features.shop {
            shop_gui::register_commands(&context).await;
        }
        if features.sell {
            sell_gui::register_commands(&context).await;
        }
        if features.auction {
            ah_gui::register_commands(&context).await;
        }
        if features.survival {
            survival::register_commands(&context).await;
        }
        if features.team {
            team::register_commands(&context).await;
        }
        if features.rank {
            rank::register_commands(&context).await;
        }
        auth::register_commands(&context).await;

        // Register module events
        if features.restrictions {
            restrictions::register_events(&context);
        }
        if features.economy {
            economy::register_events(&context);
        }
        if features.auction {
            ah_gui::register_events(&context);
        }
        if features.hud {
            hud::register_events(&context);
        }
        if features.survival {
            survival::register_events(&context);
        }
        if features.motd {
            motd::register_events(&context);
        }
        auth::register_events(&context);
        auth_gui::register_events(&context);
        if features.team {
            team::register_events(&context);
        }
        if features.lighting {
            perf::lighting::register_events(&context);
        }

        gui_dispatch::register_events(&context);

        // Start 1-second DonutSMP HUD & Tablist refresh task
        if features.hud {
            hud::start_hud_task();
        }
        if features.lighting {
            perf::lighting::start_lighting_task();
        }
        perf::maintenance::start_maintenance_tasks();

        tracing::info!("Haruu-Core (HaruuMC) loaded successfully!");
        Ok(())
    }

    async fn on_unload(&self, _context: Context) -> Result<()> {
        state::with_state(|s| s.save_all());
        tracing::info!("Haruu-Core state saved on unload.");
        Ok(())
    }
}

fn register_permissions(context: &Context) {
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
        ("haruu.auth", "Sử dụng lệnh đăng ký/đăng nhập"),
        ("haruu.team", "Sử dụng hệ thống clan/team"),
        ("haruu.rank", "Xem thông tin rank"),
    ];
    for (node, desc) in player_nodes {
        let full_node = format!("Haruu-Core:{node}");
        if let Err(e) = context.register_permission(&Permission {
            node: full_node,
            description: crate::i18n::translate(desc),
            default: PermissionDefault::Allow,
            children: vec![],
        }) {
            tracing::error!("Failed to register permission Haruu-Core:{node}: {e}");
        }
    }

    let admin_nodes = [
        ("haruu.admin.lockend", "Khóa hoặc mở khóa chiều không gian The End"),
        ("haruu.admin.eco", "Quản trị kinh tế người chơi"),
        ("haruu.admin.reload", "Nạp lại cấu hình Haruu-Core"),
        ("haruu.admin.setspawn", "Đặt tọa độ Spawn HaruuMC"),
        ("haruu.rank.admin", "Quản trị rank người chơi"),
        ("haruu.admin.resetpass", "Đặt lại mật khẩu offline của người chơi"),
    ];
    for (node, desc) in admin_nodes {
        let full_node = format!("Haruu-Core:{node}");
        if let Err(e) = context.register_permission(&Permission {
            node: full_node,
            description: crate::i18n::translate(desc),
            default: PermissionDefault::Op(PermissionLevel::Two),
            children: vec![],
        }) {
            tracing::error!("Failed to register permission Haruu-Core:{node}: {e}");
        }
    }
}

register_plugin!(HaruuCorePlugin);
