use super::*;
use super::prompts::*;
use super::world::{enter_login_world, release_from_login_world, unlock_player};

// -----------------------------------------------------------------------------
// Events
// -----------------------------------------------------------------------------

pub fn register_events(context: &pumpkin_plugin_api::Context) {
    context.register_event_handler::<PlayerJoinEvent, _>(
        AuthJoinHandler,
        EventPriority::Normal,
        false,
    );
    context.register_event_handler::<PlayerLeaveEvent, _>(
        AuthLeaveHandler,
        EventPriority::Normal,
        false,
    );
    context.register_event_handler::<PlayerChatEvent, _>(
        AuthChatHandler,
        EventPriority::Highest,
        true,
    );
    context.register_event_handler::<PlayerCommandPreprocessEvent, _>(
        AuthCommandGuard,
        EventPriority::Highest,
        true,
    );
    context.register_event_handler::<PlayerInteractEvent, _>(
        AuthInteractHandler,
        EventPriority::High,
        true,
    );
}

struct AuthJoinHandler;
impl EventHandler<PlayerJoinEvent> for AuthJoinHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        let Ok(ev) = event.get() else { return };
        let player = &ev.player;
        let uuid = player.get_id().to_string();
        let name = player.get_name();
        let key = name.to_lowercase();
        let online_mode = server.is_online_mode();
        let auth_mode = with_state(|s| s.settings.auth.mode);
        if auth_mode == AuthMode::Off {
            unlock_player(player);
            with_state(|s| remove_session(s, &uuid));
            return;
        }

        let (stage, premium_disabled) = with_state(|s| {
            if online_mode {
                set_session(
                    s,
                    uuid.clone(),
                    AuthSession {
                        mode: Some(MODE_PREMIUM.to_string()),
                        stage: AuthStage::Authenticated,
                    },
                );
                return (AuthStage::Authenticated, false);
            }
            let record = s.auth.players.get(&key).cloned();
            match record {
                Some(record) if record.mode.eq_ignore_ascii_case(MODE_PREMIUM) => {
                    if let Some(rec) = s.auth.players.get_mut(&key) {
                        rec.name = name.clone();
                        rec.uuid = uuid.clone();
                        rec.mode = MODE_OFFLINE.to_string();
                        rec.salt.clear();
                        rec.password_hash.clear();
                    }
                    set_session(
                        s,
                        uuid.clone(),
                        AuthSession {
                            mode: Some(MODE_OFFLINE.to_string()),
                            stage: AuthStage::NeedRegister,
                        },
                    );
                    s.save_auth();
                    (AuthStage::NeedRegister, true)
                }
                Some(record) => {
                    let stage = if record.password_hash.is_empty() {
                        AuthStage::NeedRegister
                    } else {
                        AuthStage::NeedLogin
                    };
                    if let Some(rec) = s.auth.players.get_mut(&key) {
                        rec.name = name.clone();
                        rec.uuid = uuid.clone();
                    }
                    set_session(
                        s,
                        uuid.clone(),
                        AuthSession {
                            mode: Some(MODE_OFFLINE.to_string()),
                            stage,
                        },
                    );
                    s.save_auth();
                    (stage, false)
                }
                None => {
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
                    set_session(
                        s,
                        uuid.clone(),
                        AuthSession {
                            mode: Some(MODE_OFFLINE.to_string()),
                            stage: AuthStage::NeedRegister,
                        },
                    );
                    s.save_auth();
                    (AuthStage::NeedRegister, false)
                }
            }
        });

        match stage {
            AuthStage::Authenticated => {
                release_from_login_world(player, &server).await;
            }
            AuthStage::ChooseMode => {
                enter_login_world(player, &server).await;
                send_prompt(player, online_mode);
            }
            AuthStage::NeedRegister => {
                enter_login_world(player, &server).await;
                if premium_disabled {
                    player.send_system_message(
                        prefixed_message("&eServer đang offline-mode: tài khoản premium cũ không thể xác thực Mojang. Hãy đăng ký mật khẩu offline để tiếp tục."),
                        false,
                    );
                }
                if auth_mode == AuthMode::Command {
                    send_command_register_prompt(player);
                } else {
                    send_register_prompt(player);
                    crate::auth_gui::open_auth_form_later(player, true, 20);
                }
            }
            AuthStage::NeedLogin => {
                enter_login_world(player, &server).await;
                if auth_mode == AuthMode::Command {
                    send_command_login_prompt(player);
                } else {
                    send_login_prompt(player);
                    crate::auth_gui::open_auth_form_later(player, false, 20);
                }
            }
        }
    }
}

struct AuthLeaveHandler;
impl EventHandler<PlayerLeaveEvent> for AuthLeaveHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(ev) = event.get() else { return };
        let uuid = ev.player.get_id().to_string();
        with_state(|s| {
            remove_session(s, &uuid);
            s.auth_forms.remove(&uuid);
        });
    }
}

struct AuthChatHandler;
impl EventHandler<PlayerChatEvent> for AuthChatHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerChatEvent>) {
        if PENDING_AUTH.load(Ordering::Relaxed) == 0 {
            return;
        }
        let Ok(mut ev) = event.get() else { return };
        let player = &ev.player;
        let uuid = player.get_id().to_string();
        let (stage, auth_mode) =
            with_state(|s| (session_stage(s, &uuid), s.settings.auth.mode));
        if stage == AuthStage::Authenticated || auth_mode == AuthMode::Off {
            return;
        }

