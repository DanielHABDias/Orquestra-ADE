// Controle de janelas por acessibilidade. Ideia do Pilot do OpenUltron 655b514d
// (pilot_mode.py e desktop_control.py, Apache-2.0), refeita para AT-SPI, X11 e imagem da janela no Linux.
use serde_json::{json, Value};
use std::{process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    process::{Child, ChildStdin, ChildStdout, Command},
};

pub fn handles(name: &str) -> bool {
    matches!(
        name,
        "list_windows"
            | "read_window"
            | "click_element"
            | "type_text"
            | "press_keys"
            | "look_window"
            | "click_point"
            | "scroll"
    )
}
pub fn definitions() -> Vec<(&'static str, &'static str, Value)> {
    vec![
        ("list_windows", "Lista as janelas abertas, da frente para o fundo.", json!({"type":"object","properties":{}})),
        ("read_window", "Lê os controles e textos de uma janela, com um número para cada controle. Use antes de clicar e depois de agir, para conferir. Sem app, lê a janela da frente.", json!({"type":"object","properties":{"app":{"type":"string","description":"Nome do aplicativo ou da janela"}}})),
        ("click_element", "Clica em um controle pelo número lido.", json!({"type":"object","properties":{"id":{"type":"integer"}},"required":["id"]})),
        ("type_text", "Escreve em um campo pelo número lido. Sem id, digita no campo que está em foco no app. Nunca use para senhas, cartões ou documentos.", json!({"type":"object","properties":{"id":{"type":"integer"},"app":{"type":"string"},"text":{"type":"string"},"replace":{"type":"boolean","description":"true substitui o conteúdo"}},"required":["text"]})),
        ("press_keys", "Pressiona uma tecla ou atalho em uma janela, como enter, ctrl+f ou ctrl+l. Sem app, usa a janela da frente.", json!({"type":"object","properties":{"app":{"type":"string"},"keys":{"type":"string"}},"required":["keys"]})),
        ("look_window", "Vê a imagem de uma janela. Use quando read_window não mostrar o que você precisa, como ícones sem nome, páginas e jogos. Sem app, vê a janela da frente.", json!({"type":"object","properties":{"app":{"type":"string"}}})),
        ("click_point", "Clica em um ponto da última imagem de look_window, em pixels dessa imagem.", json!({"type":"object","properties":{"x":{"type":"integer"},"y":{"type":"integer"},"target":{"type":"string","description":"O que há nesse ponto, como 'botão Enviar'"},"double":{"type":"boolean"},"right":{"type":"boolean"}},"required":["x","y","target"]})),
        ("scroll", "Rola uma janela.", json!({"type":"object","properties":{"app":{"type":"string"},"direction":{"type":"string","enum":["up","down"]},"amount":{"type":"integer","description":"Passos da roda do mouse, de 1 a 30"}},"required":["direction"]})),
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
    pub image: Option<String>,
    /// The person used the mouse. Nothing else is done in this request.
    pub taken: bool,
}
/// What the user reads before allowing, and whether it always needs a fresh yes.
pub struct Target {
    pub app: String,
    pub label: String,
    pub risky: bool,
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
            image: None,
            taken: false,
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
        self.taken |= answer["taken"] == true;
        match answer["error"].as_str() {
            Some(e) => Err(e.into()),
            None => Ok(answer),
        }
    }
    pub async fn describe(&mut self, name: &str, args: &Value) -> Result<Target, String> {
        let text = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_owned();
        let keys = text(args, "keys");
        let known = matches!(name, "click_element" | "type_text") && args["id"].is_i64();
        let (app, label, mut risk) = if name == "list_windows" {
            (String::new(), String::new(), false)
        } else if known {
            let found = self.ask(json!({"do":"describe","id":args["id"]})).await?;
            let label = text(&found, "text");
            let risk = name == "click_element" && risky(name, &label);
            (text(&found, "app"), label, risk)
        } else if name == "click_point" {
            let found = self
                .ask(json!({"do":"spot","x":args["x"],"y":args["y"]}))
                .await?;
            let (real, said) = (text(&found, "text"), text(args, "target"));
            let risk = risky(name, &real) || risky(name, &said);
            let label = if real.is_empty() || said.contains(&real) {
                said
            } else {
                format!("{said} ({real})")
            };
            (text(&found, "app"), label, risk)
        } else {
            let enter = keys.to_lowercase().contains("enter");
            let found = self
                .ask(json!({"do":"resolve","app":args["app"],"enter":enter}))
                .await?;
            let risk = name == "press_keys"
                && risky(name, &keys)
                && !(keys.trim().eq_ignore_ascii_case("enter") && found["plain"] == true);
            (text(&found, "text"), keys, risk)
        };
        if name == "click_element" && label.is_empty() {
            risk = true;
        }
        Ok(Target {
            app,
            label,
            risky: risk,
        })
    }
    pub async fn act(&mut self, name: &str, args: &Value) -> Result<String, String> {
        if self.taken {
            return Err("O usuário pegou o mouse. Não aja mais neste pedido: diga em uma frase o que falta e pergunte se deve continuar.".into());
        }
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
                self.ask(json!({"do":"type","id":args["id"],"app":args["app"],"text":text,"replace":args["replace"].as_bool().unwrap_or(true)}))
                    .await?
            }
            "press_keys" => {
                self.ask(json!({"do":"press","app":args["app"],"keys":args["keys"].as_str().unwrap_or("")}))
                    .await?
            }
            "look_window" => {
                let mut a = self.ask(json!({"do":"look","app":args["app"]})).await?;
                self.current = a["app"].as_str().unwrap_or("").into();
                if let Value::String(image) = a["image"].take() {
                    self.image = Some(image);
                }
                a
            }
            "click_point" => {
                self.ask(json!({"do":"point","x":args["x"],"y":args["y"],"double":args["double"],"right":args["right"]}))
                    .await?
            }
            "scroll" => {
                self.ask(json!({"do":"scroll","app":args["app"],"direction":args["direction"],"amount":args["amount"]}))
                    .await?
            }
            "navigate" => self.ask(json!({"do":"navigate","action":args["action"]})).await?,
            "switch_tab" => self.ask(json!({"do":"tab","site":args["site"]})).await?,
            "close_app" => self.ask(json!({"do":"close","app":args["name"]})).await?,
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
