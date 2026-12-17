use std::sync::Arc;

use pumpkin_plugin_api::{
    Context, EventPriority, Server,
    events::{EventHandler, EventRef, InventoryClickEvent, InventoryCloseEvent, InventoryDragEvent},
    inventory::Inventory,
    scheduler,
};

use crate::{
    ah_gui, auth, sell_gui, shop_gui,
    state::{self, ActiveGui, with_state},
};

struct GuiClickDispatcher;
impl EventHandler<InventoryClickEvent> for GuiClickDispatcher {
    async fn handle(&self, server: Server, event: EventRef<'_, InventoryClickEvent>) {
        let Ok(mut ev) = event.get() else { return };
        let uuid = ev.player.get_id().to_string();
        if auth::is_pending_uuid(&uuid) {
            ev.cancelled = true;
            let _ = event.set(ev);
            return;
        }

        // Peek current GUI state synchronously; cancel read-only GUIs before dispatching
        enum GuiDispatch {
            None,
            SellBox(Arc<Inventory>),
            ReadOnly(ActiveGui),
        }

        let dispatch = with_state(|s| match s.active_guis.get(&uuid) {
            None => GuiDispatch::None,
            Some(ActiveGui::SellBox { inventory }) => GuiDispatch::SellBox(Arc::clone(inventory)),
            Some(ActiveGui::ShopMain) => GuiDispatch::ReadOnly(ActiveGui::ShopMain),
            Some(ActiveGui::ShopCategory { category_id }) => {
                GuiDispatch::ReadOnly(ActiveGui::ShopCategory {
                    category_id: category_id.clone(),
                })
            }
            Some(ActiveGui::ShopConfirm { category_id, item }) => {
                GuiDispatch::ReadOnly(ActiveGui::ShopConfirm {
                    category_id: category_id.clone(),
                    item: item.clone(),
                })
            }
            Some(ActiveGui::AhMain {
                page,
                sort,
                query,
                slot_listings,
            }) => GuiDispatch::ReadOnly(ActiveGui::AhMain {
                page: *page,
                sort: *sort,
                query: query.clone(),
                slot_listings: slot_listings.clone(),
            }),
            Some(ActiveGui::AhConfirm {
                listing_id,
                return_state,
            }) => GuiDispatch::ReadOnly(ActiveGui::AhConfirm {
                listing_id: *listing_id,
                return_state: return_state.clone(),
            }),
            Some(ActiveGui::AhMyListings {
                page,
                slot_listings,
                return_state,
            }) => GuiDispatch::ReadOnly(ActiveGui::AhMyListings {
                page: *page,
                slot_listings: slot_listings.clone(),
                return_state: return_state.clone(),
            }),
        });

        match dispatch {
            GuiDispatch::None => {}
            GuiDispatch::SellBox(inv) => {
                let raw_slot = ev.raw_slot;
                let click_type = ev.click_type;
                let is_shift = matches!(
                    click_type,
                    pumpkin_plugin_api::common::ClickType::ShiftLeft
                        | pumpkin_plugin_api::common::ClickType::ShiftRight
                );
                let is_bottom_bar = raw_slot >= sell_gui::SELL_GUI_CONTENT_SLOTS as i16
                    && raw_slot <= sell_gui::SELL_GUI_CONFIRM_SLOT as i16;
                // Block shift-clicking from the player inventory into the GUI (it could land on
                // protected separator/confirm slots) and block interaction with the bottom bar.
                if is_bottom_bar || (is_shift && raw_slot >= sell_gui::SELL_GUI_CONTENT_SLOTS as i16 + 9) {
                    ev.cancelled = true;
                    let _ = event.set(ev);
                    let Ok(ev2) = event.get() else { return };
                    if raw_slot == sell_gui::SELL_GUI_CONFIRM_SLOT as i16 {
                        sell_gui::confirm_sell_box(&ev2.player, &inv).await;
                    }
                } else {
                    // Schedule a 1-tick post-click refresh of Slot 53 ("Click to Confirm")
                    let uuid_task = uuid.clone();
                    scheduler::schedule_delayed_task(1, move |srv| async move {
                        let inv_opt = with_state(|s| match s.active_guis.get(&uuid_task) {
                            Some(ActiveGui::SellBox { inventory }) => Some(Arc::clone(inventory)),
                            _ => None,
                        });
                        if let Some(inv_ref) = inv_opt
                            && let Some(player_uuid) = state::parse_uuid(&uuid_task)
                            && let Some(player) = srv.get_player_by_uuid(player_uuid)
                        {
                            sell_gui::refresh_confirm_button(&player, &inv_ref).await;
                        }
                    });
                }
            }
            GuiDispatch::ReadOnly(gui_state) => {
                ev.cancelled = true;
                let raw_slot = ev.raw_slot;
                let click_type = ev.click_type;
                let _ = event.set(ev);
                let Ok(ev2) = event.get() else { return };
                let player = ev2.player;

                // Only handle clicks inside the top virtual container (raw_slot >= 0 and < container size)
                let top_size: i16 = match &gui_state {
                    ActiveGui::ShopMain | ActiveGui::ShopCategory { .. } => 27,
                    ActiveGui::ShopConfirm { .. } | ActiveGui::AhConfirm { .. } => 9,
                    ActiveGui::AhMain { .. } | ActiveGui::AhMyListings { .. } => 54,
                    ActiveGui::SellBox { .. } => 54,
                };
                if raw_slot < 0 || raw_slot >= top_size {
                    return;
                }

                match gui_state {
                    ActiveGui::ShopMain
                    | ActiveGui::ShopCategory { .. }
                    | ActiveGui::ShopConfirm { .. } => {
                        shop_gui::handle_shop_click(&player, raw_slot, click_type, gui_state).await;
                    }
                    ActiveGui::AhMain { .. }
                    | ActiveGui::AhConfirm { .. }
                    | ActiveGui::AhMyListings { .. } => {
                        ah_gui::handle_ah_click(&player, &server, raw_slot, click_type, gui_state)
                            .await;
                    }
                    ActiveGui::SellBox { .. } => {}
                }
            }
        }
    }
}

