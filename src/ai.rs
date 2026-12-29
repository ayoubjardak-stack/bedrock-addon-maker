//! The AI helper: you describe what you want, and Claude makes it with the
//! same tools the MCP server gives other AIs.

use crate::mcp::{tools_for_access, Server, ToolAccess};
use crate::project::Workspace;
use anthropic::types::beta::messages::{
    BetaContentBlock, BetaFallbacksParam, BetaMessageParam, BetaOutputConfig, BetaStopReason, BetaTool, BetaToolInputSchema, MessageCreateParams,
};
use anthropic::{ApiErrorKind, CallError, Client};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// The default Claude model.
pub const MODEL: &str = "claude-opus-5-6";

/// An AI provider the helper can use.
pub struct Provider {
    pub key: &'static str,
    pub name: &'static str,
    /// The OpenAI-style address; empty for Claude, which uses Anthropic's own SDK.
    pub base_url: &'static str,
    /// Where to get a key.
    pub key_page: &'static str,
    pub needs_key: bool,
}

pub const PROVIDERS: [Provider; 10] = [
    Provider { key: "claude", name: "Claude", base_url: "", key_page: "platform.claude.com", needs_key: true },
    Provider { key: "openai", name: "OpenAI", base_url: "https://api.openai.com/v1", key_page: "platform.openai.com", needs_key: true },
    Provider {
        key: "gemini",
        name: "Gemini",
        base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
        key_page: "aistudio.google.com",
        needs_key: true,
    },
    Provider { key: "openrouter", name: "OpenRouter", base_url: "https://openrouter.ai/api/v1", key_page: "openrouter.ai", needs_key: true },
    Provider { key: "groq", name: "Groq", base_url: "https://api.groq.com/openai/v1", key_page: "console.groq.com", needs_key: true },
    Provider { key: "mistral", name: "Mistral", base_url: "https://api.mistral.ai/v1", key_page: "console.mistral.ai", needs_key: true },
    Provider { key: "deepseek", name: "DeepSeek", base_url: "https://api.deepseek.com/v1", key_page: "platform.deepseek.com", needs_key: true },
    Provider { key: "xai", name: "xAI", base_url: "https://api.x.ai/v1", key_page: "console.x.ai", needs_key: true },
    Provider { key: "ollama", name: "Ollama (on this PC)", base_url: "http://localhost:11434/v1", key_page: "", needs_key: false },
    Provider { key: "custom", name: "Other (OpenAI-compatible)", base_url: "", key_page: "", needs_key: false },
];

pub fn provider(key: &str) -> &'static Provider {
    PROVIDERS.iter().find(|p| p.key == key).unwrap_or(&PROVIDERS[0])
}

/// Claude models to pick from. Other providers list theirs with Load models.
pub const CLAUDE_MODELS: [(&str, &str); 4] = [
    ("claude-opus-5-6", "Claude Opus 5.6 (best for most)"),
    ("claude-sonnet-5-6", "Claude Sonnet 5.6 (cheaper)"),
    ("claude-haiku-5-5", "Claude Haiku 5.5 (cheapest, fastest)"),
    ("claude-fable-5-2", "Claude Fable 5.2 (most capable, costs most)"),
];

/// What the helper runs with, from Settings.
#[derive(Clone, Default)]
pub struct Setup {
    pub provider: String,
    pub model: String,
    pub base_url: String,
    pub key: String,
    /// Capabilities granted by the user in Settings > AI helper.
    pub access: ToolAccess,
}

/// What the helper sends back to the app while it works.
pub enum Note {
    /// A step, like "Added Ruby Sword", and whether it worked.
    Step(String, bool),
    /// Finished, with Claude's last words.
    Done(String),
    Failed(String),
}

