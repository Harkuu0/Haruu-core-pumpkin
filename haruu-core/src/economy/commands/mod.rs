use super::*;

mod admin;
mod basic;
mod bounty;
mod withdraw;

use admin::*;
use basic::*;
use bounty::*;
use withdraw::*;

pub fn register_commands(context: &pumpkin_plugin_api::Context) -> impl std::future::Future<Output = ()> + '_ {
    async move {
        let bal = Command::new(
            &["bal".to_string(), "balance".to_string()],
            crate::i18n::translate("Xem số dư tài khoản").as_str(),
        )
        .then(
            CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                .execute(BalanceOtherCommand),
        )
        .execute(BalanceSelfCommand);
        context.register_command(bal, "haruu.economy.balance".to_string()).await;

        let pay = Command::new(&["pay".to_string()], crate::i18n::translate("Chuyển tiền cho người chơi khác").as_str()).then(
            CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord)).then(
                CommandNode::argument("amount", &ArgumentType::String(StringType::SingleWord))
                    .execute(PayCommand),
            ),
        );
        context.register_command(pay, "haruu.economy.pay".to_string()).await;

        let baltop = Command::new(&["baltop".to_string()], crate::i18n::translate("Bảng xếp hạng đại gia").as_str())
            .then(
                CommandNode::argument("page", &ArgumentType::String(StringType::SingleWord))
                    .execute(BaltopCommand),
            )
            .execute(BaltopCommand);
        context.register_command(baltop, "haruu.economy.baltop".to_string()).await;

        let bounty = Command::new(&["bounty".to_string()], crate::i18n::translate("Treo thưởng truy nã người chơi").as_str()).then(
            CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord)).then(
                CommandNode::argument("amount", &ArgumentType::String(StringType::SingleWord))
                    .execute(BountyPlaceCommand),
            ),
        );
        context.register_command(bounty, "haruu.economy.bounty".to_string()).await;

        let bounties = Command::new(&["bounties".to_string()], crate::i18n::translate("Xem danh sách truy nã").as_str())
            .then(
                CommandNode::argument("page", &ArgumentType::String(StringType::SingleWord))
                    .execute(BountiesCommand),
            )
            .execute(BountiesCommand);
        context.register_command(bounties, "haruu.economy.bounties".to_string()).await;

        let withdraw = Command::new(&["withdraw".to_string()], crate::i18n::translate("Rút tiền thành tờ séc").as_str()).then(
            CommandNode::argument("amount", &ArgumentType::String(StringType::SingleWord))
                .execute(WithdrawCommand),
        );
        context.register_command(withdraw, "haruu.economy.withdraw".to_string()).await;

        let eco = Command::new(&["eco".to_string()], crate::i18n::translate("Quản trị kinh tế (Admin)").as_str())
            .then(
                CommandNode::literal("give").then(
                    CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                        .then(
                            CommandNode::argument("amount", &ArgumentType::String(StringType::SingleWord))
                                .execute(EcoAdminCommand { action: EcoAction::Give }),
                        ),
                ),
            )
            .then(
                CommandNode::literal("take").then(
                    CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                        .then(
                            CommandNode::argument("amount", &ArgumentType::String(StringType::SingleWord))
                                .execute(EcoAdminCommand { action: EcoAction::Take }),
                        ),
                ),
            )
            .then(
                CommandNode::literal("set").then(
                    CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                        .then(
                            CommandNode::argument("amount", &ArgumentType::String(StringType::SingleWord))
                                .execute(EcoAdminCommand { action: EcoAction::Set }),
                        ),
                ),
            )
            .then(
                CommandNode::literal("reset").then(
                    CommandNode::argument("player", &ArgumentType::String(StringType::SingleWord))
                        .execute(EcoAdminCommand { action: EcoAction::Reset }),
                ),
            );
        context.register_command(eco, "haruu.admin.eco".to_string()).await;
    }
}
