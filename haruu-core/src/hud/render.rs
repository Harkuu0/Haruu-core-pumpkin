use super::*;

use crate::i18n::translate;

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

pub(super) async fn update_all_huds(server: &Server) {
    let players = server.get_all_players();
    if players.is_empty() {
        return;
    }
    let hud_settings = with_state(|s| s.settings.hud.clone());
    if !hud_settings.enabled {
        return;
    }

    let online = server.get_player_count();
    let tracked_tps = TPS_TRACKER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .tps;
    let server_tps = server.get_tps();
    let tps = if tracked_tps.is_finite() && tracked_tps > 0.0 {
        tracked_tps.clamp(0.0, 20.0)
    } else if server_tps.is_finite() && server_tps > 0.0 {
        server_tps.clamp(0.0, 20.0)
    } else {
        20.0
    };
    let tps_color: &'static str = if tps >= 18.0 {
        "&a"
    } else if tps >= 15.0 {
        "&e"
    } else {
        "&c"
    };
    let tps_text = format!("{tps:.1}");

    for player in players {
        update_player_hud(&player, online, &tps_text, tps_color, &hud_settings).await;
    }
}

struct HudUpdate {
    initialized: bool,
    rendered_keys: Vec<String>,
    prev_keys: Vec<String>,
    tab_name: String,
    header_str: String,
    footer_str: String,
    title_str: String,
    changed_lines: bool,
    changed_tab: bool,
    changed_header: bool,
    changed_footer: bool,
    changed_title: bool,
    changed_order: bool,
    rank_priority: i32,
}

fn objective_missing(player: &Player) -> bool {
    if let Some(java) = player.as_java() {
        !java.get_scoreboard().has_objective(OBJECTIVE_NAME)
    } else if let Some(bedrock) = player.as_bedrock() {
        !bedrock.get_scoreboard().has_objective(OBJECTIVE_NAME)
    } else {
        false
    }
}

