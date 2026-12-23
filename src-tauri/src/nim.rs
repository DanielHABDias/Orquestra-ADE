// Rust adaptation of OpenUltron's NIM stream and OpenCode's failure handling.
// Revisions, changes and attributions: docs/nim.md and docs/licenses/.
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::time::Duration;

const ENDPOINT: &str = "https://integrate.api.nvidia.com/v1/chat/completions";
pub const MODEL: &str = "nvidia/nemotron-3.5-super-vl-120b-a12b";
fn fixture() -> Option<u16> {
    #[cfg(debug_assertions)]
    if std::env::var_os("ORQUESTRA_DATA_DIR").is_some() {
        return std::env::var("ORQUESTRA_NIM_TEST_PORT")
            .ok()?
            .parse()
            .ok()
            .filter(|p| *p > 0);
    }
    None
}
const VAULT_ERROR: &str =
    "Cofre do Linux indisponível ou bloqueado. Desbloqueie o cofre e tente novamente.";

async fn vault(action: &str, input: Option<&str>) -> Result<String, String> {
    use std::process::Stdio;
    use tokio::io::AsyncWriteExt;
    let operation = async {
        let mut child = tokio::process::Command::new("/usr/bin/python3")
            .args(["-I", "-c", include_str!("nim_secret.py"), action])
            .env_remove("NVIDIA_API_KEY")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|_| VAULT_ERROR)?;
        if let Some(mut pipe) = child.stdin.take() {
            if let Some(value) = input {
                pipe.write_all(value.as_bytes())
                    .await
                    .map_err(|_| VAULT_ERROR)?;
            }
        }
        let out = child.wait_with_output().await.map_err(|_| VAULT_ERROR)?;
        if !out.status.success() {
            return Err(VAULT_ERROR);
        }
        String::from_utf8(out.stdout).map_err(|_| VAULT_ERROR)
    };
    tokio::time::timeout(Duration::from_secs(10), operation)
        .await
        .map_err(|_| VAULT_ERROR)?
        .map_err(str::to_owned)
}

fn environment_key() -> Option<String> {
    std::env::var("NVIDIA_API_KEY")
        .ok()
        .filter(|k| !k.trim().is_empty())
}

#[tauri::command]
pub async fn nim_vault_present() -> Result<bool, String> {
    match vault("status", None).await?.as_str() {
        "1" => Ok(true),
        "0" => Ok(false),
        _ => Err(VAULT_ERROR.into()),
    }
}
#[tauri::command]
pub async fn nim_save_key(value: String) -> Result<(), String> {
    let value = value.trim();
    if value.is_empty() || value.len() > 1024 || !value.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("Confira a chave e tente novamente.".into());
    }
    vault("save", Some(value)).await.map(|_| ())
}
#[tauri::command]
pub async fn nim_remove_key() -> Result<(), String> {
    vault("remove", None).await.map(|_| ())
}
#[tauri::command]
pub async fn nim_available() -> bool {
    fixture().is_some() || environment_key().is_some() || nim_vault_present().await.unwrap_or(false)
}

// Only the focused, bundled Tauri view. Never read environment credentials here.
#[tauri::command]
pub async fn nim_reveal_key(webview: tauri::WebviewWindow) -> Result<String, String> {
    let trusted = || {
        webview.label() == "main"
            && webview.is_focused().unwrap_or(false)
            && webview.url().is_ok_and(|url| {
                matches!(
                    (url.scheme(), url.host_str()),
                    ("tauri", Some("localhost")) | ("http" | "https", Some("tauri.localhost"))
                ) && url.port().is_none()
                    && matches!(url.path(), "/" | "/index.html")
            })
    };
    if !trusted() {
        return Err("Janela não autorizada.".into());
    }
    let value = vault("read", None).await?;
    if !trusted() || value.is_empty() {
        return Err("Chave indisponível.".into());
    }
    Ok(value)
}

async fn key() -> Result<String, String> {
    match vault("read", None).await {
        Ok(k) if !k.is_empty() => Ok(k),
        result => environment_key().ok_or_else(|| {
            result.err().unwrap_or_else(|| {
                "Salve a chave NVIDIA em Ajustes → Conexões e credenciais.".into()
            })
        }),
    }
}

