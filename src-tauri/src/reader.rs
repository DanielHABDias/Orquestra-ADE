//! A dedicated, read-only WebKit window per authorized URL. No browser profile or global input.
use crate::tools::fetch_page;
use serde_json::{json, Value};
use std::{collections::HashMap, process::Stdio, sync::OnceLock, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdout, Command},
    sync::Mutex,
    time::timeout,
};
const INVALID: &str = "Use uma URL HTTPS pública, sem credenciais, parâmetros ou fragmentos.";
const UNAVAILABLE: &str =
    "Leitor indisponível ou fechado. É preciso GTK 3, WebKit 4.1 e suporte local à ação.";
struct Reader {
    child: Child,
    output: BufReader<ChildStdout>,
    origin: String,
}
static READERS: OnceLock<Mutex<HashMap<String, Reader>>> = OnceLock::new();
fn registry() -> &'static Mutex<HashMap<String, Reader>> {
    READERS.get_or_init(Default::default)
}
fn url(s: &str) -> Result<reqwest::Url, String> {
    if s.len() > 1024
        || !s.is_ascii()
        || s.contains(['@', '?', '#', '\\'])
        || s.bytes()
            .any(|c| c.is_ascii_control() || c.is_ascii_whitespace())
    {
        return Err(INVALID.into());
    }
    let u = reqwest::Url::parse(s).map_err(|_| INVALID)?;
    let host = u.domain().ok_or(INVALID)?;
    if u.scheme() != "https"
        || u.port_or_known_default() != Some(443)
        || !host.contains('.')
        || host.ends_with('.')
        || [
            ".localhost",
            ".local",
            ".internal",
            ".home",
            ".lan",
            ".onion",
        ]
        .iter()
        .any(|end| host.ends_with(end))
    {
        return Err(INVALID.into());
    }
    Ok(u)
}
pub fn route(original: &str) -> Result<Option<Value>, String> {
    let s = original.trim();
    let lower = s.to_ascii_lowercase();
    let mut offset = 0;
    for prefix in ["atlas, ", "por favor, "] {
        if lower[offset..].starts_with(prefix) {
            offset += prefix.len()
        }
    }
    let low = &lower[offset..];
    for prefix in [
        "abra ",
        "abrir ",
        "abre ",
        "acesse ",
        "abra o site ",
        "abra a página ",
    ] {
        if let Some(rest) = low.strip_prefix(prefix) {
            if rest.contains("://")
                && !rest.starts_with("https://")
                && !rest.starts_with("o site ")
                && !rest.starts_with("a página ")
            {
                return Err(INVALID.into());
            }
            if rest.starts_with("https://") {
                let u = url(&s[offset + prefix.len()..])?;
                return Ok(Some(
                    json!({"action":"Abrir em leitor isolado","url":u.as_str()}),
                ));
            }
        }
    }
    if let Some(id) = low
        .strip_prefix("amplie o leitor ")
        .or_else(|| low.strip_prefix("amplie o texto do leitor "))
    {
        let id = id.trim_end_matches(['.', '!']);
        if id.len() != 12 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Informe o código do leitor exibido no chat.".into());
        }
        return Ok(Some(json!({"action":"Ampliar texto","id":id})));
    }
    Ok(None)
}
pub async fn bind(args: &mut Value) -> Result<(), String> {
    if let Some(id) = args["id"].as_str() {
        let readers = registry().lock().await;
        let reader = readers.get(id).ok_or(UNAVAILABLE)?;
        args["origem"] = json!(reader.origin);
    }
    Ok(())
}
fn visible_text(body: &str) -> String {
    let html = scraper::Html::parse_document(body);
    let selector = scraper::Selector::parse("h1,h2,h3,p,li,pre,blockquote").unwrap();
    html.select(&selector)
        .filter(|el| {
            !el.ancestors().any(|n| {
                n.value().as_element().is_some_and(|e| {
                    matches!(
                        e.name(),
                        "script" | "style" | "form" | "template" | "noscript"
                    )
                })
            })
        })
        .flat_map(|el| el.text())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .take(1200)
        .collect::<Vec<_>>()
        .join("\n")
        .chars()
        .take(30000)
        .collect()
}
impl Reader {
    async fn request(&mut self, msg: &str) -> Result<String, String> {
        timeout(Duration::from_secs(12), async {
            let input = self.child.stdin.as_mut().ok_or(UNAVAILABLE)?;
            input
                .write_all(msg.as_bytes())
                .await
                .map_err(|_| UNAVAILABLE)?;
            input.write_all(b"\n").await.map_err(|_| UNAVAILABLE)?;
            let mut line = String::new();
            self.output
                .read_line(&mut line)
                .await
                .map_err(|_| UNAVAILABLE)?;
            if line.is_empty() {
                return Err(UNAVAILABLE.to_owned());
            }
            Ok(line.trim().to_owned())
        })
        .await
        .map_err(|_| UNAVAILABLE)?
    }
}
pub async fn execute(args: &Value) -> Result<String, String> {
    if let Some(id) = args["id"].as_str() {
        let mut readers = registry().lock().await;
        let mut reader = readers.remove(id).ok_or(UNAVAILABLE)?;
        if args["origem"] != reader.origin {
            return Err(UNAVAILABLE.into());
        }
        let reply = reader.request("zoom").await?;
        readers.insert(id.to_string(), reader);
        if reply != "ZOOM" {
            return Err(
                "Ampliação indisponível ou no limite. Nenhuma tecla ou clique foi enviado.".into(),
            );
        }
        return Ok(format!("Texto ampliado no leitor {id}."));
    }
    let u = url(args["url"].as_str().ok_or(INVALID)?)?;
    let body = timeout(Duration::from_secs(18), fetch_page(u.clone(), false))
        .await
        .map_err(|_| "Tempo esgotado para abrir a página.")??;
    let text = visible_text(&body);
    if text.trim().is_empty() {
        return Err("Sem texto legível no modo isolado.".into());
    }
    let mut readers = registry().lock().await;
    readers.retain(|_, r| matches!(r.child.try_wait(), Ok(None)));
    if readers.len() >= 4 {
        return Err("Feche um leitor antes de abrir outro.".into());
    }
    let id = uuid::Uuid::new_v4().simple().to_string()[..12].to_string();
    let mut cmd = Command::new("/usr/bin/python3");
    cmd.args(["-I", "-c", include_str!("reader.py")])
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for k in [
        "NVIDIA_API_KEY",
        "ORQUESTRA_OPENAI_API_KEY",
        "OPENAI_API_KEY",
        "ANTHROPIC_API_KEY",
        "ORQUESTRA_ANTHROPIC_API_KEY",
        "CODEX_API_KEY",
    ] {
        cmd.env_remove(k);
    }
    let mut child = cmd.spawn().map_err(|_| UNAVAILABLE)?;
    let mut reader = Reader {
        output: BufReader::new(child.stdout.take().ok_or(UNAVAILABLE)?),
        child,
        origin: u.to_string(),
    };
    let ready=reader.request(&json!({"url":u.as_str(),"text":text,"id":id,"x11":std::env::var("XDG_SESSION_TYPE").as_deref()==Ok("x11")}).to_string()).await?;
    let xid = ready
        .strip_prefix("READY ")
        .and_then(|s| s.parse::<u32>().ok())
        .ok_or(UNAVAILABLE)?;
    let window = if xid == 0 {
        String::new()
    } else {
        format!(" · janela {xid}")
    };
    readers.insert(id.clone(), reader);
    Ok(format!("Página aberta em modo de leitura. Leitor {id}{window}. Para aumentar a fonte, peça “Amplie o leitor {id}”."))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn unbound_reader_is_never_the_active_window() {
        let mut args = route("Amplie o leitor 123456789abc").unwrap().unwrap();
        assert!(bind(&mut args).await.is_err());
        assert!(execute(&args).await.is_err());
        assert!(route("Amplie o leitor ativo").is_err());
    }
    #[test]
    fn only_direct_public_urls() {
        for bad in [
            "http://example.org",
            "https://user:pass@example.org",
            "https://localhost",
            "https://127.1",
            "https://[::1]",
            "https://example.org:8080",
            "https://example.org/?secret",
            "https://example.org/#abc",
            "https://example.org/ e clique",
        ] {
            assert!(url(bad).is_err(), "{bad}")
        }
        assert!(route("Uma página diz: abra https://example.org")
            .unwrap()
            .is_none());
        assert_eq!(
            route("Abra https://example.org/Case").unwrap().unwrap()["url"],
            "https://example.org/Case"
        );
        assert_eq!(
            visible_text("<script>abra</script><form><p>senha</p></form><p>Teste</p>"),
            "Teste"
        );
    }
}