const SYSTEM: &str = "You are Fire Maker's Minecraft Bedrock development agent. Build complete, coherent add-ons using the tools provided by Fire Maker. \
Understand short or misspelled requests and turn them into a practical implementation. First inspect the target add-on with list_addons, inspect_addon, list_templates, list_pack_files and read_pack_file as needed. inspect_addon shows the manifests, dependencies and Script API modules; use it to diagnose why packs don't load or link. \
To change an existing texture, read it with read_texture, edit the rows, and save it with set_texture. \
Before editing, identify which files and parts are relevant. Preserve unrelated user files and existing behavior. Use add_item, add_block, add_entity and add_recipe for standard content, and use write_pack_file for custom scripts, loot tables, spawn rules, geometry, animations, render controllers, attachables, functions, language files and other valid pack resources. \
Use the app's existing JSON models and templates where possible. When you need examples or current references, use the read-only public GitHub tools if they are available; prefer official documentation and reputable repositories, inspect the license, and adapt examples instead of copying large code blocks. GitHub access is read-only. \
When updating an existing file, read it first. write_pack_file automatically stores a backup before overwriting. Do not overwrite unrelated files, do not delete existing parts unless the user explicitly asks, and never invent file paths or unsupported Bedrock components. \
Plan the work internally, then implement it in small steps. Keep namespaced identifiers consistent across items, blocks, recipes, loot tables, scripts and references. Set the required pack dependencies and Script API settings when scripts are used. \
At the end, run check_addon, inspect the reported issues, fix problems you can safely fix, then run check_addon again. Do not export or install unless the user has enabled that access and explicitly requested it. Never claim the add-on was tested in Minecraft unless an actual game test was performed. \
If a tool returns an error, say so plainly in your report; never say something worked when its tool call failed. \
Finish with a concise report of what you created, files changed, remaining warnings, and useful /give commands.";

fn tool_list(access: &ToolAccess) -> Vec<BetaTool> {
    let Value::Array(list) = tools_for_access(access) else { return vec![] };
    list.into_iter()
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
        "write_pack_file" => format!("Wrote the pack file {}", s("path")),
        "github_search_repositories" => "Searched public GitHub repositories".to_string(),
        "github_list_repo_tree" => "Inspected a public GitHub repository".to_string(),
        "github_read_repo_file" => format!("Read a GitHub file {}", s("path")),
        "list_pack_files" | "read_pack_file" | "inspect_addon" | "read_texture" => return String::new(),
        "check_addon" => "Checked the add-on".to_string(),
        other => other.to_string(),
    };
    if ok {
        what
    } else {
        format!("{what} (failed)")
    }
}

/// Runs one tool call for the helper, reports it, and stops a helper that keeps repeating a
/// step that fails, or that the person asked to stop.
struct Steps<'a> {
    access: &'a ToolAccess,
    tx: &'a Sender<Note>,
    stop: &'a AtomicBool,
    fails: HashMap<String, u32>,
}

impl Steps<'_> {
    fn stopped(&self) -> Result<(), String> {
        if self.stop.load(Ordering::Relaxed) {
            Err(STOPPED.into())
        } else {
            Ok(())
        }
    }

    fn call(&mut self, server: &mut Server, name: &str, input: &Value) -> Result<Result<Value, String>, String> {
        self.stopped()?;
        let out = server.call_with_access(name, input, self.access);
        let line = step_text(name, input, out.is_ok());
        if !line.is_empty() {
            let _ = self.tx.send(Note::Step(line, out.is_ok()));
        }
        if let Err(e) = &out {
            let key = format!("{name} {input}");
            let n = self.fails.entry(key).or_insert(0);
            *n += 1;
            if *n >= 3 {
                return Err(format!("Stopped because the same step failed three times: {e}. What was made so far is saved."));
            }
        }
        Ok(out)
    }
}

const STOPPED: &str = "Stopped, as you asked. What was made so far is saved.";

fn first_ask(prompt: String, addon: &Option<String>) -> String {
    match addon {
        Some(a) => format!("Add-on to work in: \"{a}\".\n\n{prompt}"),
        None => prompt,
    }
}

