use crate::profile::AgentProfile;
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::time::Duration;

pub fn configured(profile: &AgentProfile) -> bool {
    matches!(
        profile.connection.as_str(),
        "openai-api" | "claude-api" | "codex" | "nim" | "claude-code"
    )
}

pub async fn complete(profile: &AgentProfile, prompt: &str) -> Result<String, String> {
    if profile.connection == "claude-code" {
        return crate::claude_code::complete(profile, prompt).await;
    }
    if profile.connection == "codex" {
        return crate::codex::complete(profile, prompt).await;
    }
    let anthropic = profile.connection == "claude-api";
    let key_name = if anthropic {
        "ORQUESTRA_ANTHROPIC_API_KEY"
    } else {
        "ORQUESTRA_OPENAI_API_KEY"
    };
    let key = std::env::var(key_name)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| format!("Configure {key_name} para conectar este agente."))?;
    static SHARED: crate::http::Shared = crate::http::Shared::new();
    let client = crate::http::shared(&SHARED, || {
        reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(60))
            .pool_idle_timeout(Duration::from_secs(30))
            .build()
            .expect("Cliente da API")
    });
    let instruction = profile.instruction_document();
    let request = if anthropic {
        client
            .post("https://api.anthropic.com/v1/messages")
            .header("x-api-key", key.trim())
            .header("anthropic-version", "2023-06-01")
            .json(
                &json!({"model":profile.model,"system":instruction,"max_tokens":1024,
                "messages":[{"role":"user","content":prompt}]}),
            )
    } else {
        client.post("https://api.openai.com/v1/chat/completions")
            .bearer_auth(key.trim())
            .json(&json!({"model":profile.model,"max_completion_tokens":1024,
                "messages":[{"role":"developer","content":instruction},{"role":"user","content":prompt}]}))
    };
    let response = request.send().await.map_err(|_| "A API não respondeu.")?;
    if !response.status().is_success() {
        return Err(match response.status().as_u16() {
            401 | 403 => "A API recusou a chave ou o acesso ao modelo.",
            429 => "A API atingiu a quota ou o limite de requisições.",
            400 | 404 => "Confira o identificador e a disponibilidade do modelo na API.",
            _ => "A API não concluiu a solicitação.",
        }
        .into());
    }
    let mut stream = response.bytes_stream();
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| "A resposta da API foi interrompida.")?;
        if bytes.len() + chunk.len() > 128 * 1024 {
            return Err("A resposta da API excedeu o limite de tamanho.".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    let response: Value =
        serde_json::from_slice(&bytes).map_err(|_| "A API retornou uma resposta inválida.")?;
    text(&response, anthropic)
}

fn text(response: &Value, anthropic: bool) -> Result<String, String> {
    let answer = if anthropic {
        response["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|block| block["type"] == "text")
            .filter_map(|block| block["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        response["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    };
    if answer.trim().is_empty() {
        return Err("A API não retornou uma resposta de texto.".into());
    }
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_text_from_both_apis() {
        assert_eq!(
            text(&json!({"choices":[{"message":{"content":"GPT"}}]}), false).unwrap(),
            "GPT"
        );
        assert_eq!(text(&json!({"content":[{"type":"thinking","text":"interno"},{"type":"text","text":"Claude"}]}), true).unwrap(), "Claude");
    }
}

#[tauri::command]
pub async fn claude_models() -> Result<Vec<(String, String)>, String> {
    let key = std::env::var("ORQUESTRA_ANTHROPIC_API_KEY")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .ok_or("Claude Opus · requer chave da API Anthropic")?;
    let unavailable = "Claude Opus · acesso não confirmado";
    let response: Value = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(6))
        .build()
        .map_err(|_| unavailable)?
        .get("https://api.anthropic.com/v1/models?limit=100")
        .header("x-api-key", key.trim())
        .header("anthropic-version", "2023-06-01")
        .send()
        .await
        .map_err(|_| unavailable)?
        .error_for_status()
        .map_err(|_| unavailable)?
        .json()
        .await
        .map_err(|_| unavailable)?;
    Ok(response["data"]
        .as_array()
        .ok_or(unavailable)?
        .iter()
        .filter_map(|entry| {
            let id = entry["id"].as_str()?;
            if !id.starts_with("claude-") {
                return None;
            }
            Some((
                id.to_owned(),
                entry["display_name"].as_str().unwrap_or(id).to_owned(),
            ))
        })
        .collect())
}