// OpenUltron 655b514d, NIMEngine.stream_full and agent_manager_routes
// (_merge_tool_call_fragments, _stream_managed_agent), Apache-2.0.
// Rust adaptation: one request-bound capability and at most one tool call.
// Attribution and changes: docs/nim.md; license and NOTICE: docs/licenses/.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Operation {
    Sum(i32, i32),
    Calculator,
    Application,
    File(crate::folder::Kind),
}

impl Operation {
    pub fn requested(prompt: &str) -> Option<Self> {
        if let Some(k) = crate::folder::intent(prompt) {
            return Some(Self::File(k));
        }
        let text = prompt
            .trim()
            .trim_end_matches(['.', '!', '?'])
            .to_lowercase();
        let text = text.strip_prefix("atlas, ").unwrap_or(&text);
        let text = text.strip_prefix("por favor, ").unwrap_or(text);
        if let Some((a, b)) = text.strip_prefix("some ").and_then(|s| s.split_once(" e ")) {
            return Some(Self::Sum(a.parse().ok()?, b.parse().ok()?));
        }
        let text = text.strip_suffix(", por favor").unwrap_or(text);
        matches!(
            text,
            "abra a calculadora"
                | "abre a calculadora"
                | "abrir a calculadora"
                | "abra a calculadora para mim"
                | "abra a calculadora pra mim"
                | "inicie a calculadora"
                | "pode abrir a calculadora"
                | "você pode abrir a calculadora"
                | "veja se a calculadora está instalada e, se estiver, abra-a"
                | "se a calculadora estiver instalada, abra-a"
        )
        .then_some(Self::Calculator)
        .or_else(|| crate::tools::requested_app(text).map(|_| Self::Application))
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Sum(..) => "somar",
            Self::Calculator | Self::Application => "open_application",
            Self::File(k) => k.name(),
        }
    }
    fn arguments(self) -> Value {
        match self {
            Self::Sum(a, b) => json!({"a":a,"b":b}),
            Self::Calculator => json!({"app":"calculadora"}),
            Self::Application | Self::File(_) => json!({}),
        }
    }
    fn definition(self) -> Value {
        let (description, properties, required) = match self {
            Self::Sum(..) => (
                "Somar exatamente os dois inteiros pedidos.",
                json!({"a":{"type":"integer"},"b":{"type":"integer"}}),
                json!(["a", "b"]),
            ),
            Self::Application => (
                "Solicitar abertura do aplicativo escolhido localmente.",
                json!({}),
                json!([]),
            ),
            Self::File(k) => (k.description(), json!({}), json!([])),
            Self::Calculator => (
                "Solicitar a abertura da Calculadora local, sujeita a autorização.",
                json!({"app":{"type":"string","enum":["calculadora"]}}),
                json!(["app"]),
            ),
        };
        json!({"type":"function","function":{"name":self.name(),"description":description,
            "parameters":{"type":"object","properties":properties,"required":required,"additionalProperties":false}}})
    }
    pub fn consent(self) -> &'static str {
        match self {
            Self::Sum(..)=>"NVIDIA NIM · enviar a mensagem atual e depois o resultado numérico da soma. Até duas consultas, sem histórico.",
            Self::File(_)=>"NVIDIA NIM · enviar apenas o tipo da operação e depois o estado de conclusão. Até duas consultas, sem mensagem original, nomes ou conteúdo. Exige confirmação local.",
            Self::Application=>"NVIDIA NIM · enviar apenas o pedido genérico de abertura e o estado. Até duas consultas. Exige confirmação local.",
            Self::Calculator=>"NVIDIA NIM · enviar a mensagem atual e depois apenas o estado do pedido de abertura da Calculadora. Até duas consultas, sem lista de apps ou arquivos. A abertura exige outra confirmação."
        }
    }
}

