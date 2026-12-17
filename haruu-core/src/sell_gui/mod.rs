use std::sync::Arc;

use pumpkin_plugin_api::{
    ItemStack, ItemStackExt, Player, Screen,
    command::{Command, CommandError, CommandNode, CommandSender, ConsumedArgs},
    commands::CommandHandler,
    gui::Gui,
    inventory::Inventory,
    host::sounds::{Sound, SoundCategory},
};

use crate::{
    ah_gui::pretty_item_name,
    color::{legacy, prefixed_message},
    economy::format_money,
    shop_gui::gray_pane,
    state::{ActiveGui, normalize_key, with_state},
};

pub const SELL_GUI_CONTENT_SLOTS: u32 = 45;
pub const SELL_GUI_CONFIRM_SLOT: u32 = 53;


mod commands;
mod ui;

pub use commands::{SellAllCommand, SellCommand, SellHandCommand, register_commands};
pub use ui::{confirm_sell_box, handle_sell_box_close, open_sell_gui, refresh_confirm_button};