async fn run(client: Client, model: &str, mut server: Server, prompt: String, addon: Option<String>, steps: &mut Steps<'_>) -> Result<String, String> {
    let access = steps.access;
    let ask = first_ask(prompt, &addon);
    let model = if model.trim().is_empty() { MODEL } else { model.trim() };
    let mut params = MessageCreateParams::new(model, [BetaMessageParam::user(ask)], 16000)
        .system(SYSTEM)
        .output_config(BetaOutputConfig::new().effort(anthropic::types::beta::messages::BetaEffortLevel::Medium));
    // Claude Haiku has no server-side fallback; the others do.
    if !model.starts_with("claude-haiku") {
        params = params.add_beta("server-side-fallback-2026-07-01").fallbacks(BetaFallbacksParam::Default);
    }
    for t in tool_list(access) {
        params = params.add_tool(t);
    }
    for _ in 0..80 {
        steps.stopped()?;
        let mut reply = client.beta().messages().create(&params).await.map_err(friendly)?;
        steps.stopped()?;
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
                let mut results = vec![];
                for call in reply.tool_uses() {
                    results.push(match steps.call(&mut server, &call.name, &call.input)? {
                        Ok(v) => call.result(serde_json::to_string_pretty(&v).unwrap_or_default()),
                        Err(e) => call.error_result(e),
                    });
                }
                params = params.add_message(reply).add_message(BetaMessageParam::user(results));
            }
            Some(BetaStopReason::PauseTurn) => params = params.add_message(reply),
            Some(BetaStopReason::EndTurn) => return Ok(reply.text()),
            Some(BetaStopReason::Refusal) => return Err("Claude declined this request. Try describing it another way.".into()),
            Some(BetaStopReason::MaxTokens) => return Err("The answer got too long and was cut off. Try a smaller request.".into()),
            other => return Err(format!("Claude stopped early ({other:?}).")),
        }
    }
    Err("Stopped after 80 steps. What was made so far is saved.".into())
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

// ---------------------------------------------------------------- other providers

fn openai_tools(access: &ToolAccess) -> Vec<Value> {
    let Value::Array(list) = tools_for_access(access) else { return vec![] };
    list.into_iter()
        .map(|t| serde_json::json!({ "type": "function", "function": { "name": t["name"], "description": t["description"], "parameters": t["inputSchema"] } }))
        .collect()
}

fn http() -> Result<reqwest::Client, String> {
    reqwest::Client::builder().timeout(std::time::Duration::from_secs(600)).build().map_err(|e| e.to_string())
}

fn base(setup: &Setup) -> Result<String, String> {
    let p = provider(&setup.provider);
    let url = if setup.base_url.trim().is_empty() { p.base_url } else { setup.base_url.trim() };
    if url.is_empty() {
        return Err("Add the provider's address (base URL) in Settings, under AI helper.".into());
    }
    Ok(url.trim_end_matches('/').to_string())
}

async fn post(setup: &Setup, path: &str, body: &Value) -> Result<Value, String> {
    let mut req =
        http()?.post(format!("{}{path}", base(setup)?)).header("Content-Type", "application/json").body(serde_json::to_vec(body).map_err(|e| e.to_string())?);
    if !setup.key.trim().is_empty() {
        req = req.bearer_auth(setup.key.trim());
    }
    send(req).await
}

async fn send(req: reqwest::RequestBuilder) -> Result<Value, String> {
    let resp = req.send().await.map_err(|_| "Couldn't reach the AI provider. Check your internet connection and the address in Settings.".to_string())?;
    let status = resp.status().as_u16();
    let v: Value = resp.bytes().await.ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    let said = v["error"]["message"].as_str().or(v["error"].as_str()).unwrap_or_default().to_string();
    match status {
        200..=299 => Ok(v),
        401 | 403 => Err(format!("The provider refused the API key. Check it in Settings. {said}").trim().to_string()),
        404 => Err(format!("The provider doesn't know that model or address. {said}").trim().to_string()),
        429 => Err(format!("Too many requests, or the account is out of credit. {said}").trim().to_string()),
        s => Err(format!("The provider answered with error {s}. {said}").trim().to_string()),
    }
}

