use pumpkin_plugin_api::{
    TextComponent,
    common::RgbColor,
};
use serde_json::json;

/// Start RGB: Deep Purple (#7B2CBF)
pub const GRADIENT_START: (u8, u8, u8) = (0x7B, 0x2C, 0xBF);
/// End RGB: Pale Lavender / Near White (#F3E8FF)
pub const GRADIENT_END: (u8, u8, u8) = (0xF3, 0xE8, 0xFF);
/// Subtitle Purple (#E9D5FF)
pub const SUBTITLE_HEX: &str = "#E9D5FF";
pub const SUBTITLE_RGB: (u8, u8, u8) = (0xE9, 0xD5, 0xFF);

/// Linearly interpolates between two RGB colors with t in [0.0, 1.0].
#[must_use]
pub fn lerp_rgb(start: (u8, u8, u8), end: (u8, u8, u8), t: f32) -> (u8, u8, u8) {
    let t = t.clamp(0.0, 1.0);
    let lerp = |a: u8, b: u8| -> u8 {
        let a_f = f32::from(a);
        let b_f = f32::from(b);
        (a_f + (b_f - a_f) * t).round().clamp(0.0, 255.0) as u8
    };
    (lerp(start.0, end.0), lerp(start.1, end.1), lerp(start.2, end.2))
}

/// Formats an RGB tuple as `#RRGGBB`.
#[must_use]
pub fn to_hex(rgb: (u8, u8, u8)) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb.0, rgb.1, rgb.2)
}

/// Computes per-character interpolated RGB colors from `start` to `end`.
#[must_use]
pub fn interpolate_chars(text: &str, start: (u8, u8, u8), end: (u8, u8, u8)) -> Vec<(char, (u8, u8, u8))> {
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    if len == 0 {
        return Vec::new();
    }
    if len == 1 {
        return vec![(chars[0], start)];
    }
    let denom = (len - 1) as f32;
    chars
        .into_iter()
        .enumerate()
        .map(|(idx, ch)| (ch, lerp_rgb(start, end, idx as f32 / denom)))
        .collect()
}

/// Outputs a MiniMessage-formatted gradient string (`<#HEX>char` or `<bold><#HEX>char</bold>`).
#[must_use]
pub fn gradient_minimessage(text: &str, bold: bool) -> String {
    let colored = interpolate_chars(text, GRADIENT_START, GRADIENT_END);
    let mut out = String::with_capacity(text.len() * 12);
    if bold {
        out.push_str("<bold>");
    }
    for (ch, rgb) in colored {
        out.push('<');
        out.push_str(&to_hex(rgb));
        out.push('>');
        out.push(ch);
    }
    if bold {
        out.push_str("</bold>");
    }
    out
}

/// Outputs a Minecraft JSON Text Component string with per-character gradient (`{"text":"","extra":[...]}`).
#[must_use]
pub fn gradient_json(text: &str, bold: bool) -> String {
    let colored = interpolate_chars(text, GRADIENT_START, GRADIENT_END);
    let extra: Vec<serde_json::Value> = colored
        .into_iter()
        .map(|(ch, rgb)| {
            let mut s = [0u8; 4];
            let ch_str = ch.encode_utf8(&mut s);
            if bold {
                json!({
                    "text": ch_str,
                    "color": to_hex(rgb),
                    "bold": true
                })
            } else {
                json!({
                    "text": ch_str,
                    "color": to_hex(rgb)
                })
            }
        })
        .collect();
    json!({
        "text": "",
        "extra": extra
    })
    .to_string()
}

/// Builds a Pumpkin `TextComponent` with the standard HaruuMC purple gradient (#7B2CBF -> #F3E8FF).
#[must_use]
pub fn gradient_component(text: &str, bold: bool) -> TextComponent {
    let json_str = gradient_json(text, bold);
    if let Ok(tc) = TextComponent::from_json(&json_str) {
        return tc;
    }
    let root = TextComponent::text("");
    for (ch, (r, g, b)) in interpolate_chars(text, GRADIENT_START, GRADIENT_END) {
        let mut buf = [0u8; 4];
        let child = TextComponent::text(ch.encode_utf8(&mut buf))
            .color_rgb(RgbColor { r, g, b })
            .bold(bold);
        root.add_child(&child);
    }
    root
}

/// Builds a colored `TextComponent` from an explicit RGB tuple.
#[must_use]
pub fn rgb_text(text: &str, rgb: (u8, u8, u8), bold: bool) -> TextComponent {
    let tc = TextComponent::text(text).color_rgb(RgbColor {
        r: rgb.0,
        g: rgb.1,
        b: rgb.2,
    });
    if bold { tc.bold(true) } else { tc }
}

/// Builds a `TextComponent` from legacy `&` color codes (fast helper for messages & item lore).
#[must_use]
pub fn legacy(input: &str) -> TextComponent {
    TextComponent::from_legacy_string_with_code(input, '&')
}

/// Standard bold `[HaruuMC]` gradient chat prefix + trailing space + body message.
#[must_use]
pub fn prefixed_message(body: &str) -> TextComponent {
    let root = gradient_component("[HaruuMC]", true);
    let space = TextComponent::text(" ");
    let msg = legacy(body);
    root.add_child(&space);
    root.add_child(&msg);
    root
}

/// Standard bold `HARUUMC` gradient title for Scoreboard & Tablist.
#[must_use]
pub fn haruumc_title() -> TextComponent {
    gradient_component("HARUUMC", true)
}

/// Standard Tablist header (`HARUUMC` bold gradient + `\n` + `Eco-Sword & Mace SMP` in `#E9D5FF`).
#[must_use]
pub fn tablist_header() -> TextComponent {
    let root = haruumc_title();
    let newline = TextComponent::text("\n");
    let subtitle = rgb_text("Eco-Sword & Mace SMP", SUBTITLE_RGB, false);
    root.add_child(&newline);
    root.add_child(&subtitle);
    root
}
