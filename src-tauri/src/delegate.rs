use crate::{
    memory::{MemoryStore, SavedMessage},
    profile::PRINCIPAL_ID,
    tools::ToolOutput,
};
use serde_json::{json, Value};
pub async fn run(store: MemoryStore, target: String, task: String) -> Result<ToolOutput, String> {
    if target == PRINCIPAL_ID || task.len() > 4000 {
        return Err("Escolha outro agente e uma tarefa de até 4.000 caracteres.".into());
    }
    let profile = store.profile(&target)?;
    if profile.connection != "local" {
        return Err(format!("A conexão {} deste agente ainda não está integrada. Configure um modelo local para executar agora.",profile.connection));
    }
    let scoped = store.scoped(&target)?;
    let copy = scoped.clone();
    let query = task.clone();
    let notes = tauri::async_runtime::spawn_blocking(move || copy.context(&query, ""))
        .await
        .map_err(|_| "Memória do agente indisponível.")??;
    let system=format!("Você é {}. {}. Responda em português. Esta tarefa delegada não executa ferramentas. Não afirme ler arquivos ou pesquisar. Contexto pessoal deste agente: {}",profile.name,profile.instruction_document(),notes.join("\n"));
    let value:Value=reqwest::Client::builder().no_proxy().timeout(std::time::Duration::from_secs(60)).build().map_err(|_|"Cliente local indisponível.")?.post(format!("{}/v1/chat/completions", crate::local::endpoint())).json(&json!({"model":profile.model,"messages":[{"role":"system","content":system},{"role":"user","content":task}],"max_tokens":512,"temperature":0.3})).send().await.map_err(|_|"O modelo do agente não respondeu.")?.error_for_status().map_err(|_|"Confira o modelo configurado no agente.")?.json().await.map_err(|_|"Resposta do agente inválida.")?;
    let answer = value["choices"][0]["message"]["content"]
        .as_str()
        .ok_or("O agente não retornou texto.")?
        .to_owned();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let messages = vec![
        SavedMessage {
            id: format!("delegate-{stamp}-u"),
            role: "user".into(),
            text: task,
            status: "completed".into(),
            tools: vec![],
        },
        SavedMessage {
            id: format!("delegate-{stamp}-a"),
            role: "assistant".into(),
            text: answer.clone(),
            status: "completed".into(),
            tools: vec![],
        },
    ];
    let index_store = scoped.clone();
    tauri::async_runtime::spawn_blocking(move || scoped.append_turn(&messages))
        .await
        .map_err(|_| "Não foi possível guardar a tarefa do agente.")??;
    tauri::async_runtime::spawn(async move {
        let _ = crate::embedding::index(index_store).await;
    });
    Ok(ToolOutput {
        text: format!("Resposta de {}:\n{answer}", profile.name),
        screenshot: None,
    })
}
