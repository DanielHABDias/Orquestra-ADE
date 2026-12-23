// Only the official CLI owns login and inference. No credential file access.
use crate::{
    agent_loop::Desk,
    local::Emitter,
    mcp::{Call, Server},
    memory::MemoryStore,
    profile::{AgentProfile, PRINCIPAL_ID},
    runtime::{EventKind, RunEvent, RunRequest},
    tools::{Activity, ToolService},
};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines},
    process::{Child, ChildStdout, Command},
    sync::{mpsc, watch},
    time::timeout,
};

const MISSING: &str =
    "Instale o Claude Code oficial, de code.claude.com/docs/en/setup, e verifique novamente.";
const LOGIN: &str = "Entre com sua conta Claude em Ajustes → Conexões e credenciais.";
const UNKNOWN: &str =
    "O Claude Code não está usando uma assinatura Claude. Entre com a conta da assinatura.";
const FAILED: &str = "O Claude não concluiu a tarefa. Confira o login e os limites da assinatura. Nenhuma API alternativa foi usada.";
const SLOW: &str = "O Claude excedeu o tempo desta tarefa.";
/// Read-only tools of the Google connectors the user linked in claude.ai.
const GOOGLE: [&str; 6] = [
    "mcp__claude_ai_Gmail__search_threads",
    "mcp__claude_ai_Gmail__get_thread",
    "mcp__claude_ai_Google_Calendar__list_calendars",
    "mcp__claude_ai_Google_Calendar__list_events",
    "mcp__claude_ai_Google_Calendar__search_events",
    "mcp__claude_ai_Google_Calendar__get_event",
];

fn version(path: &Path) -> Vec<u32> {
    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .split('.')
        .map(|n| n.parse().unwrap_or(0))
        .collect()
}
/// The Claude desktop app keeps its own copy of the official CLI, one folder per version.
fn bundled(root: &Path) -> Option<PathBuf> {
    let mut versions: Vec<_> = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .collect();
    versions.sort_by_key(|p| version(p));
    versions.into_iter().rev().find_map(|dir| {
        let inside = std::fs::read_dir(&dir).ok()?.flatten().map(|e| e.path());
        std::iter::once(dir.join("claude"))
            .chain(inside.map(|p| p.join("claude")))
            .find(|p| p.is_file())
    })
}
fn binary() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::iter::once(home.join(".local/bin/claude"))
        .chain(std::env::split_paths(&path).map(|p| p.join("claude")))
        .find(|p| p.is_absolute() && p.is_file())
        .or_else(|| bundled(&home.join(".config/Claude/claude-code")))
        .ok_or_else(|| MISSING.into())
}

fn command(bin: &Path, dir: &Path) -> Command {
    let mut cmd = Command::new(bin);
    cmd.current_dir(dir)
        .env_clear()
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for k in [
        "HOME",
        "PATH",
        "USER",
        "LANG",
        "XDG_RUNTIME_DIR",
        "DBUS_SESSION_BUS_ADDRESS",
        "CLAUDE_CONFIG_DIR",
    ] {
        if let Some(v) = std::env::var_os(k) {
            cmd.env(k, v);
        }
    }
    cmd.env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")
        .env("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1")
        .env("ENABLE_TOOL_SEARCH", "false")
        .env("MCP_TOOL_TIMEOUT", "1800000");
    cmd
}

fn check(ok: bool, data: &Value) -> Result<(), String> {
    if data["loggedIn"] == false {
        return Err(LOGIN.into());
    }
    if !ok
        || data["loggedIn"] != true
        || data["authMethod"] != "claude.ai"
        || !(data["apiKeySource"].is_null() || data["apiKeySource"] == "none")
        || !matches!(
            data["subscriptionType"].as_str(),
            Some("pro" | "max" | "ultra" | "team" | "enterprise")
        )
    {
        return Err(UNKNOWN.into());
    }
    Ok(())
}

async fn verified() -> Result<(PathBuf, tempfile::TempDir), String> {
    let bin = binary()?;
    let dir = tempfile::tempdir().map_err(|_| FAILED)?;
    let out = timeout(
        Duration::from_secs(15),
        command(&bin, dir.path())
            .args(["auth", "status"])
            .stdin(Stdio::null())
            .output(),
    )
    .await
    .map_err(|_| "O Claude Code não confirmou o login.")?
    .map_err(|_| MISSING)?;
    let data = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    check(out.status.success(), &data)?;
    Ok((bin, dir))
}

#[tauri::command]
pub async fn claude_code_status() -> Result<(), String> {
    verified().await.map(|_| ())
}

