use pumpkin_plugin_api::{
    EventPriority, Player,
    events::{BedrockFormResponseEvent, DialogClickActionEvent},
    player::{BedrockDisconnectReason, BedrockKickOptions, JavaKickOptions},
};

use crate::state::with_state;

mod events;
mod forms;
mod nbt;

use events::{AuthBedrockFormHandler, AuthDialogHandler};
use forms::{bedrock_form, dialog_payload};

pub(super) const SHOW_DIALOG_PLAY_ID: i32 = 144;
pub(super) const ACTION_REGISTER: &str = "haruu:auth_register";
pub(super) const ACTION_LOGIN: &str = "haruu:auth_login";

pub fn open_auth_form_later(player: &Player, register: bool, delay_ticks: u64) {
    let uuid = player.get_id().to_string();
    pumpkin_plugin_api::scheduler::schedule_delayed_task(delay_ticks, move |server| async move {
        if !crate::auth::is_pending_uuid(&uuid) {
            return;
        }
        let Some(player) = crate::state::parse_uuid(&uuid).and_then(|id| server.get_player_by_uuid(id)) else {
            return;
        };
        open_auth_form(&player, register).await;
    });
}

pub async fn open_auth_form(player: &Player, register: bool) {
    if let Some(java) = player.as_java() {
        java.send_raw_packet(SHOW_DIALOG_PLAY_ID, &dialog_payload(register));
        return;
    }
    if let Some(bedrock) = player.as_bedrock() {
        let form_id = bedrock.open_form(bedrock_form(register)).await;
        let uuid = player.get_id().to_string();
        with_state(|s| {
            s.auth_forms.insert(uuid, (form_id, register));
        });
    }
}

pub fn register_events(context: &pumpkin_plugin_api::Context) {
    context.register_event_handler::<DialogClickActionEvent, _>(
        AuthDialogHandler,
        EventPriority::Highest,
        true,
    );
    context.register_event_handler::<BedrockFormResponseEvent, _>(
        AuthBedrockFormHandler,
        EventPriority::Normal,
        false,
    );
}


pub async fn kick_player(player: &Player, reason: &str) {
    let reason = crate::i18n::translate(reason);
    if let Some(java) = player.as_java() {
        java.kick(JavaKickOptions::new(crate::color::prefixed_message(&reason)))
            .await;
    } else if let Some(bedrock) = player.as_bedrock() {
        bedrock
            .kick(BedrockKickOptions::new(
                BedrockDisconnectReason::Kicked,
                format!("[HaruuMC] {reason}"),
            ))
            .await;
    }
}
