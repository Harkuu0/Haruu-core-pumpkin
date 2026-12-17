use std::collections::HashMap;

use pumpkin_plugin_api::{
    EventPriority, ItemStack, ItemStackExt, Player, Screen, Server,
    command::{Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType},
    commands::CommandHandler,
    common::{BlockPos, ClickType, NbtTree},
    events::{EventHandler, EventRef, PacketReceivedEvent, PlayerJoinEvent},
    events_wit::ServerboundPacket,
    gui::Gui,
    java_packets::ServerboundPacket as JavaServerboundPacket,
    host::sounds::{Sound, SoundCategory},
    world,
};

use crate::{
    color::{legacy, prefixed_message},
    economy::{format_money, parse_money},
    shop_gui::gray_pane,
    state::{
        ActiveGui, AhBrowseState, AhSortMode, AuctionListing, PendingSignSearch, SerNbtTree,
        normalize_key, now_secs, parse_uuid, with_state,
    },
};


mod browse;
mod clicks;
mod commands;
mod rendering;

pub use browse::*;
pub use clicks::handle_ah_click;
pub use commands::{AhCommand, AhSearchCommand, AhSellCommand, SignSearchPacketHandler};
pub use rendering::*;

pub fn register_commands(context: &pumpkin_plugin_api::Context) -> impl std::future::Future<Output = ()> + '_ {
    async move {
        let ah = Command::new(&["ah".to_string(), "auction".to_string()], crate::i18n::translate("Mở Chợ Đấu Giá HaruuMC").as_str())
            .then(
                CommandNode::literal("sell").then(
                    CommandNode::argument("price", &ArgumentType::String(StringType::SingleWord))
                        .execute(AhSellCommand),
                ),
            )
            .then(
                CommandNode::literal("search").then(
                    CommandNode::argument("query", &ArgumentType::String(StringType::Greedy))
                        .execute(AhSearchCommand),
                ),
            )
            .execute(AhCommand);
        context.register_command(ah, "haruu.ah".to_string()).await;
    }
}

pub fn register_events(context: &pumpkin_plugin_api::Context) {
    context.register_event_handler::<PacketReceivedEvent, _>(
        SignSearchPacketHandler,
        EventPriority::Highest,
        true,
    );
    context.register_event_handler::<PlayerJoinEvent, _>(
        AhJoinReturnHandler,
        EventPriority::Normal,
        false,
    );
}

struct AhJoinReturnHandler;
impl EventHandler<PlayerJoinEvent> for AhJoinReturnHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        let Ok(ev) = event.get() else { return };
        deliver_expired_auction_returns(&ev.player).await;
    }
}

/// Returns items from expired/removed auctions to the seller when they are online.
pub async fn deliver_expired_auction_returns(player: &Player) {
    let uuid = player.get_id().to_string();
    let claims = with_state(|s| {
        let claims = s.auctions.expired_claims.remove(&uuid).unwrap_or_default();
        if !claims.is_empty() {
            s.save_auctions();
        }
        claims
    });
    if claims.is_empty() {
        return;
    }
    let count = claims.len();
    for listing in claims {
        let stack = ItemStack::from_nbt(&NbtTree::from(&listing.item_nbt))
            .unwrap_or_else(|| ItemStack::of(&listing.item_key, listing.count));
        player.get_inventory().give_item(stack, true).await;
    }
    player.send_system_message(
        prefixed_message(&format!(
            "&eĐã hoàn trả &f{count} &evật phẩm đấu giá đã hết hạn vào túi đồ của bạn."
        )),
        false,
    );
}

fn contains_query(haystack: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    if haystack.is_ascii() && needle_lower.is_ascii() {
        let hay = haystack.as_bytes();
        let needle = needle_lower.as_bytes();
        if hay.len() < needle.len() {
            return false;
        }
        hay.windows(needle.len()).any(|window| {
            window
                .iter()
                .zip(needle)
                .all(|(a, b)| a.eq_ignore_ascii_case(b))
        })
    } else {
        haystack.to_lowercase().contains(needle_lower)
    }
}

fn starts_query(haystack: &str, needle_lower: &str) -> bool {
    if haystack.is_ascii() && needle_lower.is_ascii() {
        haystack.len() >= needle_lower.len()
            && haystack.as_bytes()[..needle_lower.len()]
                .eq_ignore_ascii_case(needle_lower.as_bytes())
    } else {
        haystack.to_lowercase().starts_with(needle_lower)
    }
}

fn equals_query(haystack: &str, needle_lower: &str) -> bool {
    if haystack.is_ascii() && needle_lower.is_ascii() {
        haystack.eq_ignore_ascii_case(needle_lower)
    } else {
        haystack.to_lowercase() == needle_lower
    }
}

fn relevance_score(listing: &AuctionListing, query_lower: &str) -> u8 {
    let key_short = listing
        .item_key
        .strip_prefix("minecraft:")
        .unwrap_or(&listing.item_key);
    if equals_query(key_short, query_lower) || equals_query(&listing.display_name, query_lower) {
        3
    } else if starts_query(key_short, query_lower)
        || starts_query(&listing.display_name, query_lower)
    {
        2
    } else {
        1
    }
}

