// Only the official CLI owns login and inference. No credential file access.
use crate::profile::AgentProfile;
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    time::timeout,
};

const MISSING:&str="Instale o Claude Code CLI oficial em code.claude.com/docs/en/setup e execute claude auth login com sua assinatura.";
const LOGIN: &str =
    "Execute claude auth login com a conta da assinatura Claude e verifique novamente.";
const UNKNOWN:&str="Não foi possível confirmar o login da assinatura. Atualize o Claude Code e confira claude auth status.";
const FAILED:&str="Claude Code não concluiu a tarefa. Confira a versão, o login e os limites da assinatura. Nenhuma API alternativa foi usada.";

fn binary() -> Result<PathBuf, String> {
    let local = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/bin/claude"));
    let path = std::env::var_os("PATH").unwrap_or_default();
    local
        .into_iter()
        .chain(
            std::env::split_paths(&path)
                .filter(|p| p.is_absolute())
                .map(|p| p.join("claude")),
        )
        .find(|p| p.is_absolute() && p.is_file())
        .ok_or_else(|| MISSING.into())
}

async fn run(
    bin: &Path,
    dir: &Path,
    args: &[&str],
    input: &str,
    seconds: u64,
    limit: u64,
) -> Result<(bool, Value), String> {
    let work = async {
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
        ] {
            if let Some(v) = std::env::var_os(k) {
                cmd.env(k, v);
            }
        }
        cmd.env("CLAUDE_CODE_SAFE_MODE", "1")
            .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1");
        let mut child = cmd.args(args).spawn().map_err(|_| MISSING)?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(input.as_bytes())
                .await
                .map_err(|_| FAILED)?;
        }
        let mut out = Vec::new();
        child
            .stdout
            .take()
            .ok_or(FAILED)?
            .take(limit + 1)
            .read_to_end(&mut out)
            .await
            .map_err(|_| FAILED)?;
        if out.len() as u64 > limit {
            return Err("Saída do Claude Code excedeu o limite.");
        }
        let status = child.wait().await.map_err(|_| FAILED)?;
        Ok((
            status.success(),
            serde_json::from_slice(&out).unwrap_or(Value::Null),
        ))
    };
    timeout(Duration::from_secs(seconds), work)
        .await
        .map_err(|_| "Tempo esgotado no Claude Code.")?
        .map_err(str::to_owned)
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
    let (ok, data) = run(&bin, dir.path(), &["auth", "status"], "", 10, 16384).await?;
    check(ok, &data)?;
    Ok((bin, dir))
}

#[tauri::command]
pub async fn claude_code_status() -> Result<(), String> {
    verified().await.map(|_| ())
}

pub async fn complete(profile: &AgentProfile, prompt: &str) -> Result<String, String> {
    if !matches!(profile.model.as_str(), "sonnet" | "opus" | "haiku") {
        return Err("Modelo do Claude Code inválido.".into());
    }
    let (bin, dir) = verified().await?;
    let input = format!(
        "Instruções do agente:\n{}\n\nMensagem do usuário:\n{}",
        profile.instruction_document(),
        prompt
    );
    let (ok, response) = run(
        &bin,
        dir.path(),
        &[
            "-p",
            "--safe-mode",
            "--tools",
            "",
            "--strict-mcp-config",
            "--disable-slash-commands",
            "--no-session-persistence",
            "--permission-mode",
            "default",
            "--max-turns",
            "1",
            "--output-format",
            "json",
            "--model",
            &profile.model,
        ],
        &input,
        90,
        262144,
    )
    .await?;
    if !ok || response["is_error"] != false || response["subtype"] != "success" {
        return Err(FAILED.into());
    }
    response["result"]
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 64000)
        .map(str::to_owned)
        .ok_or_else(|| FAILED.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_plan_login() {
        let mut value =
            serde_json::json!({"loggedIn":true,"authMethod":"claude.ai","subscriptionType":"pro"});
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
}
