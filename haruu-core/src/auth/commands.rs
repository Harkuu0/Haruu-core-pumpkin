use super::*;
use super::crypto::*;
use super::prompts::*;
use super::world::{lock_player, release_from_login_world};

// -----------------------------------------------------------------------------
// Commands
// -----------------------------------------------------------------------------

struct RegisterCommand;
impl CommandHandler for RegisterCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng lệnh này!"));
            return Ok(0);
        };
        if current_auth_mode() == AuthMode::Off {
            player.send_system_message(
                prefixed_message("&cHệ thống đăng nhập đang tắt!"),
                false,
            );
            return Ok(0);
        }
        let password = get_arg_str(&args, "password");
        let confirm = get_arg_str(&args, "confirm");
        let uuid = player.get_id().to_string();
        let stage = with_state(|s| session_stage(s, &uuid));
        match stage {
            AuthStage::ChooseMode => {
                player.send_system_message(
                    prefixed_message("&cHãy gõ &dpremium &choặc &doffline &ctrong chat trước!"),
                    false,
                );
                return Ok(0);
            }
            AuthStage::Authenticated => {
                player.send_system_message(
                    prefixed_message("&aBạn đã được xác thực rồi!"),
                    false,
                );
                return Ok(0);
            }
            AuthStage::NeedLogin => {
                player.send_system_message(
                    prefixed_message("&cTài khoản đã đăng ký, hãy dùng &f/login <mật khẩu>&c."),
                    false,
                );
                return Ok(0);
            }
            AuthStage::NeedRegister => {}
        }

        if password != confirm {
            player.send_system_message(
                prefixed_message("&cMật khẩu xác nhận không khớp!"),
                false,
            );
            return Ok(0);
        }
        let len = password.chars().count();
        if !(4..=32).contains(&len) || password.chars().any(char::is_whitespace) {
            player.send_system_message(
                prefixed_message("&cMật khẩu phải dài 4-32 ký tự và không chứa khoảng trắng!"),
                false,
            );
            return Ok(0);
        }

        let salt = make_salt(&player.get_name());
        let hash = hash_password(&password, &salt);
        let name = player.get_name();
        let key = name.to_lowercase();
        with_state(|s| {
            let rec = s
                .auth
                .players
                .entry(key.clone())
                .or_insert_with(|| AuthRecord {
                    name: name.clone(),
                    uuid: uuid.clone(),
                    mode: MODE_OFFLINE.to_string(),
                    salt: String::new(),
                    password_hash: String::new(),
                });
            rec.name = name.clone();
            rec.uuid = uuid.clone();
            rec.mode = MODE_OFFLINE.to_string();
            rec.salt = salt;
            rec.password_hash = hash;
            set_session(
                s,
                uuid.clone(),
                AuthSession {
                    mode: Some(MODE_OFFLINE.to_string()),
                    stage: AuthStage::NeedLogin,
                },
            );
            s.save_auth();
        });
        player.send_system_message(
            prefixed_message("&aĐăng ký thành công! Hãy dùng &f/login <mật khẩu>&a để đăng nhập."),
            false,
        );
        Ok(1)
    }
}

struct LoginCommand;
impl CommandHandler for LoginCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            sender.send_error(prefixed_message("&cChỉ người chơi mới có thể dùng lệnh này!"));
            return Ok(0);
        };
        if current_auth_mode() == AuthMode::Off {
            player.send_system_message(
                prefixed_message("&cHệ thống đăng nhập đang tắt!"),
                false,
            );
            return Ok(0);
        }
        let password = get_arg_str(&args, "password");
        let uuid = player.get_id().to_string();
        let name = player.get_name();
        let key = name.to_lowercase();
        let stage = with_state(|s| session_stage(s, &uuid));
        match stage {
            AuthStage::ChooseMode => {
                player.send_system_message(
                    prefixed_message("&cHãy gõ &dpremium &choặc &doffline &ctrong chat trước!"),
                    false,
                );
                return Ok(0);
            }
            AuthStage::Authenticated => {
                player.send_system_message(
                    prefixed_message("&aBạn đã đăng nhập rồi!"),
                    false,
                );
                return Ok(1);
            }
            AuthStage::NeedRegister => {
                send_register_prompt(&player);
                return Ok(0);
            }
            AuthStage::NeedLogin => {}
        }

        let record = with_state(|s| s.auth.players.get(&key).cloned());
        let Some(record) = record else {
            send_login_prompt(&player);
            return Ok(0);
        };
        if record.password_hash.is_empty() {
            send_register_prompt(&player);
            return Ok(0);
        }
        let hash = hash_password(&password, &record.salt);
        if !constant_time_eq(&hash, &record.password_hash) {
            player.send_system_message(
                prefixed_message("&cSai mật khẩu! Hãy thử lại bằng &f/login <mật khẩu>&c."),
                false,
            );
            return Ok(0);
        }

        with_state(|s| {
            set_session(
                s,
                uuid.clone(),
                AuthSession {
                    mode: Some(MODE_OFFLINE.to_string()),
                    stage: AuthStage::Authenticated,
                },
            );
        });
        release_from_login_world(&player, &server).await;
        player.send_system_message(
            prefixed_message(&format!("&aĐăng nhập thành công! Chào mừng &d{name}&a trở lại.")),
            false,
        );
        Ok(1)
    }
}