/// The models a provider offers, for the model list in Settings.
pub async fn list_models(setup: &Setup) -> Result<Vec<String>, String> {
    if setup.provider == "claude" {
        return Ok(CLAUDE_MODELS.iter().map(|m| m.0.to_string()).collect());
    }
    let mut req = http()?.get(format!("{}/models", base(setup)?));
    if !setup.key.trim().is_empty() {
        req = req.bearer_auth(setup.key.trim());
    }
    let v = send(req).await?;
    let mut ids: Vec<String> =
        v["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str().map(|s| s.trim_start_matches("models/").to_string())).collect();
    ids.sort();
    if ids.is_empty() {
        return Err("The provider didn't list any models. Type the model's name instead.".into());
    }
    Ok(ids)
}

/// The same work as `run`, over the OpenAI-style chat API most providers offer.
async fn run_openai(setup: &Setup, mut server: Server, prompt: String, addon: Option<String>, steps: &mut Steps<'_>) -> Result<String, String> {
    if setup.model.trim().is_empty() {
        return Err("Pick a model in Settings, under AI helper.".into());
    }
    let mut messages =
        vec![serde_json::json!({ "role": "system", "content": SYSTEM }), serde_json::json!({ "role": "user", "content": first_ask(prompt, &addon) })];
    let tools = openai_tools(&setup.access);
    for _ in 0..80 {
        steps.stopped()?;
        let body = serde_json::json!({ "model": setup.model.trim(), "messages": messages, "tools": tools, "tool_choice": "auto" });
        let v = post(setup, "/chat/completions", &body).await?;
        steps.stopped()?;
        let choice = &v["choices"][0];
        let msg = choice["message"].clone();
        if msg.is_null() {
            return Err("The provider sent back an answer this app can't read.".into());
        }
        let calls = msg["tool_calls"].as_array().cloned().unwrap_or_default();
        if calls.is_empty() {
            return match choice["finish_reason"].as_str() {
                Some("length") => Err("The answer got too long and was cut off. Try a smaller request.".into()),
                Some("content_filter") => Err("The provider declined this request. Try describing it another way.".into()),
                _ => Ok(msg["content"].as_str().unwrap_or_default().to_string()),
            };
        }
        messages.push(msg);
        for c in calls {
            let name = c["function"]["name"].as_str().unwrap_or_default().to_string();
            let args = c["function"]["arguments"].as_str().unwrap_or("{}");
            let content = match serde_json::from_str::<Value>(args) {
                Ok(input) => match steps.call(&mut server, &name, &input)? {
                    Ok(v) => serde_json::to_string_pretty(&v).unwrap_or_default(),
                    Err(e) => format!("Error: {e}"),
                },
                Err(_) => "Error: the arguments weren't valid JSON. Send them again as one JSON object.".to_string(),
            };
            messages.push(serde_json::json!({ "role": "tool", "tool_call_id": c["id"], "content": content }));
        }
    }
    Err("Stopped after 80 steps. What was made so far is saved.".into())
}

/// Sends one tiny request to see that the key and model work.
pub fn start_test(setup: Setup) -> Receiver<Result<String, String>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let r = (|| {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
            rt.block_on(async {
                if setup.provider == "claude" {
                    let client = claude_client(&setup.key)?;
                    let model = if setup.model.trim().is_empty() { MODEL } else { setup.model.trim() };
                    let params = MessageCreateParams::new(model, [BetaMessageParam::user("Reply with the word OK.")], 64);
                    client.beta().messages().create(&params).await.map_err(friendly)?;
                } else {
                    let body = serde_json::json!({ "model": setup.model.trim(), "messages": [{ "role": "user", "content": "Reply with the word OK." }], "max_tokens": 16 });
                    post(&setup, "/chat/completions", &body).await?;
                }
                Ok::<_, String>("It works.".to_string())
            })
        })();
        let _ = tx.send(r);
    });
    rx
}

