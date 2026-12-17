use super::*;

mod chat;
mod manage;
mod membership;

use chat::*;
use manage::*;
use membership::*;

pub fn register_commands(
    context: &pumpkin_plugin_api::Context,
) -> impl std::future::Future<Output = ()> + '_ {
    async move {
        let team = Command::new(
            &["team".to_string(), "clan".to_string(), "party".to_string()],
            crate::i18n::translate("Quản lý clan/team").as_str(),
        )
        .execute(TeamCommand)
        .then(
            CommandNode::literal("create").then(
                CommandNode::argument("name", &ArgumentType::String(StringType::SingleWord))
                    .execute(TeamCreateCommand),
            ),
        )
        .then(
            CommandNode::literal("invite").then(
                CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                    .execute(TeamInviteCommand),
            ),
        )
        .then(
            CommandNode::literal("join").then(
                CommandNode::argument("name", &ArgumentType::String(StringType::SingleWord))
                    .execute(TeamJoinCommand),
            ),
        )
        .then(CommandNode::literal("leave").execute(TeamLeaveCommand))
        .then(
            CommandNode::literal("kick").then(
                CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                    .execute(TeamKickCommand),
            ),
        )
        .then(CommandNode::literal("disband").execute(TeamDisbandCommand))
        .then(
            CommandNode::literal("chat").then(
                CommandNode::argument("message", &ArgumentType::String(StringType::Greedy))
                    .execute(TeamChatCommand),
            ),
        )
        .then(CommandNode::literal("info").execute(TeamCommand))
        .then(
            CommandNode::literal("ff").then(
                CommandNode::argument("mode", &ArgumentType::String(StringType::SingleWord))
                    .execute(TeamFfCommand),
            ),
        );
        context
            .register_command(team, "haruu.team".to_string())
            .await;
    }
}
