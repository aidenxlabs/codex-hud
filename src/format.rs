//! Shared formatting and fallback rules for the native and pane status lines.
use crate::{metrics::Display, wire::Metrics};

pub(crate) fn number<T: ToString>(n: Option<T>) -> String {
    n.map(|v| v.to_string()).unwrap_or_else(|| "—".into())
}

pub(crate) fn percent(n: Option<u8>, unit: &str) -> String {
    number(n.map(|n| format!("{n}% {unit}")))
}

pub(crate) struct UsageWindow {
    pub name: &'static str,
    pub seconds: u64,
    pub reset: Option<u64>,
    pub used: Option<u8>,
    used_bps: Option<u16>,
}

impl Metrics {
    /// A reset ends the validity of this window's sample, even if Codex is idle.
    pub(crate) fn usage_windows(&self, now: u64) -> [UsageWindow; 2] {
        let window = |name, seconds, left: Option<u8>, reset: Option<u64>, used_bps| {
            let expired = reset.is_some_and(|at| at <= now);
            UsageWindow {
                name,
                seconds,
                reset: reset.filter(|_| !expired),
                used: left.filter(|_| !expired).map(|p| 100u8.saturating_sub(p)),
                used_bps,
            }
        };
        [
            window(
                "5h",
                18_000,
                self.usage_5h_left_pct,
                self.usage_5h_reset_at,
                self.usage_5h_used_bps,
            ),
            window(
                "Weekly",
                604_800,
                self.usage_week_left_pct,
                self.usage_week_reset_at,
                self.usage_week_used_bps,
            ),
        ]
    }
}

impl UsageWindow {
    pub fn value(&self, d: &Display) -> (Option<u8>, &'static str) {
        if d.usage_value == "percent" {
            (self.used, "used")
        } else {
            (self.used.map(|p| 100 - p), "left")
        }
    }

    pub fn pace(&self, elapsed: u64) -> Option<i64> {
        let consumed = self
            .used_bps
            .map_or(f64::from(self.used?), |v| f64::from(v) / 100.);
        let expected = 100. * elapsed as f64 / self.seconds as f64;
        Some((consumed - expected).round() as i64)
    }
}

pub(crate) fn count(n: u64, unit: &str) -> String {
    format!("{n} {unit}{}", if n == 1 { "" } else { "s" })
}

pub(crate) fn tokens(n: Option<u64>) -> String {
    number(n.map(|n| match n {
        0..1000 => n.to_string(),
        1000..1_000_000 => format!("{}k", (n + 500) / 1000),
        _ => format!("{:.1}M", n as f64 / 1_000_000.0),
    }))
}

/// A pane has a cell budget. The native line uses full token counts.
pub(crate) fn context_text(metrics: &Metrics, display: &Display, width: Option<usize>) -> String {
    let used = metrics.context_used_pct;
    let session = metrics.session.as_deref();
    let current = session.and_then(|s| s.context_tokens);
    let window = session.and_then(|s| s.context_window);
    let capacity = || match window {
        Some(n) if n >= 1_000_000 && n % 100_000 != 0 => format!("{:.2}M", n as f64 / 1_000_000.0),
        _ => tokens(window),
    };
    let mode = display.context_value.as_str();
    let Some(current) = current else {
        return match mode {
            "remaining" => percent(used.map(|p| 100u8.saturating_sub(p)), "left"),
            "both" if width.is_some_and(|w| w >= 21) && window.is_some() => format!(
                "{} (—/{})",
                number(used.map(|p| format!("{p}%"))),
                capacity()
            ),
            _ => percent(used, "used"),
        };
    };
    let exact = || match window {
        Some(size) => format!("{current}/{size} tokens"),
        None => format!("{current} tokens"),
    };
    let Some(p) = used else { return exact() };
    match mode {
        "remaining" => percent(Some(100u8.saturating_sub(p)), "left"),
        "tokens" => exact(),
        "both" if width.is_none() => format!("{p}% used {}", exact()),
        "both" if width.is_some_and(|w| w >= 21) => {
            format!("{p}% ({}/{})", tokens(Some(current)), capacity())
        }
        _ => percent(Some(p), "used"),
    }
}
