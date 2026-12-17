use std::fmt::Write as _;

/// Smart DonutSMP-style compact money formatting: `1.5K`, `240K`, `3.2M`, `1.1B`
#[must_use]
pub fn format_money(amount: f64) -> String {
    if !amount.is_finite() {
        return "0".to_string();
    }
    let abs = amount.abs();
    let (divisor, suffix) = if abs >= 1_000_000_000_000.0 {
        (1_000_000_000_000.0, "T")
    } else if abs >= 1_000_000_000.0 {
        (1_000_000_000.0, "B")
    } else if abs >= 1_000_000.0 {
        (1_000_000.0, "M")
    } else if abs >= 1_000.0 {
        (1_000.0, "K")
    } else {
        (1.0, "")
    };
    let scaled = abs / divisor;
    let mut out = String::with_capacity(32);
    if amount < 0.0 {
        out.push('-');
    }
    let start = out.len();
    let trim_start = if suffix.is_empty()
        && (scaled - scaled.round()).abs() >= 0.005
    {
        let _ = write!(&mut out, "{scaled:.2}");
        start
    } else if suffix.is_empty() {
        let _ = write!(&mut out, "{scaled:.0}");
        out.len()
    } else {
        let _ = write!(&mut out, "{scaled:.1}");
        start
    };
    if trim_start < out.len() {
        let trimmed_len = out[trim_start..]
            .trim_end_matches('0')
            .trim_end_matches('.')
            .len()
            + trim_start;
        out.truncate(trimmed_len);
    }
    out.push_str(suffix);
    out
}