async fn update_player_hud(
    player: &Player,
    online: u32,
    tps_text: &str,
    tps_color: &'static str,
    hud: &HudSettings,
) {
    let uuid = player.get_id().to_string();
    let name = player.get_name();
    let ping = player.get_ping();
    let missing_objective = objective_missing(player);

    let update = with_state(|s| {
        let settings_version = s.settings_version;
        let (balance, kills, deaths, bounty) = {
            let acc = s.ensure_account(&uuid, &name);
            (acc.balance, acc.kills, acc.deaths, acc.bounty)
        };
        let rank_prefix = s.ranks.prefix_for(&uuid);
        let team_tag = s.teams.tag_for(&uuid);
        let rank_priority = s.ranks.priority_for(&uuid);

        let state = s
            .hud_states
            .entry(uuid.clone())
            .or_insert_with(|| HudPlayerState {
                initialized: false,
                objective_name: OBJECTIVE_NAME.to_string(),
                prev_lines: Vec::new(),
                last_tab_name: String::new(),
                last_footer: String::new(),
                last_tab_order: i32::MIN,
                last_name: String::new(),
                last_rank_prefix: String::new(),
                last_team_tag: String::new(),
                last_balance: f64::NAN,
                last_kills: u64::MAX,
                last_deaths: u64::MAX,
                last_bounty: f64::NAN,
                last_online: u32::MAX,
                last_tps_text: String::new(),
                last_tps_color: "",
                last_ping: u32::MAX,
                last_header: String::new(),
                last_title: String::new(),
                last_settings_version: u64::MAX,
            });

        let inputs_changed = !state.initialized
            || state.last_name != name
            || state.last_rank_prefix != rank_prefix
            || state.last_team_tag != team_tag
            || state.last_balance != balance
            || state.last_kills != kills
            || state.last_deaths != deaths
            || state.last_bounty != bounty
            || state.last_online != online
            || state.last_tps_text != tps_text
            || state.last_tps_color != tps_color
            || state.last_ping != ping
            || state.last_settings_version != settings_version;
        if !inputs_changed && !missing_objective {
            return None;
        }

        state.last_name.clone_from(&name);
        state.last_rank_prefix.clone_from(&rank_prefix);
        state.last_team_tag.clone_from(&team_tag);
        state.last_balance = balance;
        state.last_kills = kills;
        state.last_deaths = deaths;
        state.last_bounty = bounty;
        state.last_online = online;
        state.last_tps_text.clear();
        state.last_tps_text.push_str(tps_text);
        state.last_tps_color = tps_color;
        state.last_ping = ping;
        state.last_settings_version = settings_version;

        let bal_str = format_money(balance);
        let bounty_str = format_money(bounty);
        let ping_label = if ping == 0 {
            "--".to_string()
        } else {
            format!("{ping}ms")
        };
        let ping_color = if ping == 0 {
            "&7"
        } else if ping <= 80 {
            "&a"
        } else if ping <= 150 {
            "&e"
        } else {
            "&c"
        };
        let online_str = online.to_string();
        let kills_str = kills.to_string();
        let deaths_str = deaths.to_string();
        let values: [(&str, &str); 13] = [
            ("name", name.as_str()),
            ("player", name.as_str()),
            ("rank", rank_prefix.as_str()),
            ("team", team_tag.as_str()),
            ("balance", bal_str.as_str()),
            ("bounty", bounty_str.as_str()),
            ("kills", kills_str.as_str()),
            ("deaths", deaths_str.as_str()),
            ("online", online_str.as_str()),
            ("tps", tps_text),
            ("tps_color", tps_color),
            ("ping", ping_label.as_str()),
            ("ping_color", ping_color),
        ];

        let tab_name = translate(&render_template(&hud.tab.name, &values));
        let footer_str = translate(&render_template(&hud.tab.footer, &values));
        let title_str = translate(&render_template(&hud.title, &values));
        let header_title = translate(&render_template(&hud.tab.header_title, &values));
        let header_subtitle = translate(&render_template(&hud.tab.header_subtitle, &values));
        let header_str = if header_subtitle.is_empty() {
            header_title
        } else {
            format!("{header_title}\n{header_subtitle}")
        };
        let lines: Vec<String> = hud
            .scoreboard
            .lines
            .iter()
            .map(|line| translate(&render_template(line, &values)))
            .collect();
        let rendered_keys: Vec<String> = lines.iter().map(|l| to_section_color(l)).collect();
        let rendered_tab_name = to_section_color(&tab_name);
        let rendered_header = to_section_color(&header_str);
        let rendered_footer = to_section_color(&footer_str);
        let rendered_title = to_section_color(&title_str);

        let init = state.initialized;
        let changed_tab = !init || state.last_tab_name != rendered_tab_name;
        let changed_header = !init || state.last_header != rendered_header;
        let changed_footer = !init || state.last_footer != rendered_footer;
        let changed_title = !init || state.last_title != rendered_title;
        let changed_order = !init || state.last_tab_order != rank_priority;
        let changed_lines = !init || state.prev_lines != rendered_keys;
        let prev_keys = if changed_lines {
            std::mem::replace(&mut state.prev_lines, rendered_keys.clone())
        } else {
            Vec::new()
        };
        if changed_tab {
            state.last_tab_name = rendered_tab_name;
        }
        if changed_header {
            state.last_header = rendered_header;
        }
        if changed_footer {
            state.last_footer = rendered_footer;
        }
        if changed_title {
            state.last_title = rendered_title;
        }
        if changed_order {
            state.last_tab_order = rank_priority;
        }
        state.initialized = true;

        Some(HudUpdate {
            initialized: init,
            rendered_keys,
            prev_keys,
            tab_name,
            header_str,
            footer_str,
            title_str,
            changed_lines,
            changed_tab,
            changed_header,
            changed_footer,
            changed_title,
            changed_order,
            rank_priority,
        })
    });

    let Some(update) = update else { return; };

    if update.changed_tab {
        player.set_tab_list_name(Some(legacy(&update.tab_name)));
    }
    if update.changed_order {
        player.set_tab_list_order(update.rank_priority);
    }
    if update.changed_header || update.changed_footer {
        player.set_tab_list_header_footer(
            legacy(&update.header_str),
            legacy(&update.footer_str),
        );
    }

    if let Some(java) = player.as_java() {
        let sb = java.get_scoreboard();
        let needs_objective = !update.initialized || missing_objective;
        if needs_objective {
            sb.add_objective(
                OBJECTIVE_NAME,
                legacy(&update.title_str),
                RenderType::Integer,
                Some(NumberFormat::Blank),
            );
        } else if update.changed_title {
            sb.update_objective(
                OBJECTIVE_NAME,
                legacy(&update.title_str),
                RenderType::Integer,
                Some(NumberFormat::Blank),
            );
        }
        if needs_objective || update.changed_lines {
            sb.set_display_slot(DisplaySlot::Sidebar, OBJECTIVE_NAME);
            for old_key in &update.prev_keys {
                if !update.rendered_keys.contains(old_key) {
                    sb.remove_score(old_key, OBJECTIVE_NAME);
                }
            }
            let total = update.rendered_keys.len() as i32;
            let update_all = needs_objective || update.prev_keys.len() != update.rendered_keys.len();
            for (idx, key) in update.rendered_keys.iter().enumerate() {
                if update_all || update.prev_keys.get(idx) != Some(key) {
                    sb.update_score(
                        key,
                        OBJECTIVE_NAME,
                        total - idx as i32,
                        Some(NumberFormat::Blank),
                    );
                }
            }
        }
    } else if let Some(bedrock) = player.as_bedrock() {
        let sb = bedrock.get_scoreboard();
        let needs_objective = !update.initialized || missing_objective;
        if needs_objective {
            sb.add_objective(
                OBJECTIVE_NAME,
                update.title_str.as_str(),
                BedrockSortOrder::Descending,
            );
        } else if update.changed_title {
            sb.update_objective(
                OBJECTIVE_NAME,
                update.title_str.as_str(),
                BedrockSortOrder::Descending,
            );
        }
        if needs_objective || update.changed_lines {
            sb.set_display_slot(BedrockDisplaySlot::Sidebar, OBJECTIVE_NAME);
            for old_key in &update.prev_keys {
                if !update.rendered_keys.contains(old_key) {
                    sb.remove_score(old_key, OBJECTIVE_NAME);
                }
            }
            let total = update.rendered_keys.len() as i32;
            let update_all = needs_objective || update.prev_keys.len() != update.rendered_keys.len();
            for (idx, key) in update.rendered_keys.iter().enumerate() {
                if update_all || update.prev_keys.get(idx) != Some(key) {
                    sb.update_score(key, OBJECTIVE_NAME, total - idx as i32);
                }
            }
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
