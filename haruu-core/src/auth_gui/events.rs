use pumpkin_plugin_api::{
    events::{BedrockFormResponseEvent, DialogClickActionEvent, EventHandler, EventRef},
    forms::FormResponse,
};

use crate::{auth, state::with_state};

use super::nbt::parse_compound_strings;
use super::{ACTION_LOGIN, ACTION_REGISTER, open_auth_form};

pub(super) struct AuthDialogHandler;
impl EventHandler<DialogClickActionEvent> for AuthDialogHandler {
    async fn handle(&self, server: pumpkin_plugin_api::Server, event: EventRef<'_, DialogClickActionEvent>) {
        let Ok(mut ev) = event.get() else { return };
        let register = match ev.id.as_str() {
            ACTION_REGISTER => true,
            ACTION_LOGIN => false,
            _ => return,
        };
        ev.cancelled = true;

        let Some(payload) = ev.payload.clone() else {
            auth::kick_auth(&ev.player, "Dữ liệu xác thực không hợp lệ!").await;
            let _ = event.set(ev);
            return;
        };

        let fields = parse_compound_strings(&payload).unwrap_or_default();
        let password = fields.get("password").cloned().unwrap_or_default();
        if register {
            let confirm = fields.get("confirm").cloned().unwrap_or_default();
            auth::complete_gui_register(&ev.player, &server, &password, &confirm).await;
        } else {
            auth::complete_gui_login(&ev.player, &server, &password).await;
        }
        let _ = event.set(ev);
    }
}

pub(super) struct AuthBedrockFormHandler;
impl EventHandler<BedrockFormResponseEvent> for AuthBedrockFormHandler {
    async fn handle(
        &self,
        server: pumpkin_plugin_api::Server,
        event: EventRef<'_, BedrockFormResponseEvent>,
    ) {
        let Ok(ev) = event.get() else { return };
        let uuid = ev.player.get_id().to_string();
        let kind = with_state(|s| match s.auth_forms.get(&uuid) {
            Some((id, register)) if *id == ev.form_id => {
                let register = *register;
                s.auth_forms.remove(&uuid);
                Some(register)
            }
            _ => None,
        });
        let Some(register) = kind else { return };

        match FormResponse::parse(ev.response_data.clone()) {
            FormResponse::Custom(values) => {
                let password = values
                    .first()
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                if register {
                    let confirm = values
                        .get(1)
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    auth::complete_gui_register(&ev.player, &server, &password, &confirm).await;
                } else {
                    auth::complete_gui_login(&ev.player, &server, &password).await;
                }
            }
            _ => {
                open_auth_form(&ev.player, register).await;
            }
        }
    }
}

