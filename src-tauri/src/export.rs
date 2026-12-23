use crate::{memory::MemoryStore, profile::PRINCIPAL_ID};
use serde_json::{json, Value};
use std::{io::Write, path::PathBuf};

fn valid(name: &str) -> bool {
    name.len() <= 100
        && name
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        && matches!(
            name.rsplit_once('.').map(|(_, ext)| ext),
            Some("java" | "js" | "ts" | "py" | "rs" | "sql" | "txt" | "md" | "json" | "cbl")
        )
}
fn directory(store: &MemoryStore) -> Result<PathBuf, String> {
    if std::env::var_os("ORQUESTRA_DATA_DIR").is_some() {
        return Ok(store.data_directory().join("Entregas"));
    }
    let home = std::env::var_os("HOME").ok_or("Pasta pessoal indisponível.")?;
    let docs = std::process::Command::new("/usr/bin/xdg-user-dir")
        .arg("DOCUMENTS")
        .output()
        .map_err(|_| "Documentos indisponível.")?;
    let path = PathBuf::from(String::from_utf8_lossy(&docs.stdout).trim())
        .canonicalize()
        .map_err(|_| "Verifique sua pasta Documentos.")?;
    if !docs.status.success() || !path.starts_with(&home) || path == PathBuf::from(home) {
        return Err("Verifique sua pasta Documentos.".into());
    }
    Ok(path.join("Orquestra ADE"))
}
pub fn prepare(store: &MemoryStore, text: &str) -> Result<Option<(&'static str, Value)>, String> {
    let lower = text.trim().to_lowercase();
    let Some(rest) = lower.strip_prefix("salve a resposta do ") else {
        return Ok(None);
    };
    let (target, _) = rest
        .rsplit_once(" como ")
        .ok_or("Use “Salve a resposta do agente como Exemplo.java”.")?;
    let name = text
        .split_whitespace()
        .last()
        .unwrap_or("")
        .trim_end_matches('.');
    if !valid(name) {
        return Err("Use um nome simples com extensão de código, .md ou .txt.".into());
    }
    let matches: Vec<_> = store
        .profiles()?
        .into_iter()
        .filter(|a| {
            a.id != PRINCIPAL_ID
                && !a.draft
                && (a.name.to_lowercase() == target
                    || a.name
                        .to_lowercase()
                        .split_whitespace()
                        .any(|s| s == target))
        })
        .collect();
    if matches.len() != 1 {
        return Err("Indique um agente único pelo nome.".into());
    }
    let agent = &matches[0];
    let thread = store.scoped(&agent.id)?.recent(1, 0)?;
    let answer = thread
        .last()
        .filter(|m| m.role == "assistant" && m.status == "completed")
        .ok_or("Esse agente ainda não tem uma resposta concluída.")?;
    let body = answer.text.trim();
    let code = if name.ends_with(".md") || name.ends_with(".txt") {
        body
    } else {
        let blocks: Vec<_> = body.split("```").collect();
        match blocks.as_slice() {
            [plain] => plain,
            [_, block, _] => {
                block
                    .split_once('\n')
                    .ok_or("Bloco de código incompleto.")?
                    .1
            }
            _ => return Err("Peça um único bloco de código ou salve como .md.".into()),
        }
    };
    if code.trim().is_empty() || code.len() > 32000 {
        return Err("Resposta vazia ou grande demais para salvar.".into());
    }
    Ok(Some((
        "save_answer",
        json!({"agent":agent.name,"file":name,"path":directory(store)?.join(name),"content":code}),
    )))
}

pub fn save(store: &MemoryStore, args: &Value) -> Result<String, String> {
    let name = args["file"]
        .as_str()
        .filter(|n| valid(n))
        .ok_or("Arquivo inválido.")?;
    let dir = directory(store)?;
    let file = dir.join(name);
    if json!(file) != args["path"] {
        return Err("Destino alterado. Repita o pedido.".into());
    }
    let code = args["content"].as_str().ok_or("Sem conteúdo.")?;
    if !dir.exists() {
        std::fs::create_dir(&dir).map_err(|_| "Não consegui criar a pasta.")?
    }
    if dir.is_symlink() || !dir.is_dir() {
        return Err("Pasta de destino inválida.".into());
    }
    let mut tmp = tempfile::NamedTempFile::new_in(&dir).map_err(|_| "Pasta indisponível.")?;
    tmp.write_all(code.as_bytes())
        .map_err(|_| "Falha ao gravar o conteúdo.")?;
    tmp.persist_noclobber(&file)
        .map_err(|_| "Não salvo. Confira se o arquivo já existe ou se a pasta permite gravar.")?;
    Ok(format!(
        "Arquivo criado sem executar o conteúdo: {}",
        file.display()
    ))
}
/// The whole conversation as Markdown, in Documentos/Orquestra ADE. Nothing is replaced.
#[tauri::command]
pub fn export_conversation(
    agent_id: String,
    store: tauri::State<'_, MemoryStore>,
) -> Result<String, String> {
    write_conversation(&store.scoped(&agent_id)?)
}
fn write_conversation(store: &MemoryStore) -> Result<String, String> {
    let name = store.profile(store.agent_id())?.name;
    let thread = store.thread()?;
    if thread.is_empty() {
        return Err("Esta conversa ainda está vazia.".into());
    }
    let mut text = format!("# Conversa com {name}\n");
    for m in thread {
        let who = if m.role == "user" { "Você" } else { &name };
        text.push_str(&format!("\n## {who}\n\n{}\n", m.text.trim()));
        for a in m.tools.iter().filter(|a| a.name != "attachment") {
            text.push_str(&format!("\n- {} ({})", a.name, a.status));
        }
        text.push('\n');
    }
    let safe: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || c == ' ' { c } else { '-' })
        .collect();
    let dir = directory(store)?;
    std::fs::create_dir_all(&dir).map_err(|_| "Não consegui criar a pasta.")?;
    let file = dir.join(format!(
        "{} {}.md",
        safe.trim(),
        crate::assistant::local_time(store, "%Y-%m-%d %Hh%Mm%Ss")
    ));
    let mut tmp = tempfile::NamedTempFile::new_in(&dir).map_err(|_| "Pasta indisponível.")?;
    tmp.write_all(text.as_bytes())
        .map_err(|_| "Falha ao gravar o conteúdo.")?;
    tmp.persist_noclobber(&file)
        .map_err(|_| "Não salvo. Tente de novo em um segundo.")?;
    Ok(file.display().to_string())
}
#[test]
fn rejects_paths_and_autostart() {
    for bad in [
        "../a.java",
        "a/b.js",
        ".env",
        "app.desktop",
        "cmd.sh",
        "a.java/../b.java",
    ] {
        assert!(!valid(bad))
    }
    assert!(valid("CalculoMediaTest.java"));
}
