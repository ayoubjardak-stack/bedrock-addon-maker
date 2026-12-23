//! The AI helper: you describe what you want, and Claude makes it with the
//! same tools the MCP server gives other AIs.

use crate::mcp::{tools, Server};
use crate::project::Workspace;
use anthropic::types::beta::messages::{
    BetaContentBlock, BetaFallbacksParam, BetaMessageParam, BetaOutputConfig, BetaStopReason, BetaTool, BetaToolInputSchema,
    MessageCreateParams,
};
use anthropic::{ApiErrorKind, CallError, Client};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

pub const MODEL: &str = "claude-opus-5-6";

/// What the helper sends back to the app while it works.
pub enum Note {
    /// A step, like "Added Ruby Sword".
    Step(String),
    /// Finished, with Claude's last words.
    Done(String),
    Failed(String),
}

const SYSTEM: &str = "You make Minecraft Bedrock add-ons inside the Addon Maker app, using its tools. \
The person describes what they want in plain words, often short and with spelling mistakes; work out what they mean. \
Call list_templates first to see the templates, materials, looks and texture names, then build what they asked for \
in the add-on you are given (make a new one with create_addon only if none is given or they ask for a new one). \
Pick sensible numbers (damage, durability, speed) that fit Minecraft. Give items a crafting recipe when it makes sense. \
Run check_addon at the end and fix what it finds. Do not export or install. \
Finish with two or three short, plain sentences on what you made, with the /give commands.";

fn tool_list() -> Vec<BetaTool> {
    let Value::Array(list) = tools() else { return vec![] };
    list.into_iter()
        .filter(|t| !matches!(t["name"].as_str(), Some("export_addon" | "install_addon")))
        .filter_map(|t| {
            let schema = BetaToolInputSchema::try_from(t["inputSchema"].clone()).ok()?;
            Some(BetaTool::new(t["name"].as_str()?, schema).description(t["description"].as_str().unwrap_or_default()))
        })
        .collect()
}

/// Says in a few words what a tool call did, for the progress list.
fn step_text(name: &str, input: &Value, ok: bool) -> String {
    let s = |k: &str| input.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_string();
    let what = match name {
        "list_addons" | "list_templates" | "get_part" => return String::new(),
        "create_addon" => format!("Made the add-on {}", s("name")),
        "add_item" => format!("Added the item {}", s("name")),
        "add_block" => format!("Added the block {}", s("name")),
        "add_entity" => format!("Added the mob {}", s("name")),
        "add_recipe" => format!("Added a recipe for {}", s("result")),
        "edit_part" => format!("Changed {}", s("id")),
        "delete_part" => format!("Deleted {}", s("id")),
        "set_texture" => format!("Set the texture of {}", s("id")),
        "add_tick_function" => format!("Added the tick function {}", s("name")),
        "set_pack" => "Changed the add-on's details".to_string(),
        "check_addon" => "Checked the add-on".to_string(),
        other => other.to_string(),
    };
    if ok { what } else { format!("{what} (failed, trying again)") }
}

async fn run(client: Client, mut server: Server, prompt: String, addon: Option<String>, tx: &Sender<Note>) -> Result<String, String> {
    let ask = match &addon {
        Some(a) => format!("Add-on to work in: \"{a}\".\n\n{prompt}"),
        None => prompt,
    };
    let mut params = MessageCreateParams::new(MODEL, [BetaMessageParam::user(ask)], 16000)
        .system(SYSTEM)
        .output_config(BetaOutputConfig::new().effort(anthropic::types::beta::messages::BetaEffortLevel::Medium))
        .add_beta("server-side-fallback-2026-07-01")
        .fallbacks(BetaFallbacksParam::Default);
    for t in tool_list() {
        params = params.add_tool(t);
    }
    for _ in 0..40 {
        let mut reply = client.beta().messages().create(&params).await.map_err(friendly)?;
        // Calls and thinking before a fallback block came from a model that refused.
        if let Some(cut) = reply.content.iter().rposition(|b| b.kind() == "fallback") {
            let mut i = 0;
            reply.content.retain(|b| {
                let keep = i >= cut || !matches!(b, BetaContentBlock::ToolUse(_) | BetaContentBlock::Thinking(_) | BetaContentBlock::RedactedThinking(_));
                i += 1;
                keep
            });
        }
        reply.content.retain(|b| !matches!(b, BetaContentBlock::Text(t) if t.text.is_empty()));
        match reply.stop_reason {
            Some(BetaStopReason::ToolUse) => {
                let results: Vec<_> = reply
                    .tool_uses()
                    .map(|call| {
                        let out = server.call(&call.name, &call.input);
                        let line = step_text(&call.name, &call.input, out.is_ok());
                        if !line.is_empty() {
                            let _ = tx.send(Note::Step(line));
                        }
                        match out {
                            Ok(v) => call.result(serde_json::to_string_pretty(&v).unwrap_or_default()),
                            Err(e) => call.error_result(e),
                        }
                    })
                    .collect();
                params = params.add_message(reply).add_message(BetaMessageParam::user(results));
            }
            Some(BetaStopReason::PauseTurn) => params = params.add_message(reply),
            Some(BetaStopReason::EndTurn) => return Ok(reply.text()),
            Some(BetaStopReason::Refusal) => return Err("Claude declined this request. Try describing it another way.".into()),
            Some(BetaStopReason::MaxTokens) => return Err("The answer got too long and was cut off. Try a smaller request.".into()),
            other => return Err(format!("Claude stopped early ({other:?}).")),
        }
    }
    Err("Stopped after 40 steps. What was made so far is saved.".into())
}

