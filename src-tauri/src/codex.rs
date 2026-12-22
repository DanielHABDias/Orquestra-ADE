// Use the CLI's own login. Never read or transfer its credentials.
use crate::profile::AgentProfile;
use std::{path::PathBuf, process::Stdio, time::Duration};
use tokio::{io::AsyncWriteExt, process::Command, time::timeout};

async fn verified() -> Result<(Command, tempfile::TempDir), String> {
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("Pasta pessoal indisponível.")?);
    let bin = home.join(".local/bin/codex");
    let bin = if bin.is_file() {
        bin
    } else {
        PathBuf::from("codex")
    };
    let dir = tempfile::tempdir().map_err(|_| "Não consegui criar a pasta temporária do Codex.")?;
    let command = || {
        let mut cmd = Command::new(&bin);
        cmd.current_dir(dir.path())
            .kill_on_drop(true)
            .env_remove("NVIDIA_API_KEY")
            .env_remove("ANTHROPIC_API_KEY")
            .env_remove("OPENAI_API_KEY")
            .env_remove("CODEX_API_KEY")
            .env_remove("ORQUESTRA_OPENAI_API_KEY")
            .env_remove("ORQUESTRA_ANTHROPIC_API_KEY");
        cmd
    };
    let status = timeout(
        Duration::from_secs(10),
        command().args(["login", "status"]).output(),
    )
    .await
    .map_err(|_| "O Codex não confirmou o login.")?
    .map_err(|_| "Instale o Codex CLI e entre com ChatGPT.")?;
    if !status.status.success()
        || ![status.stdout, status.stderr]
            .iter()
            .any(|s| String::from_utf8_lossy(s).contains("Logged in using ChatGPT"))
    {
        return Err(
            "Entre no Codex CLI com ChatGPT usando codex login. A API paga não será usada.".into(),
        );
    }
    Ok((command(), dir))
}
#[tauri::command]
pub async fn codex_status() -> Result<(), String> {
    verified().await.map(|_| ())
}
pub async fn complete(profile: &AgentProfile, prompt: &str) -> Result<String, String> {
    let (mut cmd, _dir) = verified().await?;
    // A workspace chosen in the profile lets this agent work on real files, inside it only.
    let folder = std::path::Path::new(&profile.workspace);
    let works = !profile.workspace.is_empty() && folder.is_dir();
    if !profile.workspace.is_empty() && !works {
        return Err("A pasta de trabalho deste agente não existe mais. Atualize o perfil.".into());
    }
    cmd.args([
        "exec",
        "--ephemeral",
        "--ignore-user-config",
        "--skip-git-repo-check",
    ]);
    if works {
        cmd.arg("--cd")
            .arg(folder)
            .args(["--sandbox", "workspace-write"]);
    } else {
        cmd.args([
            "--sandbox",
            "read-only",
            "--disable",
            "shell_tool",
            "--disable",
            "unified_exec",
        ]);
    }
    cmd.args([
        "--disable",
        "apps",
        "--disable",
        "multi_agent",
        "-c",
        "web_search=\"disabled\"",
        "--color",
        "never",
    ]);
    if profile.model != "auto" {
        if !profile.model.starts_with("gpt-")
            || !profile
                .model
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".-_".contains(&c))
        {
            return Err("Use auto ou um modelo gpt- compatível com o Codex.".into());
        }
        cmd.args(["--model", &profile.model]);
    }
    let mut child = cmd
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Não consegui iniciar o Codex.")?;
    let mode = if works {
        "Trabalhe nos arquivos da pasta atual. Não publique nem envie nada. Ao terminar, resuma o que mudou e o que verificou."
    } else {
        "Trabalhe somente com o texto recebido, sem ferramentas. Não afirme ter alterado arquivos."
    };
    let input = format!(
        "{}\n\nResponda em português. {mode}\n\nPedido:\n{prompt}",
        profile.instruction_document()
    );
    child
        .stdin
        .take()
        .ok_or("Entrada indisponível.")?
        .write_all(input.as_bytes())
        .await
        .map_err(|_| "O Codex interrompeu a entrada.")?;
    let result = timeout(
        Duration::from_secs(if works { 1200 } else { 180 }),
        child.wait_with_output(),
    )
    .await
    .map_err(|_| "O Codex excedeu o tempo desta tarefa.")?
    .map_err(|_| "O Codex foi interrompido.")?;
    let answer = String::from_utf8_lossy(&result.stdout);
    if !result.status.success() || answer.trim().is_empty() {
        return Err(
            "Codex sem resposta. Confira o login, o modelo, a rede e os limites do ChatGPT.".into(),
        );
    }
    Ok(answer.trim().chars().take(30000).collect())
}