struct GuiDragDispatcher;
impl EventHandler<InventoryDragEvent> for GuiDragDispatcher {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryDragEvent>) {
        let Ok(mut ev) = event.get() else { return };
        let uuid = ev.player.get_id().to_string();
        if auth::is_pending_uuid(&uuid) {
            ev.cancelled = true;
            let _ = event.set(ev);
            return;
        }
        enum DragDispatch {
            None,
            Block,
            SellBox,
        }
        let dispatch = with_state(|s| match s.active_guis.get(&uuid) {
            None => DragDispatch::None,
            Some(ActiveGui::SellBox { .. }) => DragDispatch::SellBox,
            Some(_) => DragDispatch::Block,
        });
        match dispatch {
            DragDispatch::None => {}
            DragDispatch::Block => {
                ev.cancelled = true;
                let _ = event.set(ev);
            }
            DragDispatch::SellBox => {
                // Dragging inside the Sell Menu is allowed; refresh the confirm button next tick.
                let uuid_task = uuid.clone();
                scheduler::schedule_delayed_task(1, move |srv| async move {
                    let inv_opt = with_state(|s| match s.active_guis.get(&uuid_task) {
                        Some(ActiveGui::SellBox { inventory }) => Some(Arc::clone(inventory)),
                        _ => None,
                    });
                    if let Some(inv_ref) = inv_opt
                        && let Some(player_uuid) = state::parse_uuid(&uuid_task)
                        && let Some(player) = srv.get_player_by_uuid(player_uuid)
                    {
                        sell_gui::refresh_confirm_button(&player, &inv_ref).await;
                    }
                });
            }
        }
    }
}

struct GuiCloseDispatcher;
impl EventHandler<InventoryCloseEvent> for GuiCloseDispatcher {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryCloseEvent>) {
        let Ok(ev) = event.get() else { return };
        let uuid = ev.player.get_id().to_string();
        let removed = with_state(|s| s.active_guis.remove(&uuid));
        if let Some(ActiveGui::SellBox { inventory }) = removed {
            sell_gui::handle_sell_box_close(&ev.player, &inventory).await;
        }
    }
}


pub fn register_events(context: &Context) {
    context.register_event_handler::<InventoryClickEvent, _>(
        GuiClickDispatcher,
        EventPriority::Highest,
        true,
    );
    context.register_event_handler::<InventoryDragEvent, _>(
        GuiDragDispatcher,
        EventPriority::Highest,
        true,
    );
    context.register_event_handler::<InventoryCloseEvent, _>(
        GuiCloseDispatcher,
        EventPriority::Lowest,
        false,
    );
}