/// Opens the official sign-in page. The person signs in there; the CLI keeps the session.
#[tauri::command]
pub async fn claude_code_login() -> Result<(), String> {
    let bin = binary()?;
    let dir = tempfile::tempdir().map_err(|_| FAILED)?;
    let mut cmd = command(&bin, dir.path());
    for k in [
        "DISPLAY",
        "XAUTHORITY",
        "WAYLAND_DISPLAY",
        "XDG_CURRENT_DESKTOP",
        "XDG_SESSION_TYPE",
        "XDG_DATA_DIRS",
        "BROWSER",
    ] {
        if let Some(v) = std::env::var_os(k) {
            cmd.env(k, v);
        }
    }
    let mut child = cmd
        .args(["auth", "login", "--claudeai"])
        .stdout(Stdio::null())
        .spawn()
        .map_err(|_| MISSING)?;
    // Held open: the CLI also waits for a pasted code and would give up on end of input.
    let _input = child.stdin.take();
    let status = timeout(Duration::from_secs(300), child.wait())
        .await
        .map_err(|_| "O login não foi concluído em 5 minutos. Tente de novo.")?
        .map_err(|_| FAILED)?;
    if !status.success() {
        return Err("O login não foi concluído. Tente de novo.".into());
    }
    verified().await.map(|_| ())
}

fn model(profile: &AgentProfile) -> Result<&str, String> {
    match profile.model.as_str() {
        m @ ("sonnet" | "opus" | "haiku") => Ok(m),
        _ => Err("Modelo do Claude Code inválido.".into()),
    }
}

/// Reads the CLI's event stream: text to show, and how it ended.
#[derive(Default)]
struct Progress {
    text: bool,
    /// Stopped at the step limit, with work still to do.
    cut: bool,
    end: Option<Result<String, String>>,
}
impl Progress {
    fn feed(&mut self, event: &Value) -> Option<String> {
        match event["type"].as_str()? {
            "stream_event" if event["parent_tool_use_id"].is_null() => {
                let e = &event["event"];
                if e["type"] == "content_block_start" && e["content_block"]["type"] == "text" {
                    return std::mem::replace(&mut self.text, true).then(|| "\n\n".into());
                }
                e["delta"]["text"]
                    .as_str()
                    .filter(|_| e["delta"]["type"] == "text_delta")
                    .map(Into::into)
            }
            "assistant" if event["error"] == "authentication_failed" => {
                self.end = Some(Err(LOGIN.into()));
                None
            }
            "result" if self.end.is_none() => {
                let text = event["result"].as_str().unwrap_or("").trim();
                self.cut = event["subtype"] == "error_max_turns";
                self.end = Some(
                    if event["is_error"] == false && event["subtype"] == "success" {
                        Ok(text.into())
                    } else if event["subtype"] == "error_max_turns" {
                        Ok("Parei depois de várias etapas. Diga “continue” para eu seguir daqui.".into())
                    } else if text.is_empty() {
                        Err(FAILED.into())
                    } else {
                        // Limits and reset times come from the service in plain text.
                        let detail: String = text.chars().take(240).collect();
                        Err(format!("{FAILED} Aviso do Claude: {detail}"))
                    },
                );
                None
            }
            _ => None,
        }
    }
}

async fn start(
    mut cmd: Command,
    input: &str,
) -> Result<(Child, Lines<BufReader<tokio::io::Take<ChildStdout>>>), String> {
    let mut child = cmd
        .args([
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
        ])
        .spawn()
        .map_err(|_| MISSING)?;
    let mut stdin = child.stdin.take().ok_or(FAILED)?;
    stdin
        .write_all(input.as_bytes())
        .await
        .map_err(|_| FAILED)?;
    drop(stdin);
    let out = child.stdout.take().ok_or(FAILED)?.take(128 * 1024 * 1024);
    Ok((child, BufReader::new(out).lines()))
}

/// Work on real files of one folder. Commands run in the CLI's sandbox, without network.
fn folder_settings() -> String {
    let private = [
        "~/.ssh",
        "~/.gnupg",
        "~/.aws",
        "~/.config",
        "~/.claude",
        "~/.claude.json",
        "~/.codex",
        "~/.mozilla",
        "~/.netrc",
        "~/.git-credentials",
        "~/.local/share/keyrings",
        "~/.local/share/com.orquestra.ade",
    ];
    let deny: Vec<String> = private
        .iter()
        .flat_map(|p| [format!("Read({p})"), format!("Read({p}/**)")])
        .collect();
    // The CLI's extra seccomp layer, which blocks local sockets, fails to start on some Linux
    // setups (seen here with 2.1.354) and takes every command down with it. Hiding the folders where those sockets live (session bus, X11, Docker) keeps
    // commands from asking programs outside the sandbox to act for them.
    let hidden: Vec<&str> = private
        .into_iter()
        .chain(["/run", "/tmp/.X11-unix"])
        .collect();
    json!({"permissions":{"deny":deny},"sandbox":{"enabled":true,"failIfUnavailable":true,"autoAllowBashIfSandboxed":true,"allowUnsandboxedCommands":false,"network":{"allowAllUnixSockets":true},"filesystem":{"denyRead":hidden}}}).to_string()
}

