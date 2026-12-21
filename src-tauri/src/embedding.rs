use crate::memory::MemoryStore;
use rusqlite::params;
use serde::Serialize;
use serde_json::{json, Value};
const ENDPOINT: &str = "http://127.0.0.1:8088";
const MODEL: &str = "Qwen3-Embedding-0.6B-Q8_0-v1";
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbeddingStatus {
    pub available: bool,
    pub indexed: usize,
    pub model: &'static str,
}
fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .no_proxy()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .expect("Cliente de embeddings")
}
pub async fn available() -> bool {
    client()
        .get(format!("{ENDPOINT}/health"))
        .timeout(std::time::Duration::from_secs(2))
        .send()
        .await
        .map(|r| r.status().is_success())
        .unwrap_or(false)
}
async fn encode(input: Vec<String>) -> Result<Vec<Vec<f32>>, String> {
    let body: Value = client()
        .post(format!("{ENDPOINT}/v1/embeddings"))
        .json(&json!({"model":"orquestra-memory","input":input,"encoding_format":"float"}))
        .send()
        .await
        .map_err(|_| "O encoder local não está disponível.".to_owned())?
        .error_for_status()
        .map_err(|_| "O encoder local recusou a entrada.".to_owned())?
        .json()
        .await
        .map_err(|_| "Resposta de embeddings inválida.".to_owned())?;
    let mut rows = body["data"]
        .as_array()
        .ok_or("Embeddings ausentes.")?
        .clone();
    rows.sort_by_key(|v| v["index"].as_u64().unwrap_or(0));
    rows.iter()
        .map(|row| {
            let values: Vec<f32> = row["embedding"]
                .as_array()
                .ok_or("Vetor ausente.")?
                .iter()
                .map(|v| {
                    v.as_f64()
                        .map(|n| n as f32)
                        .filter(|v| v.is_finite())
                        .ok_or("Vetor inválido.")
                })
                .collect::<Result<_, _>>()?;
            if values.is_empty() || values.len() > 4096 {
                return Err("Dimensão de vetor inválida.".into());
            }
            Ok(values)
        })
        .collect()
}
#[derive(Clone)]
struct Source {
    kind: String,
    id: String,
    body: String,
}
fn candidates(store: &MemoryStore) -> Result<Vec<Source>, String> {
    let conn = store.connect()?;
    let mut stmt=conn.prepare("SELECT 'note',id,substr(content,1,1200) FROM memories WHERE agent_id=? UNION ALL SELECT 'message',m.id,substr(m.text,1,1200) FROM messages m JOIN conversations c ON c.id=m.session_id WHERE c.agent_id=? AND m.role='user' ORDER BY 2").map_err(|_|"Índice indisponível.")?;
    let rows = stmt
        .query_map(params![store.agent_id(), store.agent_id()], |r| {
            Ok(Source {
                kind: r.get(0)?,
                id: r.get(1)?,
                body: r.get(2)?,
            })
        })
        .map_err(|_| "Índice indisponível.")?;
    let mut pending = Vec::new();
    for row in rows {
        let source = row.map_err(|_| "Índice inválido.")?;
        let indexed:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM embeddings WHERE agent_id=? AND source_kind=? AND source_id=? AND model=? AND body=?)",params![store.agent_id(),source.kind,source.id,MODEL,source.body],|r|r.get(0)).map_err(|_|"Índice indisponível.")?;
        if !indexed {
            pending.push(source);
            if pending.len() >= 64 {
                break;
            }
        }
    }
    Ok(pending)
}
pub async fn index(store: MemoryStore) -> Result<usize, String> {
    if !available().await {
        return Err("Encoder local não iniciado.".into());
    }
    let copy = store.clone();
    let sources = tauri::async_runtime::spawn_blocking(move || candidates(&copy))
        .await
        .map_err(|_| "Indexação interrompida.")??;
    let mut count = 0;
    for batch in sources.chunks(8) {
        let vectors = encode(batch.iter().map(|s| s.body.clone()).collect()).await?;
        if vectors.len() != batch.len() {
            return Err("Quantidade de vetores inválida.".into());
        }
        let rows: Vec<_> = batch.iter().cloned().zip(vectors).collect();
        let copy = store.clone();
        count+=tauri::async_runtime::spawn_blocking(move||->Result<usize,String>{let mut connection=copy.connect()?;let tx=connection.transaction().map_err(|_|"Índice indisponível.")?;let mut saved=0;for(source,vector)in rows{let exists:bool=if source.kind=="note"{tx.query_row("SELECT EXISTS(SELECT 1 FROM memories WHERE id=? AND agent_id=?)",params![source.id,copy.agent_id()],|r|r.get(0))}else{tx.query_row("SELECT EXISTS(SELECT 1 FROM messages m JOIN conversations c ON c.id=m.session_id WHERE m.id=? AND c.agent_id=?)",params![source.id,copy.agent_id()],|r|r.get(0))}.map_err(|_|"Fonte indisponível.")?;if !exists{continue;}tx.execute("INSERT INTO embeddings(agent_id,source_kind,source_id,model,body,vector) VALUES(?,?,?,?,?,?) ON CONFLICT(agent_id,source_kind,source_id,model) DO UPDATE SET body=excluded.body,vector=excluded.vector",params![copy.agent_id(),source.kind,source.id,MODEL,source.body,serde_json::to_string(&vector).map_err(|_|"Vetor inválido.")?]).map_err(|_|"Não foi possível salvar o vetor.")?;saved+=1;}tx.commit().map_err(|_|"Não foi possível salvar o índice.")?;Ok(saved)}).await.map_err(|_|"Indexação interrompida.")??;
    }
    Ok(count)
}
fn cosine(a: &[f32], b: &[f32]) -> Option<f32> {
    if a.len() != b.len() || a.is_empty() {
        return None;
    }
    let (mut dot, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        dot += x * y;
        aa += x * x;
        bb += y * y;
    }
    let score = dot / (aa.sqrt() * bb.sqrt());
    score.is_finite().then_some(score)
}
pub async fn recall(store: MemoryStore, query: String) -> Result<Vec<String>, String> {
    let vectors = encode(vec![format!(
        "Instruct: Retrieve relevant personal memories and prior user messages.\nQuery: {query}"
    )])
    .await?;
    let vector = vectors.into_iter().next().ok_or("Vetor ausente.")?;
    tauri::async_runtime::spawn_blocking(move || {
        let conn = store.connect()?;
        let mut stmt = conn
            .prepare("SELECT body,vector FROM embeddings WHERE agent_id=? AND model=? LIMIT 2000")
            .map_err(|_| "Índice indisponível.")?;
        let rows = stmt
            .query_map(params![store.agent_id(), MODEL], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(|_| "Índice indisponível.")?;
        let mut ranked = Vec::new();
        for row in rows {
            let (body, json) = row.map_err(|_| "Índice inválido.")?;
            if let Ok(other) = serde_json::from_str::<Vec<f32>>(&json) {
                if let Some(score) = cosine(&vector, &other) {
                    if score > 0.45 {
                        ranked.push((score, body));
                    }
                }
            }
        }
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        Ok(ranked
            .into_iter()
            .take(3)
            .map(|(_, body)| {
                format!(
                    "Lembrança recuperada: {}",
                    body.chars().take(300).collect::<String>()
                )
            })
            .collect())
    })
    .await
    .map_err(|_| "Busca semântica interrompida.".to_owned())?
}
pub async fn status(store: MemoryStore) -> EmbeddingStatus {
    let online = available().await;
    let count = tauri::async_runtime::spawn_blocking(move || {
        store.connect().and_then(|c| {
            c.query_row(
                "SELECT COUNT(*) FROM embeddings WHERE agent_id=? AND model=?",
                params![store.agent_id(), MODEL],
                |r| r.get::<_, i64>(0),
            )
            .map_err(|_| "Índice indisponível.".into())
        })
    })
    .await
    .ok()
    .and_then(Result::ok)
    .unwrap_or(0);
    EmbeddingStatus {
        available: online,
        indexed: count as usize,
        model: MODEL,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn similarity_rejects_wrong_dimensions_and_zero_vectors() {
        assert_eq!(cosine(&[1., 0.], &[1., 0.]), Some(1.));
        assert_eq!(cosine(&[1.], &[1., 0.]), None);
        assert_eq!(cosine(&[0., 0.], &[1., 0.]), None);
    }
}
