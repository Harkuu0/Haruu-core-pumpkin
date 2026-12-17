use super::*;

static STATE: Mutex<Option<HaruuState>> = Mutex::new(None);

pub fn init_state(data_dir: PathBuf) {
    let mut guard = STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    *guard = Some(HaruuState::new(data_dir));
}

pub fn with_state<F, R>(f: F) -> R
where
    F: FnOnce(&mut HaruuState) -> R,
{
    let mut guard = STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let state = guard.as_mut().expect("HaruuState must be initialized in on_load");
    f(state)
}

#[must_use]
pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[must_use]
pub fn parse_uuid(s: &str) -> Option<pumpkin_plugin_api::uuid::Uuid> {
    let hex: String = s.chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 {
        return None;
    }
    let value = u128::from_str_radix(&hex, 16).ok()?;
    Some(pumpkin_plugin_api::uuid::Uuid {
        high: (value >> 64) as u64,
        low: value as u64,
    })
}

#[must_use]
pub fn normalize_key(key: &str) -> String {
    if key.contains(':') {
        key.to_lowercase()
    } else {
        format!("minecraft:{}", key.to_lowercase())
    }
}

#[must_use]
pub fn matches_key(key: &str, expected_normalized: &str) -> bool {
    if key.eq_ignore_ascii_case(expected_normalized) {
        return true;
    }
    if let Some(short) = expected_normalized.strip_prefix("minecraft:") {
        return !key.contains(':') && key.eq_ignore_ascii_case(short);
    }
    false
}

pub(crate) fn load_or_create<T: Serialize + for<'de> Deserialize<'de>>(
    path: &PathBuf,
    default_fn: fn() -> T,
) -> T {
    match fs::read_to_string(path) {
        Ok(raw) => match serde_json::from_str::<T>(&raw) {
            Ok(parsed) => return parsed,
            Err(err) => {
                let backup = path.with_extension(format!("json.corrupt.{}", now_secs()));
                let _ = fs::rename(path, &backup);
                tracing::error!(
                    "Failed to parse {}: {err}; backed up to {} and recreating defaults",
                    path.display(),
                    backup.display()
                );
            }
        },
        Err(err) if err.kind() != std::io::ErrorKind::NotFound => {
            tracing::error!("Failed to read {}: {err}", path.display());
        }
        Err(_) => {}
    }
    let val = default_fn();
    let _ = save_json(path, &val);
    val
}

pub(crate) fn save_json<T: Serialize>(path: &PathBuf, val: &T) -> bool {
    let Ok(json) = serde_json::to_string(val) else {
        return false;
    };
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, &json).is_ok() {
        if fs::rename(&tmp, path).is_err() {
            if fs::write(path, &json).is_ok() {
                let _ = fs::remove_file(&tmp);
                return true;
            }
            let _ = fs::remove_file(&tmp);
            return false;
        }
        return true;
    }
    fs::write(path, &json).is_ok()
}