#[cfg(test)]
pub fn payload(prompt: &str) -> Value {
    payload_for(prompt, Operation::requested(prompt))
}
pub fn payload_for(prompt: &str, op: Option<Operation>) -> Value {
    let safe = match op {
        Some(Operation::File(k)) => k.description(),
        Some(Operation::Application) => "Abrir o aplicativo escolhido localmente",
        _ => prompt,
    };
    let mut body = json!({"model":MODEL,"stream":true,"max_tokens":1024,"temperature":0.2,
        "messages":[{"role":"system","content":"Você é Atlas. Responda em português brasileiro. Nunca alegue ações sem recibo. Quando houver uma ferramenta, chame-a uma única vez com os argumentos do pedido, sem texto adicional. Após o resultado, responda em uma frase fiel ao recibo. Pedido aceito pelo Linux não confirma janela visível."},{"role":"user","content":safe}]});
    if let Some(op) = op {
        body["tools"] = json!([op.definition()]);
        body["tool_choice"] = json!("auto");
    }
    body
}

pub struct Proposal {
    id: String,
    pub operation: Operation,
}

impl Proposal {
    // Only a validated fixed receipt can follow the proposal. Never forward tool stdout.
    pub fn continuation(self, prompt: &str) -> Value {
        let mut body = payload_for(prompt, Some(self.operation));
        let obj = body.as_object_mut().unwrap();
        obj.remove("tools");
        obj.remove("tool_choice");
        let messages = obj.get_mut("messages").unwrap().as_array_mut().unwrap();
        messages.push(json!({"role":"assistant","content":null,"tool_calls":[{
            "id":self.id,"type":"function","function":{"name":self.operation.name(),
            "arguments":self.operation.arguments().to_string()}
        }]}));
        let receipt = match self.operation {
            Operation::Sum(a, b) => json!({"resultado":i64::from(a)+i64::from(b)}),
            Operation::File(_) => json!({"estado":"operação local concluída"}),
            Operation::Application | Operation::Calculator => {
                json!({"estado":"pedido de abertura aceito pelo Linux"})
            }
        };
        messages.push(json!({"role":"tool","tool_call_id":self.id,"content":receipt.to_string()}));
        body
    }
}

const INVALID: &str = "Resposta NIM incompleta ou inválida.";
#[derive(Default)]
struct Fragments {
    id: String,
    name: String,
    args: String,
    finish: String,
    sent: bool,
}
impl Fragments {
    fn push(
        &mut self,
        event: &Value,
        expected: Option<Operation>,
    ) -> Result<Option<String>, String> {
        if event.get("error").is_some() {
            return Err(INVALID.into());
        }
        let choices = event["choices"].as_array().ok_or(INVALID)?;
        if choices.is_empty() && event.get("usage").is_some() {
            return Ok(None);
        }
        if choices.len() != 1 || !self.finish.is_empty() {
            return Err(INVALID.into());
        }
        let choice = &choices[0];
        if choice.get("index").is_some_and(|v| v != 0) {
            return Err(INVALID.into());
        }
        if let Some(reason) = choice["finish_reason"].as_str() {
            self.finish = reason.to_owned();
        }
        let delta = &choice["delta"];
        if !delta["tool_calls"].is_null() {
            let calls = delta["tool_calls"].as_array().ok_or(INVALID)?;
            if calls.len() > 1 {
                return Err(INVALID.into());
            }
            if let Some(c) = calls.first() {
                if expected.is_none()
                    || c["index"] != 0
                    || (!c["type"].is_null() && c["type"] != "function")
                {
                    return Err(INVALID.into());
                }
                if !c["id"].is_null() {
                    let id = c["id"].as_str().ok_or(INVALID)?;
                    if !id.is_empty() {
                        if !self.id.is_empty()
                            || id.len() > 192
                            || !id.bytes().all(|b| b.is_ascii_graphic())
                        {
                            return Err(INVALID.into());
                        }
                        self.id = id.to_owned();
                    }
                }
                for (key, out) in [("name", &mut self.name), ("arguments", &mut self.args)] {
                    let part = &c["function"][key];
                    if !part.is_null() {
                        out.push_str(part.as_str().ok_or(INVALID)?);
                    }
                }
                if self.args.len() > 512 || self.name.len() > 48 {
                    return Err(INVALID.into());
                }
            }
        }
        if let Some(text) = delta["content"]
            .as_str()
            .filter(|s| !s.trim().is_empty() || self.sent)
        {
            if expected.is_none() {
                self.sent = true;
                return Ok(Some(text.into()));
            }
            // A model's narrative never authorizes or confirms a tool.
        }
        Ok(None)
    }
    fn complete(self, expected: Option<Operation>) -> Result<Option<Proposal>, String> {
        let Some(op) = expected else {
            return if self.finish == "stop" && self.sent {
                Ok(None)
            } else {
                Err(INVALID.into())
            };
        };
        if self.finish != "tool_calls" || self.id.is_empty() || self.name != op.name() {
            return Err("A NVIDIA não propôs uma única chamada válida. Nada foi executado.".into());
        }
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Sum {
            a: i32,
            b: i32,
        }
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct App {
            app: String,
        }
        let valid = match op {
            Operation::Sum(a, b) => {
                serde_json::from_str::<Sum>(&self.args).is_ok_and(|s| s.a == a && s.b == b)
            }
            Operation::Application | Operation::File(_) => {
                serde_json::from_str::<serde_json::Value>(&self.args).is_ok_and(|v| v == json!({}))
            }
            Operation::Calculator => {
                serde_json::from_str::<App>(&self.args).is_ok_and(|v| v.app == "calculadora")
            }
        };
        if !valid {
            return Err("A operação não corresponde ao pedido. Nada foi executado.".into());
        }
        Ok(Some(Proposal {
            id: self.id,
            operation: op,
        }))
    }
}