/// Puts an API failure in plain words.
fn friendly(e: CallError) -> String {
    match &e {
        CallError::Api(a) => match a.kind() {
            ApiErrorKind::Authentication => "Claude refused the API key. Check it in Settings, under AI helper.".into(),
            ApiErrorKind::PermissionDenied => "This API key isn't allowed to use Claude here.".into(),
            ApiErrorKind::RateLimit => "Too many requests right now. Wait a minute and try again.".into(),
            ApiErrorKind::PaymentRequired => "Your Claude account is out of credit.".into(),
            _ => format!("Claude answered with an error: {a}"),
        },
        CallError::Connection(_) | CallError::Timeout(_) => "Couldn't reach Claude. Check your internet connection.".into(),
        CallError::Request(_) if e.to_string().contains("no credential") => NO_KEY.into(),
        _ => e.to_string(),
    }
}

const NO_KEY: &str = "No Claude API key yet. Add one in Settings, under AI helper.";

/// Starts the helper on its own thread. `key` empty means: use ANTHROPIC_API_KEY or `ant auth login`.
pub fn start(key: String, prompt: String, addon: Option<String>, root: PathBuf, minecraft: Option<PathBuf>, author: String) -> Receiver<Note> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let result = (|| -> Result<String, String> {
            let ws = Workspace::open(&root)?;
            let client = if key.trim().is_empty() { Client::from_env() } else { Client::new(key.trim()) }
                .map_err(|_| NO_KEY.to_string())?;
            let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().map_err(|e| e.to_string())?;
            rt.block_on(run(client, Server { ws, minecraft, author }, prompt, addon, &tx))
        })();
        let _ = tx.send(match result {
            Ok(t) => Note::Done(t),
            Err(e) => Note::Failed(e),
        });
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    use anthropic::transport::mock::MockHttpClient;
    use anthropic::types::beta::messages::{BetaMessage, BetaToolUseBlockParam};
    use serde_json::json;

    fn call(id: &str, name: &str, input: Value) -> BetaToolUseBlockParam {
        BetaToolUseBlockParam::builder().id(id).name(name).input(input).build()
    }

    /// Claude's replies are scripted: make an add-on, add a sword, then finish.
    #[test]
    fn runs_tool_calls_until_done() {
        let dir = tempfile::tempdir().unwrap();
        let ws = Workspace::open(dir.path()).unwrap();
        let server = Server { ws, minecraft: None, author: "Ayub".into() };
        let api = MockHttpClient::new();
        api.push_message(BetaMessage::mock([call("t1", "create_addon", json!({ "name": "Fire Pack" }))]));
        api.push_message(BetaMessage::mock([
            call("t2", "add_item", json!({ "addon": "Fire Pack", "name": "Fire Sword", "template": "sword", "tier": "diamond" })),
            call("t3", "add_item", json!({ "addon": "Nope", "name": "X" })),
        ]));
        api.push_message(BetaMessage::mock("Made Fire Sword. /give @s ayub:fire_sword"));
        let (tx, rx) = channel();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let out = rt.block_on(run(api.client(), server, "a fire sword".into(), None, &tx)).unwrap();
        assert!(out.contains("Fire Sword"));
        let steps: Vec<String> = rx.try_iter().filter_map(|n| if let Note::Step(s) = n { Some(s) } else { None }).collect();
        assert_eq!(steps[0], "Made the add-on Fire Pack");
        assert_eq!(steps[1], "Added the item Fire Sword");
        assert!(steps[2].contains("failed"));
        // The sword is really in the workspace.
        let ws = Workspace::open(dir.path()).unwrap();
        assert!(ws.addons[0].meta.items.iter().any(|i| i.id == "fire_sword"));
        // The second request sent back both results, one an error, and asked with the right model.
        let reqs = api.requests();
        assert_eq!(reqs.len(), 3);
        let body: Value = serde_json::from_slice(&reqs[2].body).unwrap();
        assert_eq!(body["model"], MODEL);
        assert_eq!(body["fallbacks"], "default");
        let last = &body["messages"].as_array().unwrap()[4]["content"];
        assert_eq!(last[1]["is_error"], true);
    }

    #[test]
    fn a_bad_key_gets_a_plain_message() {
        let dir = tempfile::tempdir().unwrap();
        let server = Server { ws: Workspace::open(dir.path()).unwrap(), minecraft: None, author: String::new() };
        let api = MockHttpClient::new();
        api.push_api_error(401, anthropic::types::shared::ErrorType::Authentication, "invalid x-api-key");
        let (tx, _rx) = channel();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let err = rt.block_on(run(api.client(), server, "hi".into(), None, &tx)).unwrap_err();
        assert!(err.contains("refused the API key"), "{err}");
    }

    #[test]
    fn every_tool_schema_is_accepted() {
        let n = super::tool_list().len();
        let all = super::tools().as_array().unwrap().len();
        assert_eq!(n, all - 2, "a tool schema was refused");
    }
}