pub async fn complete(profile: &AgentProfile, prompt: &str) -> Result<String, String> {
    let model = model(profile)?;
    let folder = Path::new(&profile.workspace);
    let works = !profile.workspace.is_empty();
    if works && !folder.is_dir() {
        return Err("A pasta de trabalho deste agente não existe mais. Atualize o perfil.".into());
    }
    let (bin, dir) = verified().await?;
    let mut cmd = command(&bin, if works { folder } else { dir.path() });
    cmd.args([
        "-p",
        "--strict-mcp-config",
        "--disable-slash-commands",
        "--no-session-persistence",
        "--model",
        model,
    ]);
    if works {
        cmd.args([
            "--tools",
            "Read,Edit,Write,Glob,Grep,Bash",
            "--permission-mode",
            "acceptEdits",
            "--setting-sources",
            "",
            "--settings",
            &folder_settings(),
            "--max-turns",
            "120",
        ]);
    } else {
        cmd.env("CLAUDE_CODE_SAFE_MODE", "1").args([
            "--safe-mode",
            "--tools",
            "",
            "--permission-mode",
            "default",
            "--max-turns",
            "1",
        ]);
    }
    let mode = if works {
        "Trabalhe nos arquivos da pasta atual. Se houver CLAUDE.md ou AGENTS.md nela, leia antes. Não publique nem envie nada. Ao terminar, resuma o que mudou e o que verificou."
    } else {
        "Trabalhe somente com o texto recebido, sem ferramentas. Não afirme ter alterado arquivos."
    };
    let input = format!(
        "Instruções do agente:\n{}\n\nResponda em português. {mode}\n\nMensagem do usuário:\n{prompt}",
        profile.instruction_document()
    );
    let work = async {
        let (_child, mut lines) = start(cmd, &input).await?;
        let mut progress = Progress::default();
        while let Some(line) = lines.next_line().await.map_err(|_| FAILED)? {
            if let Ok(event) = serde_json::from_str(&line) {
                progress.feed(&event);
            }
            if progress.end.is_some() {
                break;
            }
        }
        progress.end.unwrap_or_else(|| Err(FAILED.into()))
    };
    let answer = timeout(Duration::from_secs(if works { 1200 } else { 240 }), work)
        .await
        .map_err(|_| SLOW)??;
    if answer.is_empty() {
        return Err(FAILED.into());
    }
    Ok(answer.chars().take(30_000).collect())
}

/// Assistant mode: Claude uses Orquestra's own tools. A work folder keeps the coding path.
pub fn assists(store: &MemoryStore, profile: &AgentProfile) -> bool {
    profile.connection == "claude-code"
        && crate::assistant::enabled(store)
        && (profile.workspace.is_empty() || profile.id == PRINCIPAL_ID)
}