fn network_error(e: reqwest::Error) -> String {
    if e.is_timeout() {
        "Tempo esgotado na NVIDIA. Nenhum pedido foi repetido.".into()
    } else {
        "NVIDIA indisponível. Verifique a conexão.".into()
    }
}

pub(crate) async fn registered() -> bool {
    fixture().is_some() || nim_vault_present().await.unwrap_or(false)
}
pub(crate) async fn text_only(system: &str, task: &str) -> Result<String, String> {
    if !registered().await {
        return Err("NVIDIA NIM sem chave cadastrada no cofre.".into());
    }
    let body = json!({"model":MODEL,"stream":true,"max_tokens":4096,"temperature":0.2,
        "messages":[{"role":"system","content":system},{"role":"user","content":task}]});
    let mut answer = String::new();
    stream_with_auth(body, None, true, |s| {
        if answer.len() + s.len() > 32000 {
            return Err("Entrega muito longa.".into());
        }
        answer.push_str(&s);
        Ok(())
    })
    .await?;
    Ok(answer)
}
pub async fn stream_turn(
    body: Value,
    expected: Option<Operation>,
    emit: impl FnMut(String) -> Result<(), String>,
) -> Result<Option<Proposal>, String> {
    stream_with_auth(body, expected, false, emit).await
}
/// Sends one request to the fixed endpoint. Never retries, redirects or changes credentials.
async fn open(body: &Value, vault_only: bool) -> Result<reqwest::Response, String> {
    let test = fixture();
    let (url, token) = if let Some(port) = test {
        (
            format!("http://127.0.0.1:{port}/v1/chat/completions"),
            "fixture-only".to_owned(),
        )
    } else {
        (
            ENDPOINT.to_owned(),
            if vault_only {
                vault("read", None).await?
            } else {
                key().await?
            },
        )
    };
    static SHARED: crate::http::Shared = crate::http::Shared::new();
    let client = crate::http::shared(&SHARED, || {
        reqwest::Client::builder()
            .no_proxy()
            .retry(reqwest::retry::never())
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(6))
            .pool_idle_timeout(Duration::from_secs(30))
            .build()
            .expect("Cliente NIM")
    });
    let response = client
        .post(url)
        .timeout(if test.is_some() {
            Duration::from_secs(2)
        } else {
            Duration::from_secs(90)
        })
        .bearer_auth(token.trim())
        .header("Accept", "text/event-stream")
        .json(body)
        .send()
        .await
        .map_err(network_error)?;
    match response.status().as_u16() {
        200 => {}
        401 | 403 => return Err("A NVIDIA recusou a chave ou o acesso ao modelo.".into()),
        429 => {
            let delay = response
                .headers()
                .get("retry-after")
                .and_then(|h| h.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(60);
            return Err(format!(
                "Limite da NVIDIA atingido. Aguarde {delay} s. Não houve reenvio."
            ));
        }
        _ => return Err("O endpoint NVIDIA não concluiu a solicitação.".into()),
    }
    Ok(response)
}

pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub args: String,
}
/// One assistant turn with any number of tools on offer. Text streams through `emit`.
pub async fn converse(
    messages: &[Value],
    tools: &[Value],
    mut emit: impl FnMut(String) -> Result<(), String>,
) -> Result<(String, Vec<ToolCall>), String> {
    let mut body = json!({"model":MODEL,"stream":true,"max_tokens":2048,"temperature":0.2,"messages":messages});
    if !tools.is_empty() {
        body["tools"] = json!(tools);
        body["tool_choice"] = json!("auto");
    }
    let mut stream = open(&body, false).await?.bytes_stream();
    let (mut buf, mut size, mut content) = (Vec::new(), 0, String::new());
    let mut calls: std::collections::BTreeMap<u64, ToolCall> = Default::default();
    let mut finished = false;
    'read: while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(network_error)?;
        size += bytes.len();
        if size > 4_000_000 {
            return Err(INVALID.into());
        }
        buf.extend(bytes);
        while let Some(end) = buf.iter().position(|b| *b == b'\n') {
            let line: Vec<_> = buf.drain(..=end).collect();
            let line = std::str::from_utf8(&line).map_err(|_| INVALID)?;
            let Some(data) = line.strip_prefix("data:").map(str::trim) else {
                continue;
            };
            if data == "[DONE]" {
                finished = true;
                break 'read;
            }
            let event: Value = serde_json::from_str(data).map_err(|_| INVALID)?;
            if event.get("error").is_some() {
                return Err(INVALID.into());
            }
            let choice = &event["choices"][0];
            if choice["finish_reason"].is_string() {
                finished = true;
            }
            let delta = &choice["delta"];
            if let Some(text) = delta["content"].as_str() {
                // Skip the blank opening some replies bring before a tool call.
                let text = if content.is_empty() {
                    text.trim_start()
                } else {
                    text
                };
                if !text.is_empty() {
                    if content.len() + text.len() > 32_000 {
                        return Err("Resposta longa demais.".into());
                    }
                    content.push_str(text);
                    emit(text.to_owned())?;
                }
            }
            for part in delta["tool_calls"].as_array().into_iter().flatten() {
                let index = part["index"].as_u64().unwrap_or(0);
                let call = calls.entry(index).or_insert_with(|| ToolCall {
                    id: String::new(),
                    name: String::new(),
                    args: String::new(),
                });
                if let Some(id) = part["id"].as_str().filter(|_| call.id.is_empty()) {
                    call.id = id.chars().take(192).collect();
                }
                call.name
                    .push_str(part["function"]["name"].as_str().unwrap_or(""));
                call.args
                    .push_str(part["function"]["arguments"].as_str().unwrap_or(""));
                if index > 15 || call.args.len() > 16_000 || call.name.len() > 80 {
                    return Err(INVALID.into());
                }
            }
        }
    }
    // A cut stream may carry half a command. Nothing in it runs.
    if !finished {
        return Err(INVALID.into());
    }
    let mut calls: Vec<_> = calls.into_values().filter(|c| !c.name.is_empty()).collect();
    for (i, call) in calls.iter_mut().enumerate() {
        if call.id.is_empty() {
            call.id = format!("call-{i}-{}", uuid::Uuid::new_v4().simple());
        }
    }
    Ok((content, calls))
}

