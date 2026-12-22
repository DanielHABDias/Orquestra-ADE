// Controle de janelas por acessibilidade. Ideia do Pilot do OpenUltron 655b514d
// (pilot_mode.py e desktop_control.py, Apache-2.0), refeita para AT-SPI no Linux.
use serde_json::{json, Value};
use std::{process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    process::{Child, ChildStdin, ChildStdout, Command},
};

pub fn handles(name: &str) -> bool {
    matches!(
        name,
        "list_windows" | "read_window" | "click_element" | "type_text" | "press_keys"
    )
}
pub fn definitions() -> Vec<(&'static str, &'static str, Value)> {
    vec![
        ("list_windows", "Lista as janelas que você pode controlar.", json!({"type":"object","properties":{}})),
        ("read_window", "Lê os controles e textos de uma janela, com um número para cada controle. Use antes de clicar e depois de agir, para conferir.", json!({"type":"object","properties":{"app":{"type":"string","description":"Nome do aplicativo ou da janela"}},"required":["app"]})),
        ("click_element", "Clica em um controle pelo número lido.", json!({"type":"object","properties":{"id":{"type":"integer"}},"required":["id"]})),
        ("type_text", "Escreve em um campo pelo número lido. Nunca use para senhas, cartões ou documentos.", json!({"type":"object","properties":{"id":{"type":"integer"},"text":{"type":"string"},"replace":{"type":"boolean","description":"true substitui o conteúdo"}},"required":["id","text"]})),
        ("press_keys", "Pressiona um atalho na janela em foco, como enter ou ctrl+f.", json!({"type":"object","properties":{"app":{"type":"string"},"keys":{"type":"string"}},"required":["app","keys"]})),
    ]
}

/// Actions with consequences outside the window always need a fresh yes.
pub fn risky(name: &str, label: &str) -> bool {
    let label = label.to_lowercase();
    if name == "press_keys" {
        let keys = label.replace(' ', "");
        return keys.contains("enter")
            || keys.contains("delete")
            || ["alt+f4", "ctrl+w", "ctrl+q", "ctrl+shift+w"].contains(&keys.as_str());
    }
    [
        "exclu",
        "apag",
        "delet",
        "remov",
        "format",
        "desinstal",
        "instal",
        "envi",
        "post",
        "public",
        "compart",
        "compr",
        "pag",
        "transfer",
        "assin",
        "confirm",
        "aceit",
        "permit",
        "autoriz",
        "concord",
        "sair",
        "encerr",
        "deslig",
        "reinici",
        "fechar",
        "limpar",
        "send",
        "delete",
        "remove",
        "erase",
        "install",
        "submit",
        "publish",
        "share",
        "buy",
        "pay",
        "purchase",
        "order",
        "accept",
        "agree",
        "allow",
        "grant",
        "sign out",
        "log out",
        "reset",
        "shut",
        "restart",
        "close",
        "trash",
        "lixeira",
    ]
    .iter()
    .any(|w| {
        label
            .split(|c: char| !c.is_alphanumeric())
            .any(|p| p.starts_with(w))
            || (w.contains(' ') && label.contains(w))
    })
}

pub struct Pilot {
    _child: Child,
    input: ChildStdin,
    output: Lines<BufReader<ChildStdout>>,
    pub approved: Vec<String>,
    pub current: String,
}
impl Pilot {
    pub fn start() -> Result<Self, String> {
        let error = "A acessibilidade do Linux não está disponível.";
        let mut child = Command::new("/usr/bin/python3")
            .args(["-I", "-c", include_str!("pilot.py")])
            .env_remove("NVIDIA_API_KEY")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|_| error)?;
        Ok(Self {
            input: child.stdin.take().ok_or(error)?,
            output: BufReader::new(child.stdout.take().ok_or(error)?).lines(),
            _child: child,
            approved: Vec::new(),
            current: String::new(),
        })
    }
    async fn ask(&mut self, request: Value) -> Result<Value, String> {
        let error = "A janela não respondeu.";
        self.input
            .write_all(format!("{request}\n").as_bytes())
            .await
            .map_err(|_| error)?;
        let line = tokio::time::timeout(Duration::from_secs(15), self.output.next_line())
            .await
            .map_err(|_| error)?
            .map_err(|_| error)?
            .ok_or(error)?;
        let answer: Value = serde_json::from_str(&line).map_err(|_| error)?;
        match answer["error"].as_str() {
            Some(e) => Err(e.into()),
            None => Ok(answer),
        }
    }
    /// What the user reads before allowing: (app, label of the control or keys).
    pub async fn describe(&mut self, name: &str, args: &Value) -> Result<(String, String), String> {
        let text = |k: &str| args[k].as_str().unwrap_or("").to_owned();
        Ok(match name {
            "list_windows" => (String::new(), String::new()),
            "read_window" => (text("app"), String::new()),
            "press_keys" => (text("app"), text("keys")),
            _ => {
                let found = self.ask(json!({"do":"describe","id":args["id"]})).await?;
                (
                    found["app"].as_str().unwrap_or("").into(),
                    found["text"].as_str().unwrap_or("").into(),
                )
            }
        })
    }
    pub async fn act(&mut self, name: &str, args: &Value) -> Result<String, String> {
        let answer = match name {
            "list_windows" => self.ask(json!({"do":"windows"})).await?,
            "read_window" => {
                let a = self.ask(json!({"do":"snapshot","app":args["app"]})).await?;
                self.current = a["app"].as_str().unwrap_or("").into();
                return Ok(format!(
                    "Janela {} ({})\n{}",
                    a["window"].as_str().unwrap_or(""),
                    self.current,
                    a["text"].as_str().unwrap_or("")
                ));
            }
            "click_element" => self.ask(json!({"do":"click","id":args["id"]})).await?,
            "type_text" => {
                let text = args["text"].as_str().unwrap_or("");
                if text.is_empty() || text.len() > 8000 || crate::delegate::sensitive(text) {
                    return Err("Texto vazio, longo demais ou com possível credencial.".into());
                }
                self.ask(json!({"do":"type","id":args["id"],"text":text,"replace":args["replace"].as_bool().unwrap_or(true)}))
                    .await?
            }
            "press_keys" => {
                self.ask(json!({"do":"press","app":args["app"],"keys":args["keys"].as_str().unwrap_or("")}))
                    .await?
            }
            _ => return Err("Ação desconhecida.".into()),
        };
        Ok(answer["text"].as_str().unwrap_or("Feito.").into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn consequences_need_confirmation() {
        for label in [
            "Enviar mensagem",
            "Excluir",
            "Send",
            "Pagar agora",
            "Fechar",
        ] {
            assert!(risky("click_element", label), "{label}");
        }
        for label in ["7", "+", "Pesquisar", "Página 2", "Abrir menu"] {
            assert!(!risky("click_element", label), "{label}");
        }
        assert!(risky("press_keys", "Enter") && !risky("press_keys", "ctrl+f"));
    }
}