pub async fn assist<F: FnMut(RunEvent) -> Result<(), ()>>(
    request: &RunRequest,
    profile: &AgentProfile,
    store: &MemoryStore,
    gateway: &ToolService,
    emitter: &mut Emitter<F>,
    cancel: &watch::Receiver<bool>,
) -> Result<String, String> {
    let model = model(profile)?;
    let mut desk = Desk::new(request, profile, store, gateway, "Anthropic")?;
    let (bin, dir) = verified().await?;
    let (calls, mut inbox) = mpsc::channel::<Call>(16);
    let server = Server::start(&desk.definitions, calls).await?;
    // Instructions and the one-use token stay in a private folder, out of the process list.
    let file = |name: &str, text: String| -> Result<PathBuf, String> {
        let path = dir.path().join(name);
        std::fs::write(&path, text).map_err(|_| FAILED)?;
        Ok(path)
    };
    let google = profile.id == PRINCIPAL_ID
        && store.setting(crate::assistant::GOOGLE).as_deref() == Some("1");
    let mut system = desk.system();
    if google {
        system.push_str("\nPara e-mails e compromissos, use as ferramentas do Gmail e do Google Agenda, que são só de leitura.");
    }
    let mut allowed = vec!["mcp__atlas"];
    let mut cmd = command(&bin, dir.path());
    cmd.args(["-p", "--tools", "", "--setting-sources", ""]);
    if google {
        allowed.extend(GOOGLE);
    } else {
        cmd.arg("--strict-mcp-config");
    }
    cmd.arg("--mcp-config")
        .arg(file("mcp.json", server.config().to_string())?)
        .arg("--system-prompt-file")
        .arg(file("system.md", system)?)
        .args([
            "--allowedTools",
            &allowed.join(","),
            "--disable-slash-commands",
            "--no-session-persistence",
            "--permission-mode",
            "default",
            "--max-turns",
            "40",
            "--model",
            model,
        ]);
    let history = desk
        .history()?
        .into_iter()
        .map(|(role, text)| {
            let who = if role == "user" { "Usuário" } else { "Você" };
            format!("{who}: {text}")
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    let input = if history.is_empty() {
        request.prompt.clone()
    } else {
        format!(
            "Conversa recente, só como contexto:\n{history}\n\nPedido atual:\n{}",
            request.prompt
        )
    };
    let work = async {
        let (_child, mut lines) = start(cmd, &input).await?;
        let mut progress = Progress::default();
        let mut wrote = false;
        while progress.end.is_none() {
            tokio::select! {
                biased;
                line = lines.next_line() => {
                    let Some(line) = line.map_err(|_| FAILED)? else { break };
                    let Ok(event) = serde_json::from_str::<Value>(&line) else { continue };
                    if google {
                        connector(&event, &mut desk, emitter)?;
                    }
                    if let Some(text) = progress.feed(&event) {
                        wrote = true;
                        emitter.send(EventKind::Delta { text })?;
                    }
                }
                Some(call) = inbox.recv() => {
                    let reply = desk.call(&call.name, call.args, emitter, cancel).await?;
                    let _ = call.reply.send(reply);
                }
            }
        }
        let text = progress.end.unwrap_or_else(|| Err(FAILED.into()))?;
        Ok(if !wrote {
            text
        } else if progress.cut {
            format!("\n\n{text}")
        } else {
            String::new()
        })
    };
    timeout(Duration::from_secs(1800), work)
        .await
        .map_err(|_| SLOW)?
}

/// Shows each Gmail or Calendar lookup in the chat and treats what it brings as outside content.
fn connector<F: FnMut(RunEvent) -> Result<(), ()>>(
    event: &Value,
    desk: &mut Desk<'_>,
    emitter: &mut Emitter<F>,
) -> Result<(), String> {
    if event["type"] != "assistant" {
        return Ok(());
    }
    for block in event["message"]["content"].as_array().into_iter().flatten() {
        let name = block["name"].as_str().unwrap_or("");
        if block["type"] != "tool_use" || !GOOGLE.contains(&name) {
            continue;
        }
        desk.taint();
        emitter.send(EventKind::ToolResult {
            activity: Activity {
                call_id: block["id"].as_str().unwrap_or(name).into(),
                name: if name.contains("Gmail") {
                    "google_mail"
                } else {
                    "google_calendar"
                }
                .into(),
                args: json!({"consulta":block["input"]["query"].as_str().unwrap_or("")}),
                status: "done".into(),
                output: String::new(),
                screenshot: None,
            },
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_plan_login() {
        let mut value = json!({"loggedIn":true,"authMethod":"claude.ai","subscriptionType":"pro"});
        assert!(check(true, &value).is_ok());
        assert!(check(false, &value).is_err());
        value["apiKeySource"] = "user".into();
        assert!(check(true, &value).is_err());
        value["apiKeySource"] = Value::Null;
        for method in [
            "oauth_token",
            "api_key",
            "api_key_helper",
            "third_party",
            "none",
        ] {
            value["authMethod"] = method.into();
            assert!(check(true, &value).is_err());
        }
    }
    #[test]
    fn finds_newest_bundled_cli() {
        let root = tempfile::tempdir().unwrap();
        for v in ["2.1.99/a", "2.1.341", "2.1.400"] {
            std::fs::create_dir_all(root.path().join(v)).unwrap();
        }
        std::fs::write(root.path().join("2.1.99/a/claude"), "").unwrap();
        std::fs::write(root.path().join("2.1.341/claude"), "").unwrap();
        assert_eq!(
            bundled(root.path()).unwrap(),
            root.path().join("2.1.341/claude")
        );
    }
    #[test]
    fn stream_separates_text_and_reports_limits() {
        let mut p = Progress::default();
        let open = json!({"type":"stream_event","event":{"type":"content_block_start","content_block":{"type":"text"}}});
        let delta = json!({"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Oi"}}});
        assert_eq!(p.feed(&open), None);
        assert_eq!(p.feed(&delta).as_deref(), Some("Oi"));
        assert_eq!(p.feed(&open).as_deref(), Some("\n\n"));
        p.feed(
            &json!({"type":"result","subtype":"success","is_error":true,"result":"limite até 15h"}),
        );
        assert!(p.end.unwrap().unwrap_err().contains("15h"));
    }
}
