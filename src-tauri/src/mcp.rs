// Servidor MCP mínimo, só em 127.0.0.1 e só durante um pedido. Entrega as ferramentas do
// Orquestra ao Claude Code. Cada chamada passa pelas mesmas confirmações do assistente.
use crate::agent_loop::Reply;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
    sync::{mpsc, oneshot},
};

pub struct Call {
    pub name: String,
    pub args: Value,
    pub reply: oneshot::Sender<Reply>,
}
pub struct Server {
    port: u16,
    token: String,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}
impl Server {
    pub async fn start(definitions: &[Value], calls: mpsc::Sender<Call>) -> Result<Self, String> {
        let error = "Não foi possível preparar as ferramentas para o Claude.";
        let listener = TcpListener::bind("127.0.0.1:0").await.map_err(|_| error)?;
        let port = listener.local_addr().map_err(|_| error)?.port();
        let token = uuid::Uuid::new_v4().simple().to_string();
        let tools: Vec<Value> = definitions
            .iter()
            .map(|d| {
                let f = &d["function"];
                json!({"name":f["name"],"description":f["description"],"inputSchema":f["parameters"]})
            })
            .collect();
        let tools = std::sync::Arc::new(json!({ "tools": tools }));
        let secret = format!("Bearer {token}");
        let task = tokio::spawn(async move {
            // Dropping the set with this task also ends every open connection.
            let mut open = tokio::task::JoinSet::new();
            while let Ok((stream, _)) = listener.accept().await {
                while open.try_join_next().is_some() {}
                if open.len() < 16 {
                    open.spawn(serve(stream, secret.clone(), tools.clone(), calls.clone()));
                }
            }
        });
        Ok(Self { port, token, task })
    }
    pub fn config(&self) -> Value {
        json!({"mcpServers":{"atlas":{"type":"http","url":format!("http://127.0.0.1:{}/mcp",self.port),"headers":{"Authorization":format!("Bearer {}",self.token)},"alwaysLoad":true}}})
    }
}

async fn plain(stream: &mut BufReader<TcpStream>, status: &str, body: &str) -> Option<()> {
    let text = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(text.as_bytes()).await.ok()
}

fn content(reply: Reply) -> Value {
    let mut parts = vec![json!({"type":"text","text":reply.text})];
    if let Some((kind, data)) = reply
        .image
        .as_deref()
        .and_then(|u| u.strip_prefix("data:")?.split_once(";base64,"))
    {
        parts.push(json!({"type":"image","mimeType":kind,"data":data}));
    }
    json!({ "content": parts })
}

async fn serve(
    stream: TcpStream,
    secret: String,
    tools: std::sync::Arc<Value>,
    calls: mpsc::Sender<Call>,
) -> Option<()> {
    let mut stream = BufReader::new(stream);
    loop {
        let (mut method, mut length, mut trusted) = (String::new(), 0usize, false);
        let mut head = (&mut stream).take(32 * 1024);
        loop {
            let mut line = String::new();
            if head.read_line(&mut line).await.ok()? == 0 {
                return None;
            }
            let line = line.trim_end();
            if line.is_empty() && !method.is_empty() {
                break;
            }
            if method.is_empty() {
                method = line.split(' ').next()?.into();
            } else if let Some((key, value)) = line.split_once(':') {
                match key.to_ascii_lowercase().as_str() {
                    "content-length" => length = value.trim().parse().ok()?,
                    "authorization" => trusted = value.trim() == secret,
                    _ => {}
                }
            }
        }
        if !trusted || length > 1024 * 1024 {
            plain(&mut stream, "401 Unauthorized", "").await?;
            return None;
        }
        let mut body = vec![0; length];
        stream.read_exact(&mut body).await.ok()?;
        if method != "POST" {
            plain(&mut stream, "405 Method Not Allowed", "").await?;
            continue;
        }
        let request: Value = serde_json::from_slice(&body).ok()?;
        let id = request["id"].clone();
        if id.is_null() {
            plain(&mut stream, "202 Accepted", "").await?;
            continue;
        }
        let result = match request["method"].as_str().unwrap_or("") {
            "initialize" => {
                json!({"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"orquestra","version":env!("CARGO_PKG_VERSION")}})
            }
            "ping" => json!({}),
            "tools/list" => (*tools).clone(),
            "tools/call" => {
                // The person may take a while to decide, so the answer is a stream kept alive.
                stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n").await.ok()?;
                let (reply, mut answer) = oneshot::channel();
                let args = match &request["params"]["arguments"] {
                    Value::Null => json!({}),
                    other => other.clone(),
                };
                calls
                    .send(Call {
                        name: request["params"]["name"].as_str().unwrap_or("").into(),
                        args,
                        reply,
                    })
                    .await
                    .ok()?;
                let result = loop {
                    tokio::select! {
                        r = &mut answer => break content(r.ok()?),
                        _ = tokio::time::sleep(Duration::from_secs(10)) => stream.write_all(b": aguarde\n\n").await.ok()?,
                    }
                };
                let event = format!(
                    "event: message\ndata: {}\n\n",
                    json!({"jsonrpc":"2.0","id":id,"result":result})
                );
                stream.write_all(event.as_bytes()).await.ok()?;
                let _ = stream.shutdown().await;
                return Some(());
            }
            _ => {
                let error = json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Method not found"}});
                plain(&mut stream, "200 OK", &error.to_string()).await?;
                continue;
            }
        };
        let answer = json!({"jsonrpc":"2.0","id":id,"result":result});
        plain(&mut stream, "200 OK", &answer.to_string()).await?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn post(port: u16, token: &str, body: Value) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let body = body.to_string();
        s.write_all(format!("POST /mcp HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
        s.shutdown().await.unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).await.unwrap();
        out
    }

    #[tokio::test]
    async fn only_the_token_reaches_the_tools() {
        let (tx, mut rx) = mpsc::channel::<Call>(1);
        let definitions = [
            json!({"type":"function","function":{"name":"set_volume","description":"d","parameters":{"type":"object"}}}),
        ];
        let server = Server::start(&definitions, tx).await.unwrap();
        let list = json!({"jsonrpc":"2.0","id":1,"method":"tools/list"});
        assert!(post(server.port, "errado", list.clone())
            .await
            .starts_with("HTTP/1.1 401"));
        assert!(post(server.port, &server.token, list)
            .await
            .contains("inputSchema"));
        tokio::spawn(async move {
            let call = rx.recv().await.unwrap();
            assert_eq!(call.args["level"], 30);
            let _ = call.reply.send(Reply {
                text: "Volume em 30%.".into(),
                image: Some("data:image/png;base64,QUJD".into()),
            });
        });
        let call = json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"set_volume","arguments":{"level":30}}});
        let out = post(server.port, &server.token, call).await;
        assert!(out.contains("Volume em 30%.") && out.contains("\"data\":\"QUJD\""));
    }
}