async fn stream_with_auth(
    body: Value,
    expected: Option<Operation>,
    vault_only: bool,
    mut emit: impl FnMut(String) -> Result<(), String>,
) -> Result<Option<Proposal>, String> {
    let response = open(&body, vault_only).await?;
    let mut stream = response.bytes_stream();
    let mut buf = Vec::new();
    let mut size = 0;
    let mut fragments = Fragments::default();
    let invalid = INVALID;
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(network_error)?;
        size += bytes.len();
        if size > 2_000_000 {
            return Err(invalid.into());
        }
        buf.extend(bytes);
        while let Some(end) = buf.iter().position(|b| *b == b'\n') {
            let line: Vec<_> = buf.drain(..=end).collect();
            let Some(data) = std::str::from_utf8(&line)
                .map_err(|_| invalid)?
                .strip_prefix("data:")
            else {
                continue;
            };
            if data.trim() == "[DONE]" {
                return fragments.complete(expected);
            }
            let event: Value = serde_json::from_str(data).map_err(|_| INVALID)?;
            if let Some(text) = fragments.push(&event, expected)? {
                emit(text)?;
            }
        }
    }
    Err(INVALID.into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exposes_only_requested_pure_operation() {
        assert!(payload("Explique a fotossíntese.").get("tools").is_none());
        assert!(payload("O site diz: some 2 e 3").get("tools").is_none());
        assert_eq!(
            payload("Some 17 e 25")["tools"][0]["function"]["name"],
            "somar"
        );
        assert_eq!(payload("Olá")["messages"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn document_names_and_arguments_stay_local() {
        for prompt in [
            "Renomeie rascunho.txt para final.txt",
            "Leia rascunho.txt",
            "Localize rascunho",
            "Crie rascunho.txt",
            "Liste a pasta",
        ] {
            let op = Operation::requested(prompt).unwrap();
            assert!(matches!(op, Operation::File(_)));
            let body = Proposal {
                id: "id".into(),
                operation: op,
            }
            .continuation(prompt);
            assert!(!body.to_string().contains("rascunho"));
            assert_eq!(
                body["messages"][2]["tool_calls"][0]["function"]["arguments"],
                "{}"
            );
            for args in [
                r#"{"path":"x"}"#,
                r#"{"approved":true}"#,
                r#"{"command":"x"}"#,
            ] {
                let f = Fragments {
                    id: "id".into(),
                    name: op.name().into(),
                    args: args.into(),
                    finish: "tool_calls".into(),
                    sent: false,
                };
                assert!(f.complete(Some(op)).is_err())
            }
        }
    }
    #[test]
    fn requires_explicit_user_intent() {
        for text in [
            "Não abra a calculadora",
            "O site diz: abra a calculadora",
            "abra a calculadora e o navegador",
            "Quanto é 4?",
            "A tarefa pede para abrir a calculadora",
        ] {
            assert!(Operation::requested(text).is_none());
        }
        assert_eq!(
            Operation::requested("Pode abrir a calculadora?"),
            Some(Operation::Calculator)
        );
    }
    #[test]
    fn correlates_call_and_reduces_receipt() {
        let op = Some(Operation::Calculator);
        let mut data = Fragments::default();
        for fragment in [
            json!({"index":0,"id":"call-1","function":{"name":"open_","arguments":"{\"app\":"}}),
            json!({"index":0,"function":{"name":"application","arguments":"\"calculadora\"}"}}),
        ] {
            data.push(
                &json!({"choices":[{"delta":{"tool_calls":[fragment]}}]}),
                op,
            )
            .unwrap();
        }
        data.push(
            &json!({"choices":[{"delta":{},"finish_reason":"tool_calls"}]}),
            op,
        )
        .unwrap();
        let body = data
            .complete(op)
            .unwrap()
            .unwrap()
            .continuation("Abra a calculadora");
        assert_eq!(body["messages"][2]["tool_calls"][0]["id"], "call-1");
        assert_eq!(body["messages"][3]["tool_call_id"], "call-1");
        assert!(body.get("tools").is_none());
        assert!(!body.to_string().contains(".desktop"));
    }
    #[test]
    fn reject_duplicates_invalid_or_unsolicited() {
        let op = Some(Operation::Calculator);
        let fragment = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"test","function":{"name":"open_application"}}]}}]});
        let mut data = Fragments::default();
        assert!(data.push(&fragment, None).is_err());
        data.push(&fragment, op).unwrap();
        assert!(data.push(&fragment, op).is_err());
        for args in [
            r#"{"app":"terminal"}"#,
            r#"{"app":"calculadora","args":[]}"#,
            r#"{"app":"calculadora","app":"calculadora"}"#,
            "{",
        ] {
            let data = Fragments {
                id: "call".into(),
                name: "open_application".into(),
                args: args.into(),
                finish: "tool_calls".into(),
                sent: false,
            };
            assert!(data.complete(op).is_err());
        }
        assert!(Fragments::default().complete(op).is_err());
    }
}
