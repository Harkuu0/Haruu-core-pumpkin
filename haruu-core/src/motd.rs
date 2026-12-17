use pumpkin_plugin_api::{
    EventPriority, Server, TextComponent,
    events::{EventHandler, EventRef, ServerListPingEvent},
};

use crate::color::{gradient_component, legacy};

struct MotdHandler;

impl EventHandler<ServerListPingEvent> for MotdHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, ServerListPingEvent>) {
        let Ok(mut ev) = event.get() else { return };

        let title = gradient_component("HARUU MC", true);
        let separator = legacy(" &8| &d&lECO SWORD &f&l• &d&lNO CPVP");
        let newline = TextComponent::text("\n");
        let subtitle = legacy("&7» &fSinh Tồn Kinh Tế &8• &dPvP Công Bằng &8• &bKhông CPvP &7«");

        let line1 = title.add_child(separator);
        let motd = line1.add_child(newline).add_child(subtitle);
        ev.motd = motd;
        let _ = event.set(ev);
    }
}

pub fn register_events(context: &pumpkin_plugin_api::Context) {
    context.register_event_handler::<ServerListPingEvent, _>(
        MotdHandler,
        EventPriority::High,
        true,
    );
}
