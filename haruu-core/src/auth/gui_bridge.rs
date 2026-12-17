use super::*;
use super::crypto::*;
use super::world::release_from_login_world;

// -----------------------------------------------------------------------------
// GUI authentication completion
// -----------------------------------------------------------------------------

pub(crate) async fn complete_gui_register(player: &Player, server: &Server, password: &str, confirm: &str) {
    let uuid = player.get_id().to_string();
    let stage = with_state(|s| session_stage(s, &uuid));
    match stage {
        AuthStage::Authenticated => return,
        AuthStage::NeedRegister => {}
        _ => {
            kick_auth(player, "Phiên xác thực không hợp lệ, vui lòng vào lại server!").await;
            return;
        }
    }

    if password != confirm {
        kick_auth(player, "Mật khẩu xác nhận không khớp!").await;
        return;
    }
    let len = password.chars().count();
    if !(4..=32).contains(&len) || password.chars().any(char::is_whitespace) {
        kick_auth(player, "Mật khẩu phải dài 4-32 ký tự và không chứa khoảng trắng!").await;
        return;
    }

    let name = player.get_name();
    let key = name.to_lowercase();
    let salt = make_salt(&name);
    let hash = hash_password(password, &salt);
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
                stage: AuthStage::Authenticated,
            },
        );
        s.save_auth();
    });
    release_from_login_world(player, server).await;
    player.send_system_message(
        prefixed_message(&format!("&aĐăng ký thành công! Chào mừng &d{name}&a vào server.")),
        false,
    );
}

pub(crate) async fn complete_gui_login(player: &Player, server: &Server, password: &str) {
    let uuid = player.get_id().to_string();
    let stage = with_state(|s| session_stage(s, &uuid));
    match stage {
        AuthStage::Authenticated => return,
        AuthStage::NeedLogin => {}
        AuthStage::NeedRegister => {
            crate::auth_gui::open_auth_form(player, true).await;
            return;
        }
        AuthStage::ChooseMode => return,
    }

    let name = player.get_name();
    let key = name.to_lowercase();
    let record = with_state(|s| s.auth.players.get(&key).cloned());
    let Some(record) = record else {
        kick_auth(player, "Không tìm thấy tài khoản để đăng nhập!").await;
        return;
    };
    if record.password_hash.is_empty() {
        crate::auth_gui::open_auth_form(player, true).await;
        return;
    }
    let hash = hash_password(password, &record.salt);
    if !constant_time_eq(&hash, &record.password_hash) {
        kick_auth(player, "Sai mật khẩu!").await;
        return;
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
    release_from_login_world(player, server).await;
    player.send_system_message(
        prefixed_message(&format!("&aĐăng nhập thành công! Chào mừng &d{name}&a trở lại.")),
        false,
    );
}