        let online_mode = server.is_online_mode();
        ev.cancelled = true;
        match stage {
            AuthStage::ChooseMode => {
                let choice = ev.message.trim().to_lowercase();
                let name = player.get_name();
                let key = name.to_lowercase();
                if matches!(choice.as_str(), "premium" | "online" | "online mode") {
                    if !online_mode {
                        player.send_system_message(
                            prefixed_message("&cServer đang chạy offline-mode nên không thể xác thực tài khoản Mojang premium! Hãy chọn &doffline&c."),
                            false,
                        );
                        send_prompt(player, false);
                    } else {
                        with_state(|s| {
                            let rec = s
                                .auth
                                .players
                                .entry(key.clone())
                                .or_insert_with(|| AuthRecord {
                                    name: name.clone(),
                                    uuid: uuid.clone(),
                                    mode: MODE_PREMIUM.to_string(),
                                    salt: String::new(),
                                    password_hash: String::new(),
                                });
                            rec.name = name.clone();
                            rec.uuid = uuid.clone();
                            rec.mode = MODE_PREMIUM.to_string();
                            rec.salt.clear();
                            rec.password_hash.clear();
                            set_session(
                                s,
                                uuid.clone(),
                                AuthSession {
                                    mode: Some(MODE_PREMIUM.to_string()),
                                    stage: AuthStage::Authenticated,
                                },
                            );
                            s.save_auth();
                        });
                        unlock_player(player);
                        player.send_system_message(
                            prefixed_message(&format!(
                                "&aĐã xác thực &d&lPREMIUM &a— chào mừng &d{name}&a!"
                            )),
                            false,
                        );
                    }
                } else if matches!(choice.as_str(), "offline" | "crack" | "cracked") {
                    let needs_register = with_state(|s| {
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
                        let needs_register = rec.password_hash.is_empty();
                        let stage = if needs_register {
                            AuthStage::NeedRegister
                        } else {
                            AuthStage::NeedLogin
                        };
                        set_session(
                            s,
                            uuid.clone(),
                            AuthSession {
                                mode: Some(MODE_OFFLINE.to_string()),
                                stage,
                            },
                        );
                        s.save_auth();
                        needs_register
                    });
                    player.send_system_message(
                        prefixed_message(&format!(
                            "&aĐã chọn chế độ &e&lOFFLINE &a— tài khoản gắn với tên &d{name}&a."
                        )),
                        false,
                    );
                    if needs_register {
                        send_register_prompt(player);
                    } else {
                        send_login_prompt(player);
                    }
                } else {
                    if online_mode {
                        player.send_system_message(
                            prefixed_message("&cChỉ gõ &dpremium &choặc &doffline &ctrong chat!"),
                            false,
                        );
                    } else {
                        player.send_system_message(
                            prefixed_message("&cChỉ gõ &doffline &ctrong chat!"),
                            false,
                        );
                    }
                    send_prompt(player, online_mode);
                }
            }
            AuthStage::NeedRegister => {
                send_register_prompt(player);
            }
            AuthStage::NeedLogin => {
                send_login_prompt(player);
            }
            AuthStage::Authenticated => {}
        }
        let _ = event.set(ev);
    }
}

struct AuthCommandGuard;
impl EventHandler<PlayerCommandPreprocessEvent> for AuthCommandGuard {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerCommandPreprocessEvent>) {
        if PENDING_AUTH.load(Ordering::Relaxed) == 0 {
            return;
        }
        let Ok(mut ev) = event.get() else { return };
        let uuid = ev.player.get_id().to_string();
        let (stage, auth_mode) =
            with_state(|s| (session_stage(s, &uuid), s.settings.auth.mode));
        if stage == AuthStage::Authenticated || auth_mode == AuthMode::Off {
            return;
        }
        if auth_mode == AuthMode::Command && is_auth_command(&ev.command) {
            return;
        }

        let _ = server;
        ev.cancelled = true;
        let message = if auth_mode == AuthMode::Command {
            match stage {
                AuthStage::NeedRegister => {
                    "&cHãy dùng &f/register <mật khẩu> <xác nhận>&c để đăng ký!"
                }
                AuthStage::NeedLogin => {
                    "&cHãy dùng &f/login <mật khẩu>&c để đăng nhập!"
                }
                AuthStage::ChooseMode | AuthStage::Authenticated => {
                    "&cHãy hoàn tất xác thực bằng lệnh /register hoặc /login!"
                }
            }
        } else {
            match stage {
                AuthStage::ChooseMode => {
                    "&cHãy hoàn tất xác thực trong form hiển thị trên màn hình!"
                }
                AuthStage::NeedRegister => {
                    "&cHãy nhập mật khẩu vào form đăng ký đang hiển thị trên màn hình!"
                }
                AuthStage::NeedLogin => {
                    "&cHãy nhập mật khẩu vào form đăng nhập đang hiển thị trên màn hình!"
                }
                AuthStage::Authenticated => "",
            }
        };
        if !message.is_empty() {
            ev.player.send_system_message(prefixed_message(message), false);
        }
        let _ = event.set(ev);
    }
}

fn is_auth_command(raw: &str) -> bool {
    let trimmed = raw.trim().trim_start_matches('/');
    let name = trimmed.split_whitespace().next().unwrap_or_default();
    name.eq_ignore_ascii_case("register") || name.eq_ignore_ascii_case("login")
}

struct AuthInteractHandler;
impl EventHandler<PlayerInteractEvent> for AuthInteractHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerInteractEvent>) {
        if PENDING_AUTH.load(Ordering::Relaxed) == 0 {
            return;
        }
        let Ok(mut ev) = event.get() else { return };
        let uuid = ev.player.get_id().to_string();
        if is_pending_uuid(&uuid) {
            ev.cancelled = true;
            let _ = event.set(ev);
        }
    }
}

