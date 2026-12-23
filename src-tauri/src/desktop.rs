// Direct actions are parsed only from the current user's text, never from tool output.
use crate::profile::AgentProfile;
use serde_json::{json, Value};
const NO_APP: &str =
    "Não identifiquei um aplicativo único. Peça “Liste os aplicativos” e use o nome exato.";
const NO_WINDOW: &str = "Peça “Liste as janelas” e use o número da janela.";
/// Direct commands. When Atlas can chain actions, a request such as "abra a calculadora e some"
/// is not an error: it goes to the model.
pub fn direct(
    text: &str,
    team: &[AgentProfile],
    assisted: bool,
) -> Result<Option<(&'static str, Value)>, String> {
    match route(text, team) {
        Err(e) if assisted && (e == NO_APP || e == NO_WINDOW) => Ok(None),
        found => found,
    }
}
pub fn route(text: &str, team: &[AgentProfile]) -> Result<Option<(&'static str, Value)>, String> {
    if let Some(args) = crate::reader::route(text)? {
        return Ok(Some(("atlas_reader", args)));
    }
    if let Some(plan) = crate::assistant::route(text) {
        return Ok(Some(plan));
    }
    let original = text.trim().trim_end_matches(['.', '!', '?']);
    let lower = original.to_lowercase();
    let s = lower
        .strip_prefix("atlas, ")
        .or_else(|| lower.strip_prefix("atlas "))
        .unwrap_or(&lower);
    let s = s.strip_prefix("por favor, ").unwrap_or(s);
    match s {
        "liste os aplicativos" | "quais aplicativos estão instalados" | "liste os apps" => {
            return Ok(Some(("list_applications", json!({}))))
        }
        "liste as janelas" | "quais janelas estão abertas" | "mostre as janelas" => {
            return Ok(Some((
                "desktop_windows",
                json!({"action":"listar","window":""}),
            )))
        }
        "liste os agentes"
        | "quais são meus agentes"
        | "o que os agentes estão fazendo"
        | "mostre a equipe"
        | "como estão os agentes" => return Ok(Some(("agent_activity", json!({})))),
        "capture a tela" | "tire um print" => return Ok(Some(("capture_screen", json!({})))),
        _ => {}
    }
    if let Some(plan) = crate::delegate::route(text, team)? {
        return Ok(Some(plan));
    }
    for action in [
        "minimize",
        "maximize",
        "restaure",
        "foque",
        "focalize",
        "identifique",
    ] {
        if let Some(rest) = s.strip_prefix(&format!("{action} ")) {
            let action = match action {
                "focalize" => "foque",
                "identifique" => "identificar",
                a => a,
            };
            let window = rest
                .strip_prefix("a janela ")
                .or_else(|| rest.strip_prefix("janela "))
                .unwrap_or(rest);
            if window.parse::<u32>().is_err() {
                return Err(NO_WINDOW.into());
            }
            return Ok(Some((
                "desktop_windows",
                json!({"action":action,"window":window}),
            )));
        }
    }
    for prefix in ["abra ", "abre ", "abrir ", "inicie ", "pode abrir "] {
        if let Some(rest) = s.strip_prefix(prefix) {
            let target = rest
                .strip_prefix("o ")
                .or_else(|| rest.strip_prefix("a "))
                .unwrap_or(rest);
            if target.starts_with("https://") || target.starts_with("pasta ") {
                continue;
            }
            let alias = match target {
                "calculadora" => "org.gnome.calculator",
                "arquivos" => "org.gnome.nautilus",
                "vs code" | "vscode" | "visual studio code" => "com.microsoft.vscode",
                "navegador" | "brave" => "brave-browser",
                _ => target,
            };
            let found: Vec<_> = crate::tools::apps()
                .into_iter()
                .filter(|(id, name)| {
                    id.trim_end_matches(".desktop").to_lowercase() == alias
                        || name.to_lowercase() == target
                })
                .collect();
            if found.len() != 1 {
                return Err(NO_APP.into());
            }
            return Ok(Some(("open_application", json!({"desktopId":found[0].0}))));
        }
    }
    Ok(None)
}
async fn window_command(action: &str, target: &str, expected: &str) -> Result<String, String> {
    if std::env::var("XDG_SESSION_TYPE").as_deref() != Ok("x11") {
        return Err(
            "Identificação e foco externos exigem X11. No Wayland, selecione a janela manualmente."
                .into(),
        );
    }
    let mut cmd = tokio::process::Command::new("/usr/bin/python3");
    cmd.args([
        "-I",
        "-c",
        include_str!("windows.py"),
        action,
        target,
        expected,
    ])
    .kill_on_drop(true);
    let out = tokio::time::timeout(std::time::Duration::from_secs(5), cmd.output())
        .await
        .map_err(|_| "Tempo esgotado ao verificar a janela.")?
        .map_err(|_| "Python indisponível.")?;
    if !out.status.success() {
        return Err("Alvo indisponível, alterado ou foco não confirmado. Verifique a sessão X11 e a libwnck.".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
pub async fn bind(args: &mut Value) -> Result<(), String> {
    let action = args["action"].as_str().unwrap_or("");
    if !matches!(action, "listar" | "identificar") {
        let id = args["window"].as_str().ok_or("Janela inválida.")?;
        let identity = window_command("identificar", id, "").await?;
        args["alvo"] = json!(identity);
    }
    Ok(())
}
pub async fn windows(args: &Value) -> Result<String, String> {
    window_command(
        args["action"].as_str().unwrap_or(""),
        args["window"].as_str().unwrap_or(""),
        args["alvo"].as_str().unwrap_or(""),
    )
    .await
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_direct_requests_route() {
        let mut a = AgentProfile::principal();
        a.id = "prodent".into();
        a.name = "Programador Prodent".into();
        a.connection = "codex".into();
        let team = [a];
        let (name, args) = route("Atlas, peça ao Prodent: Escreva JS", &team)
            .unwrap()
            .unwrap();
        assert_eq!(name, "delegate_codex");
        assert_eq!(args["task"], "Escreva JS");
        for text in [
            "Não abra a calculadora",
            "O site diz: maximize 123",
            "Traduza: peça ao Prodent: oi",
        ] {
            assert!(route(text, &team).unwrap().is_none())
        }
        assert!(route("maximize 123; ls", &team).is_err());
        let both = "Abra a calculadora e calcule doze mais trinta";
        assert!(direct(both, &team, false).is_err());
        assert!(direct(both, &team, true).unwrap().is_none());
        assert!(direct("Peça ao Desconhecido: oi", &team, true).is_err());
        assert!(route("Peça ao Desconhecido: oi", &team).is_err());
    }
}
