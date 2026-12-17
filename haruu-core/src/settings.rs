use std::{
    fs,
    path::Path,
};

use serde::{Deserialize, Serialize};

use crate::{i18n::Language, state::now_secs};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AuthMode {
    Form,
    Command,
    Off,
}

impl Default for AuthMode {
    fn default() -> Self {
        Self::Form
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AuthSettings {
    pub mode: AuthMode,
}

impl Default for AuthSettings {
    fn default() -> Self {
        Self {
            mode: AuthMode::Form,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FeatureSettings {
    pub economy: bool,
    pub shop: bool,
    pub sell: bool,
    pub auction: bool,
    pub survival: bool,
    pub team: bool,
    pub rank: bool,
    pub restrictions: bool,
    pub motd: bool,
    pub hud: bool,
    pub lighting: bool,
}

impl Default for FeatureSettings {
    fn default() -> Self {
        Self {
            economy: true,
            shop: true,
            sell: true,
            auction: true,
            survival: true,
            team: true,
            rank: true,
            restrictions: true,
            motd: true,
            hud: true,
            lighting: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HudTabSettings {
    pub name: String,
    pub header_title: String,
    pub header_subtitle: String,
    pub footer: String,
}

impl Default for HudTabSettings {
    fn default() -> Self {
        Self {
            name: "{rank}{team}&f{name}".to_string(),
            header_title: "HARUUMC".to_string(),
            header_subtitle: "Eco-Sword & Mace SMP".to_string(),
            footer: "\n&7Online: &b{online} &8| &7TPS: {tps_color}{tps} &8| &7Ping: {ping_color}{ping}\n&7Số dư: &a${balance} &8| &dHARUU MC".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HudScoreboardSettings {
    pub lines: Vec<String>,
}

impl Default for HudScoreboardSettings {
    fn default() -> Self {
        Self {
            lines: vec![
                "&8&m----------------".to_string(),
                "&fNgười chơi: &d{name}".to_string(),
                "&fTiền: &a${balance}".to_string(),
                "&fHạ gục: &e{kills}".to_string(),
                "&fTruy nã: &c${bounty}".to_string(),
                "&r ".to_string(),
                "&fOnline: &b{online}".to_string(),
                "&fTPS: {tps_color}{tps} &8| &fPing: {ping_color}{ping}".to_string(),
                "&r  ".to_string(),
                "&dHARUU MC".to_string(),
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HudSettings {
    pub enabled: bool,
    pub title: String,
    pub tab: HudTabSettings,
    pub scoreboard: HudScoreboardSettings,
}

impl Default for HudSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            title: "HARUUMC".to_string(),
            tab: HudTabSettings::default(),
            scoreboard: HudScoreboardSettings::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HaruuSettings {
    pub language: Language,
    pub features: FeatureSettings,
    pub auth: AuthSettings,
    pub hud: HudSettings,
}

impl Default for HaruuSettings {
    fn default() -> Self {
        Self {
            language: Language::default(),
            features: FeatureSettings::default(),
            auth: AuthSettings::default(),
            hud: HudSettings::default(),
        }
    }
}

const DEFAULT_SETTINGS_JS: &str = r#"export default {
  // Ngôn ngữ hiển thị: "vi" (Tiếng Việt) | "en" (English)
  // Language: "vi" (Vietnamese) | "en" (English)
  "language": "vi",

  // Bật/tắt các nhánh tính năng. Một số thay đổi cần reload plugin/server.
  "features": {
    "economy": true,
    "shop": true,
    "sell": true,
    "auction": true,
    "survival": true,
    "team": true,
    "rank": true,
    "restrictions": true,
    "motd": true,
    "hud": true,
    "lighting": true
  },

  // Chế độ đăng nhập: "form" | "command" | "off"
  "auth": {
    "mode": "form"
  },

  // Chỉnh toàn bộ HUD, tablist và scoreboard tại đây.
  // Hỗ trợ mã màu &a &b &c... và placeholder:
  // {name} {player} {rank} {team} {balance} {bounty} {kills} {deaths}
  // {online} {tps} {tps_color} {ping} {ping_color}
  "hud": {
    "enabled": true,
    "title": "HARUUMC",
    "tab": {
      "name": "{rank}{team}&f{name}",
      "header_title": "HARUUMC",
      "header_subtitle": "Eco-Sword & Mace SMP",
      "footer": "\n&7Online: &b{online} &8| &7TPS: {tps_color}{tps} &8| &7Ping: {ping_color}{ping}\n&7Số dư: &a${balance} &8| &dHARUU MC"
    },
    "scoreboard": {
      "lines": [
        "&8&m----------------",
        "&fNgười chơi: &d{name}",
        "&fTiền: &a${balance}",
        "&fHạ gục: &e{kills}",
        "&fTruy nã: &c${bounty}",
        "&r ",
        "&fOnline: &b{online}",
        "&fTPS: {tps_color}{tps} &8| &fPing: {ping_color}{ping}",
        "&r  ",
        "&dHARUU MC"
      ]
    }
  }
};
"#;

impl HaruuSettings {
    pub fn load(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(raw) => match parse_js_settings(&raw) {
                Ok(parsed) => parsed,
                Err(err) => {
                    let backup = path.with_extension(format!("js.corrupt.{}", now_secs()));
                    let _ = fs::copy(path, &backup);
                    tracing::error!(
                        "Failed to parse {}: {err}; using defaults (backup: {})",
                        path.display(),
                        backup.display()
                    );
                    Self::default()
                }
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                if let Some(parent) = path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let _ = fs::write(path, DEFAULT_SETTINGS_JS);
                Self::default()
            }
            Err(err) => {
                tracing::error!("Failed to read {}: {err}; using defaults", path.display());
                Self::default()
            }
        }
    }
}

pub fn parse_js_settings(raw: &str) -> Result<HaruuSettings, String> {
    let without_comments = strip_js_comments(raw);
    let Some(start) = without_comments.find('{') else {
        return Err(crate::i18n::translate("không tìm thấy object cấu hình"));
    };
    let Some(end) = without_comments.rfind('}') else {
        return Err(crate::i18n::translate("thiếu dấu } đóng object cấu hình"));
    };
    if end < start {
        return Err(crate::i18n::translate("object cấu hình không hợp lệ"));
    }
    let object = &without_comments[start..=end];
    let cleaned = strip_trailing_commas(object);
    serde_json::from_str::<HaruuSettings>(&cleaned).map_err(|err| err.to_string())
}

fn strip_js_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    let mut in_string = false;
    let mut escaped = false;
    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        if c == '"' {
            in_string = true;
            out.push(c);
            continue;
        }
        if c == '/' {
            match chars.peek().copied() {
                Some('/') => {
                    chars.next();
                    for next in chars.by_ref() {
                        if next == '\n' {
                            out.push('\n');
                            break;
                        }
                    }
                    continue;
                }
                Some('*') => {
                    chars.next();
                    let mut prev = '\0';
                    for next in chars.by_ref() {
                        if prev == '*' && next == '/' {
                            break;
                        }
                        prev = next;
                    }
                    continue;
                }
                _ => {}
            }
        }
        out.push(c);
    }
    out
}

fn strip_trailing_commas(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut in_string = false;
    let mut escaped = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_string = true;
            out.push(c);
            i += 1;
            continue;
        }
        if c == ',' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && (chars[j] == '}' || chars[j] == ']') {
                i += 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

pub fn render_template(template: &str, values: &[(&str, &str)]) -> String {
    if !template.contains('{') {
        return template.to_string();
    }
    let mut out = String::with_capacity(template.len() + 32);
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 1..];
        let Some(close) = after_open.find('}') else {
            out.push('{');
            rest = after_open;
            break;
        };
        let key = &after_open[..close];
        if let Some((_, value)) = values.iter().find(|(name, _)| *name == key) {
            out.push_str(value);
        } else {
            out.push('{');
            out.push_str(key);
            out.push('}');
        }
        rest = &after_open[close + 1..];
    }
    out.push_str(rest);
    out
}
