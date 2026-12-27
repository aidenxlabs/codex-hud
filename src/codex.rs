//! Codex CLI 0.179.0. These are stdio MCP resource requests, not panel snapshots.
use serde::Deserialize;
use std::{ffi::OsString, path::Path};

pub const URI: &str = "ui://codex-hud/footer";

/// Override the existing registration by name, preserving unrelated MCP servers.
/// No overrides means the caller must pass through (no usable UTF-8 path).
pub fn hud_args(socket: &Path) -> Vec<OsString> {
    let Ok(exe) = std::env::current_exe() else {
        return Vec::new();
    };
    let (Ok(command), Ok(socket)) = (serde_json::to_string(&exe), serde_json::to_string(socket))
    else {
        return Vec::new();
    };
    vec![
        "--no-daemon".into(),
        "-c".into(),
        format!("mcp_servers.codex-hud.command={command}").into(),
        "-c".into(),
        format!(r#"mcp_servers.codex-hud.args=["provider",{socket}]"#).into(),
        "-c".into(),
        r#"tui.status_line_provider={server="codex-hud",tool="statusline"}"#.into(),
    ]
}

#[derive(Clone, Deserialize)]
pub struct Status {
    pub thread: Option<Thread>,
    pub account: Option<Account>,
}
#[derive(Clone, Deserialize)]
pub struct Thread {
    pub id: Option<String>,
    pub name: Option<String>,
    pub workspace: Option<Workspace>,
    pub model: Option<Model>,
    pub usage: Option<Usage>,
}
#[derive(Clone, Deserialize)]
pub struct Workspace {
    pub cwd: Option<String>,
    pub git_worktree: Option<String>,
}
#[derive(Clone, Deserialize)]
pub struct Model {
    pub id: Option<String>,
    pub display_name: Option<String>,
    pub reasoning_level: Option<String>,
}

impl Model {
    /// Published model capacities (https://developers.openai.com/api/docs/models).
    /// Codex's catalog and status line describe CLI budgets, which can be smaller.
    pub(crate) fn context_limit(&self) -> Option<u64> {
        let id = self
            .id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or(self.display_name.as_deref())?;
        let name = id.trim().to_ascii_lowercase().replace(' ', "-");
        // Dated API snapshots have the same capacity as their base model.
        let slug = name
            .rsplit_once("-20")
            .filter(|(_, date)| {
                date.len() == 8
                    && date
                        .split('-')
                        .all(|part| part.len() == 2 && part.bytes().all(|b| b.is_ascii_digit()))
            })
            .map_or(name.as_str(), |(base, _)| base);
        Some(match slug {
            "gpt-6.3-astra" | "gpt-6.2-astra" | "gpt-6.2-sol" | "gpt-6.1-terra" | "gpt-6.1-sol"
            | "gpt-6-astra" | "gpt-6-sol" | "gpt-6-luna" | "gpt-5.6-sol" | "gpt-5.6-terra"
            | "gpt-5.6-luna" | "gpt-5.5" | "gpt-5.5-pro" | "gpt-5.4" | "gpt-5.4-pro" => 1_050_000,
            "gpt-5.4-mini" | "gpt-5.4-nano" | "gpt-5.3-codex" | "gpt-5.2-codex" | "gpt-5.2"
            | "gpt-5.2-pro" | "gpt-5.1" | "gpt-5.1-codex" | "gpt-5.1-codex-max"
            | "gpt-5.1-codex-mini" | "gpt-5-codex" | "gpt-5" | "gpt-5-pro" | "gpt-5-mini"
            | "gpt-5-nano" => 400_000,
            "gpt-5.3-codex-spark" => 128_000,
            "gpt-4.1" | "gpt-4.1-mini" | "gpt-4.1-nano" => 1_047_576,
            "o3" => 200_000,
            _ => return None,
        })
    }
}

#[derive(Clone, Deserialize)]
pub struct Usage {
    pub context: Option<Context>,
    pub total: Option<Total>,
    pub cost: Option<Cost>,
}
#[derive(Clone, Deserialize)]
pub struct Total {
    pub total_input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub cache_read_input_tokens: Option<u64>,
    pub cache_write_input_tokens: Option<u64>,
    pub other_input_tokens: Option<u64>,
}
#[derive(Clone, Deserialize)]
pub struct Cost {
    pub total_cost_usd: Option<serde_json::Number>,
    pub total_credits: Option<serde_json::Number>,
}
#[derive(Clone, Deserialize)]
pub struct Context {
    pub used_percentage: Option<f64>,
    pub used_tokens: Option<u64>,
    pub context_window_size: Option<u64>,
}
#[derive(Clone, Deserialize)]
pub struct Account {
    pub rate_limits: Option<Vec<Limits>>,
    pub workspace: Option<AccountWorkspace>,
}
#[derive(Clone, Deserialize)]
pub struct AccountWorkspace {
    pub headline: Option<String>,
}
#[derive(Clone, Deserialize)]
pub struct Limits {
    pub limit_id: Option<String>,
    pub primary_limit: Option<Window>,
    pub secondary_limit: Option<Window>,
}
#[derive(Clone, Deserialize)]
pub struct Window {
    pub used_percent: Option<f64>,
    pub window_minutes: Option<u64>,
    pub resets_at: Option<i64>,
}

pub fn decode_status(line: &[u8]) -> serde_json::Result<Status> {
    let request: serde_json::Value = serde_json::from_slice(line)?;
    if request["jsonrpc"] != "2.0" || request["method"] != "resources/read" {
        return Err(serde::de::Error::custom("expected JSON-RPC resource read"));
    }
    status_params(&request["params"])
}

/// The provider already decoded and validated the JSON-RPC envelope.
pub(crate) fn status_params(params: &serde_json::Value) -> serde_json::Result<Status> {
    let status = &params["_meta"]["com.openai/codex-statusline-state"];
    if params["uri"] != URI || !status.is_object() {
        return Err(serde::de::Error::custom(
            "expected Codex statusline resource read",
        ));
    }
    Status::deserialize(status)
}