pub fn register_commands(
    context: &pumpkin_plugin_api::Context,
) -> impl std::future::Future<Output = ()> + '_ {
    async move {
        let register = Command::new(&["register".to_string()], crate::i18n::translate("Đăng ký tài khoản offline").as_str())
            .then(
                CommandNode::argument("password", &ArgumentType::String(StringType::SingleWord))
                    .then(
                        CommandNode::argument(
                            "confirm",
                            &ArgumentType::String(StringType::SingleWord),
                        )
                        .execute(RegisterCommand),
                    ),
            );
        context
            .register_command(register, "haruu.auth".to_string())
            .await;

        let login = Command::new(&["login".to_string()], crate::i18n::translate("Đăng nhập tài khoản offline").as_str()).then(
            CommandNode::argument("password", &ArgumentType::String(StringType::SingleWord))
                .execute(LoginCommand),
        );
        context
            .register_command(login, "haruu.auth".to_string())
            .await;
    }
}


pub struct ResetPasswordCommand;
impl CommandHandler for ResetPasswordCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let allowed = if is_op(&sender) {
            true
        } else {
            sender
                .has_permission("Haruu-Core:haruu.admin.resetpass".to_string())
                .await
        };
        if !allowed {
            sender.send_error(prefixed_message("&cBạn không có quyền đặt lại mật khẩu người chơi!"));
            return Ok(0);
        }

        let target_name = get_arg_str(&args, "player");
        let new_password = get_arg_str(&args, "password");
        let target_name = target_name.trim();
        if target_name.is_empty() {
            sender.send_error(prefixed_message("&cCách dùng: &f/haruu resetpass <player> <mật_khẩu_mới>"));
            return Ok(0);
        }
        let len = new_password.chars().count();
        if !(4..=32).contains(&len) || new_password.chars().any(char::is_whitespace) {
            sender.send_error(prefixed_message("&cMật khẩu mới phải dài 4-32 ký tự và không chứa khoảng trắng!"));
            return Ok(0);
        }

        let online_player = server.get_player_by_name(target_name);
        let key = online_player
            .as_ref()
            .map_or_else(|| target_name.to_lowercase(), |p| p.get_name().to_lowercase());
        let record = with_state(|s| s.auth.players.get(&key).cloned());
        let Some(mut record) = record else {
            sender.send_error(prefixed_message(&format!(
                "&cKhông tìm thấy tài khoản auth của &e{target_name}&c! Người chơi cần chọn chế độ offline trước."
            )));
            return Ok(0);
        };
        if record.mode.eq_ignore_ascii_case(MODE_PREMIUM) && server.is_online_mode() {
            sender.send_error(prefixed_message(&format!(
                "&cTài khoản &e{} &clà premium, không dùng mật khẩu!",
                record.name
            )));
            return Ok(0);
        }
        if record.mode.eq_ignore_ascii_case(MODE_PREMIUM) {
            record.mode = MODE_OFFLINE.to_string();
        }

        let salt = make_salt(&record.name);
        let hash = hash_password(&new_password, &salt);
        record.salt = salt;
        record.password_hash = hash;
        let canonical_name = record.name.clone();
        let record_uuid = record.uuid.clone();
        with_state(|s| {
            s.auth.players.insert(key.clone(), record);
            s.save_auth();
        });

        sender.send_message(prefixed_message(&format!(
            "&aĐã đặt lại mật khẩu offline cho &e{canonical_name}&a. Người chơi có thể đăng nhập bằng &f/login <mật khẩu mới>&a."
        )));

        let player = online_player.or_else(|| {
            crate::state::parse_uuid(&record_uuid).and_then(|uuid| server.get_player_by_uuid(uuid))
        });
        if let Some(player) = player {
            let uuid = player.get_id().to_string();
            let pending = with_state(|s| {
                let stage = session_stage(s, &uuid);
                if stage != AuthStage::Authenticated {
                    set_session(
                        s,
                        uuid.clone(),
                        AuthSession {
                            mode: Some(MODE_OFFLINE.to_string()),
                            stage: AuthStage::NeedLogin,
                        },
                    );
                }
                stage != AuthStage::Authenticated
            });
            if pending {
                lock_player(&player);
                player.send_system_message(
                    prefixed_message("&cQuản trị viên đã đặt lại mật khẩu tài khoản của bạn. Hãy dùng &f/login <mật khẩu mới>&c."),
                    false,
                );
                crate::auth_gui::open_auth_form(&player, false).await;
            } else {
                player.send_system_message(
                    prefixed_message("&eQuản trị viên đã đặt lại mật khẩu tài khoản của bạn."),
                    false,
                );
            }
        }
        Ok(1)
    }
}
