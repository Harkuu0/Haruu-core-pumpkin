use pumpkin_plugin_api::{
    EventPriority, Player, Server,
    events::{EventHandler, EventRef, PlayerLeaveEvent},
    scheduler,
    scoreboard::{BedrockDisplaySlot, BedrockSortOrder, DisplaySlot, NumberFormat, RenderType},
};

use crate::{
    color::{haruumc_title, legacy, tablist_header},
    economy::format_money,
    state::{HudPlayerState, with_state},
};

const OBJECTIVE_NAME: &str = "haruu_hud";

pub fn start_hud_task() {
    scheduler::schedule_repeating_task(20, 20, |server| async move {
        update_all_huds(&server).await;
    });
}

pub fn register_events(context: &pumpkin_plugin_api::Context) {
    context.register_event_handler::<PlayerLeaveEvent, _>(
        HudLeaveHandler,
        EventPriority::Monitor,
        false,
    );
}

pub struct HudLeaveHandler;
impl EventHandler<PlayerLeaveEvent> for HudLeaveHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(ev) = event.get() else { return };
        let uuid = ev.player.get_id().to_string();
        with_state(|s| {
            s.hud_states.remove(&uuid);
        });
    }
}

async fn update_all_huds(server: &Server) {
    let players = server.get_all_players();
    if players.is_empty() {
        return;
    }

    let online = server.get_player_count();
    let tps = server.get_tps().clamp(0.0, 20.0);

    for player in players {
        update_player_hud(&player, online, tps).await;
    }
}

pub async fn update_player_hud(player: &Player, online: u32, tps: f64) {
    let uuid = player.get_id().to_string();
    let name = player.get_name();
    let ping = player.get_ping();

    let (balance, kills, bounty) = with_state(|s| {
        let acc = s.ensure_account(&uuid, &name);
        (acc.balance, acc.kills, acc.bounty)
    });

    let bal_str = format_money(balance);
    let bounty_str = format_money(bounty);

    // 1. Update Tablist Header & Footer
    let footer_str = format!(
        "\n&7Online: &b{online} &8| &7TPS: &a{tps:.1} &8| &7Ping: &e{ping}ms\n&7Số dư: &a${bal_str} &8| &dharuumc.vn"
    );
    player.set_tab_list_header_footer(&tablist_header(), &legacy(&footer_str));

    // 2. Build DonutSMP-style sidebar lines (top to bottom)
    // Unique legacy-colored keys so score entries never collide
    let lines = vec![
        "&8&m----------------".to_string(),
        format!("&fNgười chơi: &d{name}"),
        format!("&fTiền: &a${bal_str}"),
        format!("&fHạ gục: &e{kills}"),
        format!("&fTruy nã: &c${bounty_str}"),
        "&r ".to_string(),
        format!("&fOnline: &b{online}"),
        format!("&fTPS: &a{tps:.1} &8| &fPing: &e{ping}ms"),
        "&r  ".to_string(),
        "&dharuumc.vn".to_string(),
    ];

    let (initialized, prev_lines) = with_state(|s| {
        let state = s
            .hud_states
            .entry(uuid.clone())
            .or_insert_with(|| HudPlayerState {
                initialized: false,
                objective_name: OBJECTIVE_NAME.to_string(),
                prev_lines: Vec::new(),
            });
        let init = state.initialized;
        let prev = state.prev_lines.clone();
        state.initialized = true;
        state.prev_lines = lines.clone();
        (init, prev)
    });

    // Convert lines to rendered plain strings for score keys (Minecraft entity-name max 40-32767 chars)
    let rendered_keys: Vec<String> = lines.iter().map(|l| to_section_color(l)).collect();
    let prev_keys: Vec<String> = prev_lines.iter().map(|l| to_section_color(l)).collect();

    if let Some(java) = player.as_java() {
        let sb = java.get_scoreboard();
        if !initialized || !sb.has_objective(OBJECTIVE_NAME) {
            sb.add_objective(
                OBJECTIVE_NAME,
                &haruumc_title(),
                RenderType::Integer,
                Some(&NumberFormat::Blank),
            );
            sb.set_display_slot(DisplaySlot::Sidebar, OBJECTIVE_NAME);
        }

        // Remove stale lines that changed or disappeared
        for old_key in &prev_keys {
            if !rendered_keys.contains(old_key) {
                sb.remove_score(old_key, OBJECTIVE_NAME);
            }
        }

        let total = rendered_keys.len() as i32;
        for (idx, key) in rendered_keys.iter().enumerate() {
            let score_val = total - idx as i32;
            sb.update_score(key, OBJECTIVE_NAME, score_val, Some(&NumberFormat::Blank));
        }
    } else if let Some(bedrock) = player.as_bedrock() {
        let sb = bedrock.get_scoreboard();
        if !initialized || !sb.has_objective(OBJECTIVE_NAME) {
            sb.add_objective(OBJECTIVE_NAME, "HARUUMC", BedrockSortOrder::Descending);
            sb.set_display_slot(BedrockDisplaySlot::Sidebar, OBJECTIVE_NAME);
        }
        for old_key in &prev_keys {
            if !rendered_keys.contains(old_key) {
                sb.remove_score(old_key, OBJECTIVE_NAME);
            }
        }
        let total = rendered_keys.len() as i32;
        for (idx, key) in rendered_keys.iter().enumerate() {
            let score_val = total - idx as i32;
            sb.update_score(key, OBJECTIVE_NAME, score_val);
        }
    }
}

#[must_use]
fn to_section_color(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&'
            && let Some(&next) = chars.peek()
            && matches!(
                next.to_ascii_lowercase(),
                '0'..='9' | 'a'..='f' | 'k'..='o' | 'r'
            )
        {
            out.push('§');
            out.push(chars.next().unwrap_or(next));
            continue;
        }
        out.push(c);
    }
    out
}
