use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::watch;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunRequest {
    pub run_id: String,
    pub session_id: String,
    pub message_id: String,
    pub prompt: String,
    #[serde(default)]
    pub attachment: Option<String>,
    /// The attached photo itself, for models that see.
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub engine: String,
    #[serde(default = "default_agent")]
    pub agent_id: String,
}

fn default_agent() -> String {
    "sol".into()
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunEvent {
    pub run_id: String,
    pub session_id: String,
    pub message_id: String,
    pub sequence: u32,
    #[serde(flatten)]
    pub kind: EventKind,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventKind {
    Started,
    ToolRequest {
        activity: crate::tools::Activity,
        requires_approval: bool,
    },
    ToolResult {
        activity: crate::tools::Activity,
    },
    Delta {
        text: String,
    },
    Completed,
    Cancelled,
    Failed {
        message: String,
    },
}

struct Entry {
    session_id: String,
    cancel: watch::Sender<bool>,
}

#[derive(Clone, Default)]
pub struct RunManager(Arc<Mutex<HashMap<String, Entry>>>);

impl RunManager {
    pub fn register(&self, request: &RunRequest) -> Result<watch::Receiver<bool>, String> {
        for id in [&request.run_id, &request.session_id, &request.message_id] {
            if id.is_empty()
                || id.len() > 128
                || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            {
                return Err("Identificador de execução inválido.".into());
            }
        }
        if request.prompt.trim().is_empty() || request.prompt.encode_utf16().count() > 8000 {
            return Err("Envie uma mensagem com até 8.000 caracteres.".into());
        }
        let mut runs = self
            .0
            .lock()
            .map_err(|_| "O estado da execução está indisponível.")?;
        if runs.contains_key(&request.run_id)
            || runs.values().any(|r| r.session_id == request.session_id)
        {
            return Err("Já existe uma resposta em andamento nesta conversa.".into());
        }
        if runs.len() >= 8 {
            return Err("Há muitas respostas em andamento.".into());
        }
        let (cancel, receiver) = watch::channel(false);
        runs.insert(
            request.run_id.clone(),
            Entry {
                session_id: request.session_id.clone(),
                cancel,
            },
        );
        Ok(receiver)
    }

    // Completion and cancellation share the lock: exactly one terminal outcome wins.
    pub(crate) fn finish(&self, run_id: &str) -> EventKind {
        let Ok(mut runs) = self.0.lock() else {
            return EventKind::Cancelled;
        };
        match runs.remove(run_id) {
            Some(entry) if !*entry.cancel.borrow() => EventKind::Completed,
            _ => EventKind::Cancelled,
        }
    }

    pub fn cancel(&self, run_id: &str) -> Result<(), String> {
        let runs = self
            .0
            .lock()
            .map_err(|_| "O estado da execução está indisponível.")?;
        if let Some(entry) = runs.get(run_id) {
            entry.cancel.send_replace(true);
        }
        Ok(())
    }

    pub fn cancel_all(&self) {
        if let Ok(runs) = self.0.lock() {
            for entry in runs.values() {
                entry.cancel.send_replace(true);
            }
        }
    }
}

fn response(prompt: &str) -> String {
    let lower = prompt.to_lowercase();
    if lower.contains("agentes") || lower.contains("conexões") || lower.contains("orquestra") {
        return "A Orquestra ADE organiza seu trabalho por agentes, cada um com instruções, personagem, permissões e memória próprios.\n\nCada agente terá uma identidade independente da conexão usada para executá-lo. Codex, Claude, OpenCode e modelos locais serão opções de conexão.\n\nNeste primeiro movimento, estamos experimentando o chat: esta resposta é simulada e chega aos poucos. Você pode interrompê-la no botão Parar resposta e começar outra mensagem.\n\nVocê pode personalizar o assistente principal e criar seu time. Esta resposta é simulada e não executa ferramentas.".into();
    }
    format!("Vamos dar forma a essa ideia. Você trouxe:\n\n“{}”\n\nEu começaria por três perguntas:\n\n1. Que problema você quer resolver?\n2. Para quem isso faria diferença?\n3. Qual é a menor versão que já teria valor?\n\nCom essas respostas, podemos transformar a ideia em um objetivo claro e escolher o primeiro passo.\n\nEsta é uma resposta simulada para experimentar o fluxo da Orquestra ADE. Ainda não há um modelo de IA conectado.", prompt.trim())
}

pub async fn produce(
    request: RunRequest,
    mut cancellation: watch::Receiver<bool>,
    manager: RunManager,
    mut emit: impl FnMut(RunEvent) -> Result<(), ()>,
) {
    let mut sequence = 0;
    let mut send = |kind| {
        let event = RunEvent {
            run_id: request.run_id.clone(),
            session_id: request.session_id.clone(),
            message_id: request.message_id.clone(),
            sequence,
            kind,
        };
        sequence += 1;
        emit(event)
    };
    if send(EventKind::Started).is_err() {
        manager.finish(&request.run_id);
        return;
    }
    for word in response(&request.prompt).split_inclusive(char::is_whitespace) {
        if *cancellation.borrow() {
            break;
        }
        tokio::select! {
            biased;
            _ = cancellation.changed() => break,
            _ = tokio::time::sleep(Duration::from_millis(42)) => {}
        }
        if *cancellation.borrow() {
            break;
        }
        if send(EventKind::Delta {
            text: word.to_owned(),
        })
        .is_err()
        {
            manager.finish(&request.run_id);
            return;
        }
    }
    let outcome = manager.finish(&request.run_id);
    let _ = send(outcome);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> RunRequest {
        RunRequest {
            run_id: "run-1".into(),
            session_id: "session-1".into(),
            message_id: "message-1".into(),
            prompt: "Olá 🌞".into(),
            attachment: None,
            image: None,
            engine: "mock".into(),
            agent_id: "sol".into(),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn completes_in_order_and_preserves_unicode() {
        let manager = RunManager::default();
        let req = request();
        let cancel = manager.register(&req).unwrap();
        let mut events = Vec::new();
        produce(req.clone(), cancel, manager.clone(), |event| {
            events.push(event);
            Ok(())
        })
        .await;
        assert_eq!(events.first().unwrap().kind, EventKind::Started);
        assert_eq!(events.last().unwrap().kind, EventKind::Completed);
        let text: String = events
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Delta { text } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(text, response(&req.prompt));
        for (index, event) in events.iter().enumerate() {
            assert_eq!(event.sequence as usize, index);
            assert_eq!(event.run_id, req.run_id);
        }
        assert!(manager.0.lock().unwrap().is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn immediate_cancel_is_idempotent_and_allows_next_run() {
        let manager = RunManager::default();
        let req = request();
        let cancel = manager.register(&req).unwrap();
        manager.cancel(&req.run_id).unwrap();
        manager.cancel(&req.run_id).unwrap();
        let mut events = Vec::new();
        produce(req.clone(), cancel, manager.clone(), |event| {
            events.push(event.kind);
            Ok(())
        })
        .await;
        assert_eq!(events, vec![EventKind::Started, EventKind::Cancelled]);
        assert!(manager.register(&req).is_ok());
    }

    #[tokio::test(start_paused = true)]
    async fn cancellation_mid_stream_stops_further_deltas() {
        let manager = RunManager::default();
        let req = request();
        let cancel = manager.register(&req).unwrap();
        let mut events = Vec::new();
        produce(req.clone(), cancel, manager.clone(), |event| {
            if matches!(event.kind, EventKind::Delta { .. }) {
                manager.cancel(&req.run_id).unwrap();
            }
            events.push(event.kind);
            Ok(())
        })
        .await;
        assert_eq!(events.len(), 3);
        assert_eq!(events[2], EventKind::Cancelled);
        manager.cancel(&req.run_id).unwrap();
        assert!(manager.0.lock().unwrap().is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn lost_channel_releases_session() {
        let manager = RunManager::default();
        let req = request();
        let cancel = manager.register(&req).unwrap();
        produce(req.clone(), cancel, manager.clone(), |_| Err(())).await;
        assert!(manager.register(&req).is_ok());
    }

    #[test]
    fn validates_requests_and_rejects_concurrent_session() {
        let manager = RunManager::default();
        let mut req = request();
        let _receiver = manager.register(&req).unwrap();
        assert!(manager.register(&req).is_err());
        req.run_id = "run-2".into();
        assert!(manager.register(&req).is_err());
        req.session_id = "session-2".into();
        req.prompt = " ".into();
        assert!(manager.register(&req).is_err());
        req.prompt = "🌞".repeat(4001);
        assert!(manager.register(&req).is_err());
    }
}
