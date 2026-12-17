use pumpkin_plugin_api::{
    Context, Server,
    command::{ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType},
    commands::CommandHandler,
};

use crate::{
    auth,
    color::prefixed_message,
    restrictions::is_op,
    state::{SpawnPoint, with_state},
};

struct HaruuReloadCommand;
impl CommandHandler for HaruuReloadCommand {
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
                .has_permission("Haruu-Core:haruu.admin.reload".to_string())
                .await
        };
        if !allowed {
            sender.send_error(prefixed_message("&cBạn không có quyền sử dụng /haruu reload!"));
            return Ok(0);
        }

        match with_state(|s| s.reload_configs()) {
            Ok(()) => {
                auth::apply_mode_reload(&server).await;
                sender.send_message(prefixed_message(
                    "&aĐã nạp lại cấu hình (&fconfig.json&a, &fshop.json&a, &fprices.json&a, &fsettings.js&a)!",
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
            sender
                .has_permission("Haruu-Core:haruu.admin.setspawn".to_string())
                .await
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


pub async fn register_commands(context: &Context) {
    let haruu_cmd = Command::new(&["haruu".to_string()], crate::i18n::translate("Lệnh quản trị Haruu-Core").as_str())
        .then(CommandNode::literal("reload").execute(HaruuReloadCommand))
        .then(CommandNode::literal("setspawn").execute(HaruuSetSpawnCommand))
        .then(
            CommandNode::literal("resetpass").then(
                CommandNode::argument(
                    "player",
                    &ArgumentType::String(StringType::SingleWord),
                )
                .then(
                    CommandNode::argument(
                        "password",
                        &ArgumentType::String(StringType::SingleWord),
                    )
                    .execute(auth::ResetPasswordCommand),
                ),
            ),
        )
        .then(
            CommandNode::literal("resetpassword").then(
                CommandNode::argument(
                    "player",
                    &ArgumentType::String(StringType::SingleWord),
                )
                .then(
                    CommandNode::argument(
                        "password",
                        &ArgumentType::String(StringType::SingleWord),
                    )
                    .execute(auth::ResetPasswordCommand),
                ),
            ),
        );
    context
        .register_command(haruu_cmd, "haruu.admin.reload".to_string())
        .await;
}