/// Loads the model list on its own thread.
pub fn start_list(setup: Setup) -> Receiver<Result<Vec<String>, String>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let r = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string()).and_then(|rt| rt.block_on(list_models(&setup)));
        let _ = tx.send(r);
    });
    rx
}

fn claude_client(key: &str) -> Result<Client, String> {
    if key.trim().is_empty() { Client::from_env() } else { Client::new(key.trim()) }.map_err(|_| NO_KEY.to_string())
}

/// Starts the helper on its own thread. For Claude, an empty key means: use ANTHROPIC_API_KEY or `ant auth login`.
/// Starts the helper on its own thread. Setting `stop` makes it stop before its next step.
pub fn start(
    setup: Setup,
    prompt: String,
    addon: Option<String>,
    root: PathBuf,
    minecraft: Option<PathBuf>,
    author: String,
    stop: Arc<AtomicBool>,
) -> Receiver<Note> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let result = (|| -> Result<String, String> {
            let mut steps = Steps { access: &setup.access, tx: &tx, stop: &stop, fails: HashMap::new() };
            let ws = Workspace::open(&root)?;
            let server = Server { ws, minecraft, author };
            let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().map_err(|e| e.to_string())?;
            if setup.provider == "claude" || setup.provider.is_empty() {
                let client = claude_client(&setup.key)?;
                rt.block_on(run(client, &setup.model, server, prompt, addon, &mut steps))
            } else {
                if provider(&setup.provider).needs_key && setup.key.trim().is_empty() {
                    return Err(format!("No {} API key yet. Add one in Settings, under AI helper.", provider(&setup.provider).name));
                }
                rt.block_on(run_openai(&setup, server, prompt, addon, &mut steps))
            }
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
        let (access, stop) = (ToolAccess::default(), AtomicBool::new(false));
        let out = rt.block_on(run(api.client(), MODEL, server, "a fire sword".into(), None, &mut steps_for(&access, &tx, &stop))).unwrap();
        assert!(out.contains("Fire Sword"));
        let notes: Vec<(String, bool)> = rx.try_iter().filter_map(|n| if let Note::Step(s, ok) = n { Some((s, ok)) } else { None }).collect();
        assert!(!notes[2].1, "a failed step is shown as failed");
        let steps: Vec<String> = notes.into_iter().map(|n| n.0).collect();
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
        let (access, stop) = (ToolAccess::default(), AtomicBool::new(false));
        let err = rt.block_on(run(api.client(), MODEL, server, "hi".into(), None, &mut steps_for(&access, &tx, &stop))).unwrap_err();
        assert!(err.contains("refused the API key"), "{err}");
    }

    /// A tiny local server that answers like an OpenAI-style provider, one scripted reply per request.
    fn fake_provider(replies: Vec<Value>) -> (String, std::thread::JoinHandle<Vec<Value>>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let h = std::thread::spawn(move || {
            let mut bodies = vec![];
            for reply in replies {
                let (mut sock, _) = listener.accept().unwrap();
                let mut buf = vec![];
                let mut chunk = [0u8; 4096];
                loop {
                    let n = sock.read(&mut chunk).unwrap();
                    buf.extend_from_slice(&chunk[..n]);
                    if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&buf[..end]).to_lowercase();
                        let len: usize = head.lines().find_map(|l| l.strip_prefix("content-length:")).map(|v| v.trim().parse().unwrap()).unwrap_or(0);
                        if buf.len() >= end + 4 + len {
                            bodies.push(serde_json::from_slice(&buf[end + 4..end + 4 + len]).unwrap_or(Value::Null));
                            break;
                        }
                    }
                }
                let body = reply.to_string();
                write!(sock, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body)
                    .unwrap();
            }
            bodies
        });
        (url, h)
    }

    #[test]
    fn other_providers_run_tool_calls() {
        let (url, server_thread) = fake_provider(vec![
            json!({ "choices": [{ "finish_reason": "tool_calls", "message": { "role": "assistant", "content": null, "tool_calls": [
                { "id": "c1", "type": "function", "function": { "name": "create_addon", "arguments": "{\"name\":\"Ice Pack\"}" } }
            ]}}]}),
            json!({ "choices": [{ "finish_reason": "tool_calls", "message": { "role": "assistant", "tool_calls": [
                { "id": "c2", "type": "function", "function": { "name": "add_item", "arguments": "{\"addon\":\"Ice Pack\",\"name\":\"Ice Sword\",\"template\":\"sword\"}" } }
            ]}}]}),
            json!({ "choices": [{ "finish_reason": "stop", "message": { "role": "assistant", "content": "Made Ice Sword." } }] }),
        ]);
        let dir = tempfile::tempdir().unwrap();
        let server = Server { ws: Workspace::open(dir.path()).unwrap(), minecraft: None, author: "Ayub".into() };
        let setup = Setup { provider: "custom".into(), model: "some-model".into(), base_url: url, key: "k".into(), access: ToolAccess::default() };
        let (tx, _rx) = channel();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let stop = AtomicBool::new(false);
        let out = rt.block_on(run_openai(&setup, server, "an ice sword".into(), None, &mut steps_for(&setup.access, &tx, &stop))).unwrap();
        assert_eq!(out, "Made Ice Sword.");
        let ws = Workspace::open(dir.path()).unwrap();
        assert!(ws.addons[0].meta.items.iter().any(|i| i.id == "ice_sword"));
        let bodies = server_thread.join().unwrap();
        assert_eq!(bodies[0]["model"], "some-model");
        assert_eq!(bodies[0]["tools"][0]["type"], "function");
        // The tool's answer went back with its call id.
        let msgs = bodies[1]["messages"].as_array().unwrap();
        assert_eq!(msgs.last().unwrap()["role"], "tool");
        assert_eq!(msgs.last().unwrap()["tool_call_id"], "c1");
    }

    fn steps_for<'a>(access: &'a ToolAccess, tx: &'a Sender<Note>, stop: &'a AtomicBool) -> Steps<'a> {
        Steps { access, tx, stop, fails: HashMap::new() }
    }

    #[test]
    fn stop_and_endless_failures_end_the_run() {
        let dir = tempfile::tempdir().unwrap();
        let api = MockHttpClient::new();
        let (tx, _rx) = channel();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let access = ToolAccess::default();
        // Asked to stop: no request is even sent.
        let stop = AtomicBool::new(true);
        let server = Server { ws: Workspace::open(dir.path()).unwrap(), minecraft: None, author: String::new() };
        let err = rt.block_on(run(api.client(), MODEL, server, "hi".into(), None, &mut steps_for(&access, &tx, &stop))).unwrap_err();
        assert_eq!(err, STOPPED);
        assert!(api.requests().is_empty());
        // The same failing call three times stops the helper.
        let stop = AtomicBool::new(false);
        for i in 0..3 {
            api.push_message(BetaMessage::mock([call(&format!("t{i}"), "get_part", json!({ "addon": "nope", "part": "item", "id": "x" }))]));
        }
        let server = Server { ws: Workspace::open(dir.path()).unwrap(), minecraft: None, author: String::new() };
        let err = rt.block_on(run(api.client(), MODEL, server, "hi".into(), None, &mut steps_for(&access, &tx, &stop))).unwrap_err();
        assert!(err.contains("failed three times"), "{err}");
    }

    #[test]
    fn every_tool_schema_is_accepted() {
        let access = ToolAccess { github_read: true, delete_parts: true, export: true, install: true };
        let n = super::tool_list(&access).len();
        let all = tools_for_access(&access).as_array().unwrap().len();
        assert_eq!(n, all, "a tool schema was refused");
    }
}
