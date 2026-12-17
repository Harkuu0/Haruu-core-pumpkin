use std::{
    sync::Mutex,
    time::Instant,
};

use pumpkin_plugin_api::{
    EventPriority, Player, Server,
    events::{EventHandler, EventRef, PlayerLeaveEvent, ServerTickStartEvent},
    scheduler,
    scoreboard::{BedrockDisplaySlot, BedrockSortOrder, DisplaySlot, NumberFormat, RenderType},
};

use crate::{
    color::legacy,
    economy::format_money,
    settings::{HudSettings, render_template},
    state::{HudPlayerState, with_state},
};

const OBJECTIVE_NAME: &str = "haruu_hud";

struct TpsTracker {
    window_start: Option<Instant>,
    ticks: u32,
    tps: f64,
}

static TPS_TRACKER: Mutex<TpsTracker> = Mutex::new(TpsTracker {
    window_start: None,
    ticks: 0,
    tps: 20.0,
});

struct TickTrackerHandler;
impl EventHandler<ServerTickStartEvent> for TickTrackerHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, ServerTickStartEvent>) {
        let Ok(_ev) = event.get() else { return };
        let now = Instant::now();
        let mut tracker = TPS_TRACKER
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(start) = tracker.window_start {
            tracker.ticks += 1;
            let elapsed = now.duration_since(start).as_secs_f64();
            if tracker.ticks >= 20 && elapsed > 0.0 {
                tracker.tps = (f64::from(tracker.ticks) / elapsed).clamp(0.0, 20.0);
                tracker.window_start = Some(now);
                tracker.ticks = 0;
            }
        } else {
            tracker.window_start = Some(now);
            tracker.ticks = 0;
        }
    }
}

pub fn start_hud_task() {
    scheduler::schedule_repeating_task(20, 20, |server| async move {
        update_all_huds(&server).await;
    });
}

pub fn register_events(context: &pumpkin_plugin_api::Context) {
    context.register_event_handler::<PlayerLeaveEvent, _>(
        HudLeaveHandler,
        EventPriority::Lowest,
        false,
    );
    context.register_event_handler::<ServerTickStartEvent, _>(
        TickTrackerHandler,
        EventPriority::Lowest,
        false,
    );
}


mod render;

use render::update_all_huds;

pub use render::HudLeaveHandler;
