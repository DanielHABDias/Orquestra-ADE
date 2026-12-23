// Assistente do computador. Comandos instantâneos, lembretes, clima, mídia e tela.
// Comportamento adaptado do OpenUltron 655b514d (assistant_tools.py, pc_control.py e
// ultron_brain.py, Apache-2.0) para Rust e Linux. Atribuição em docs/assistente.md.
use crate::{
    memory::MemoryStore,
    profile::AgentProfile,
    tools::{self, ToolOutput},
};
use serde_json::{json, Value};
use std::{path::Path, time::Duration};
use tokio::process::Command;

pub const MODE: &str = "assistant_mode";
pub const HISTORY: &str = "share_history";
pub const CITY: &str = "city";
pub const GOOGLE: &str = "claude_google";

pub const APPS: &str = "track_apps";

const TOOLS: [&str; 36] = [
    "search_conversation",
    "switch_tab",
    "create_routine",
    "list_routines",
    "delete_routine",
    "forget_memory",
    "close_app",
    "app_usage",
    "startup_apps",
    "set_startup_app",
    "clean_cache",
    "move_file",
    "power",
    "add_calendar_event",
    "draft_email",
    "look_camera",
    "navigate",
    "latest_news",
    "get_weather",
    "set_reminder",
    "list_reminders",
    "cancel_reminder",
    "remember",
    "recall_memory",
    "media_control",
    "set_volume",
    "set_brightness",
    "lock_screen",
    "system_status",
    "read_clipboard",
    "find_files",
    "open_file",
    "open_website",
    "read_screen",
    "daily_brief",
    "open_app",
];
pub fn handles(name: &str) -> bool {
    TOOLS.contains(&name)
}
/// Results that expose personal content. The user approves before a provider sees them.
pub fn private(name: &str) -> bool {
    matches!(
        name,
        "read_clipboard"
            | "read_screen"
            | "find_files"
            | "read_file"
            | "list_directory"
            | "recall_memory"
            | "app_usage"
            | "look_camera"
    )
}
/// Actions that always wait for a yes, even during a call.
pub fn always_asks(name: &str) -> Option<&'static str> {
    Some(match name {
        "close_app" => "Fechar este aplicativo. Algo não salvo pode se perder.",
        "move_file" => "Mover este arquivo de pasta.",
        "power" => "Suspender, reiniciar ou desligar o computador.",
        "set_startup_app" => "Mudar o que abre junto com o computador.",
        "clean_cache" => "Apagar as miniaturas guardadas pelo sistema. Elas são refeitas depois.",
        "look_camera" => "Tirar uma foto com a câmera e enviar ao modelo.",
        _ => return None,
    })
}

pub fn enabled(store: &MemoryStore) -> bool {
    store.setting(MODE).as_deref() == Some("1")
}

async fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let out = tokio::time::timeout(
        Duration::from_secs(8),
        Command::new(program)
            .args(args)
            .stdin(std::process::Stdio::null())
            .kill_on_drop(true)
            .output(),
    )
    .await
    .map_err(|_| "O Linux demorou para responder.")?
    .map_err(|_| format!("O recurso {program} não está disponível neste Linux."))?;
    if !out.status.success() {
        return Err("O Linux recusou este comando.".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

// ---------- horário em linguagem natural ----------

#[derive(Debug, PartialEq, Clone)]
pub enum When {
    Minutes(i64),
    At { day: i64, hour: i64, minute: i64 },
    /// Next time that weekday comes, 0 for Sunday.
    On { weekday: i64, hour: i64, minute: i64 },
}
/// "na sexta", "toda segunda-feira". A bare "segunda" may be an ordinal, so it needs help.
fn day_of_week(word: &str, before: &str) -> Option<i64> {
    let day = [
        ("domingo", 0),
        ("segunda", 1),
        ("terça", 2),
        ("terca", 2),
        ("quarta", 3),
        ("quinta", 4),
        ("sexta", 5),
        ("sábado", 6),
        ("sabado", 6),
    ]
    .into_iter()
    .find(|(name, _)| word == *name || word.strip_suffix("-feira") == Some(name))?
    .1;
    let sure = word.ends_with("-feira") || matches!(day, 0 | 6);
    let led = ["na", "no", "nesta", "neste", "nessa", "próxima", "próximo", "toda", "todo"];
    (sure || led.contains(&before)).then_some(day)
}

fn number(word: &str) -> Option<i64> {
    if let Ok(n) = word.parse() {
        return Some(n);
    }
    Some(match word {
        "um" | "uma" => 1,
        "dois" | "duas" => 2,
        "três" | "tres" => 3,
        "quatro" => 4,
        "cinco" => 5,
        "seis" => 6,
        "sete" => 7,
        "oito" => 8,
        "nove" => 9,
        "dez" => 10,
        "onze" => 11,
        "doze" => 12,
        "quinze" => 15,
        "vinte" => 20,
        "trinta" => 30,
        "quarenta" => 40,
        _ => return None,
    })
}
fn clock(word: &str) -> Option<(i64, i64)> {
    match word {
        "meio-dia" => return Some((12, 0)),
        "meia-noite" => return Some((0, 0)),
        _ => {}
    }
    let (h, m) = word
        .split_once('h')
        .or_else(|| word.split_once(':'))
        .unwrap_or((word, ""));
    let hour = number(h)?;
    let minute = if m.is_empty() { 0 } else { m.parse().ok()? };
    ((0..24).contains(&hour) && (0..60).contains(&minute)).then_some((hour, minute))
}

/// Separates the time from the text: "ligar para a Ana amanhã às 9h".
pub fn parse_when(text: &str) -> Option<(String, When)> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let clean = |i: usize| {
        words
            .get(i)
            .map(|w| w.trim_matches([',', '.', '!', '?', ';']).to_lowercase())
            .unwrap_or_default()
    };
    let mut used = vec![false; words.len()];
    let (mut minutes, mut day, mut time, mut weekday) = (None, None, None, None);
    let mut i = 0;
    while i < words.len() {
        let word = clean(i);
        let start = if word == "daqui" && clean(i + 1) == "a" {
            i + 2
        } else {
            i + 1
        };
        let mut end = i;
        if matches!(word.as_str(), "em" | "daqui" | "dentro") && minutes.is_none() {
            let start = if word == "dentro" { i + 2 } else { start };
            let half = clean(start) == "meia" && clean(start + 1) == "hora";
            let unit = clean(start + 1);
            if half {
                minutes = Some(30);
                end = start + 2;
            } else if let Some(n) = number(&clean(start)) {
                if unit.starts_with("min") {
                    minutes = Some(n);
                    end = start + 2;
                } else if unit == "h" || unit.starts_with("hora") {
                    minutes = Some(n * 60);
                    end = start + 2;
                } else if unit.starts_with("dia") {
                    day = Some(n);
                    end = start + 2;
                }
            }
        } else if matches!(word.as_str(), "às" | "as" | "à" | "ao") && time.is_none() {
            if let Some((mut h, m)) = clock(&clean(i + 1)) {
                end = i + 2;
                if clean(end).starts_with("hora") {
                    end += 1;
                }
                if matches!(clean(end).as_str(), "da" | "de") {
                    match clean(end + 1).as_str() {
                        "tarde" | "noite" => {
                            if h < 12 {
                                h += 12;
                            }
                            end += 2;
                        }
                        "manhã" | "manha" | "madrugada" => end += 2,
                        _ => {}
                    }
                }
                time = Some((h, m));
            }
        } else if word == "depois" && clean(i + 1) == "de" && clean(i + 2) == "amanhã" {
            day = Some(2);
            end = i + 3;
        } else if word == "amanhã" || word == "amanha" {
            day = Some(1);
            end = i + 1;
        } else if word == "hoje" {
            day = Some(0);
            end = i + 1;
        } else if let Some(n) = day_of_week(&word, &if i > 0 { clean(i - 1) } else { String::new() }) {
            weekday = Some(n);
            end = i + 1;
            let mut back = i;
            while back > 0 && matches!(clean(back - 1).as_str(), "na" | "no" | "nesta" | "neste" | "nessa" | "próxima" | "próximo" | "toda" | "todo") {
                back -= 1;
                used[back] = true;
            }
        }
        if end > i {
            for flag in used.iter_mut().take(end.min(words.len())).skip(i) {
                *flag = true;
            }
            i = end;
        } else {
            i += 1;
        }
    }
    let when = match (minutes, time, day) {
        (Some(n), _, _) if (1..=60 * 24 * 365).contains(&n) => When::Minutes(n),
        (None, time, None) if weekday.is_some() => {
            let (hour, minute) = time.unwrap_or((9, 0));
            When::On {
                weekday: weekday.unwrap_or(0),
                hour,
                minute,
            }
        }
        (None, Some((hour, minute)), day) => When::At {
            day: day.unwrap_or(-1),
            hour,
            minute,
        },
        (None, None, Some(day)) if day > 0 => When::At {
            day,
            hour: 9,
            minute: 0,
        },
        _ => return None,
    };
    let rest = words
        .iter()
        .zip(used)
        .filter(|(_, used)| !used)
        .map(|(w, _)| *w)
        .collect::<Vec<_>>()
        .join(" ");
    let mut rest = rest.trim_matches([' ', ',', '.', '!', '?']).to_owned();
    for prefix in ["de ", "que ", "para ", "pra ", "sobre "] {
        if rest.to_lowercase().starts_with(prefix) {
            rest = rest[prefix.len()..].to_owned();
            break;
        }
    }
    Some((rest, when))
}

fn due(store: &MemoryStore, when: &When) -> Result<i64, String> {
    let db = store.connect()?;
    let error = "Horário inválido.";
    let now: i64 = db
        .query_row("SELECT CAST(strftime('%s','now') AS INTEGER)", [], |r| {
            r.get(0)
        })
        .map_err(|_| error)?;
    match when {
        When::Minutes(n) => Ok(now + n * 60),
        When::On {
            weekday,
            hour,
            minute,
        } => {
            let today: i64 = local_time(store, "%w").parse().map_err(|_| error)?;
            let day = (weekday - today).rem_euclid(7);
            let at = |day| When::At {
                day,
                hour: *hour,
                minute: *minute,
            };
            due(store, &at(day)).or_else(|_| due(store, &at(day + 7)))
        }
        When::At { day, hour, minute } => {
            let at = |offset: i64| -> Result<i64, String> {
                db.query_row(
                    "SELECT CAST(strftime('%s', date('now','localtime',?1)||' '||?2,'utc') AS INTEGER)",
                    [format!("{offset:+} days"), format!("{hour:02}:{minute:02}")],
                    |r| r.get(0),
                )
                .map_err(|_| error.to_owned())
            };
            let first = at((*day).max(0))?;
            if first > now {
                Ok(first)
            } else if *day < 0 {
                at(1)
            } else {
                Err("Esse horário já passou.".into())
            }
        }
    }
}
fn label(store: &MemoryStore, stamp: i64) -> String {
    store
        .connect()
        .and_then(|db| {
            db.query_row(
                "SELECT strftime('%d/%m às %H:%M',?1,'unixepoch','localtime')",
                [stamp],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())
        })
        .unwrap_or_default()
}
pub fn local_time(store: &MemoryStore, format: &str) -> String {
    store
        .connect()
        .and_then(|db| {
            db.query_row("SELECT strftime(?1,'now','localtime')", [format], |r| {
                r.get(0)
            })
            .map_err(|e| e.to_string())
        })
        .unwrap_or_default()
}
fn weekday(store: &MemoryStore) -> &'static str {
    DAYS[local_time(store, "%w").parse::<usize>().unwrap_or(0) % 7]
}
pub fn now_text(store: &MemoryStore) -> String {
    format!(
        "{}, {}",
        weekday(store),
        local_time(store, "%d/%m/%Y, %H:%M")
    )
}

// ---------- comandos sem modelo ----------

/// Direct requests that need no language model. Only the user's own message gets here.
pub fn route(original: &str) -> Option<(&'static str, Value)> {
    let text = original.trim().trim_end_matches(['.', '!', '?']);
    let mut s = text.to_lowercase();
    for prefix in [
        "atlas, ",
        "atlas ",
        "por favor, ",
        "por favor ",
        "ei ",
        "ok ",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.to_owned();
        }
    }
    // How much of the original was cut at the start, to recover its capitals later.
    let skip = text
        .chars()
        .count()
        .saturating_sub(s.chars().count());
    for suffix in [", por favor", " por favor", " pra mim", " para mim", " aí"] {
        if let Some(rest) = s.strip_suffix(suffix) {
            s = rest.to_owned();
        }
    }
    let s = s.as_str();
    let tail = |n: usize| {
        text.chars()
            .skip(skip + n)
            .take(s.chars().count().saturating_sub(n))
            .collect::<String>()
    };
    let go = |a: &str| Some(("navigate", json!({"action":a})));
    let media = |a: &str| Some(("media_control", json!({"action":a})));
    match s {
        "que horas são" | "que dia é hoje" | "que horas sao" | "qual a data de hoje" => {
            return Some(("system_status", json!({"only":"time"})))
        }
        "pause" | "pausar" | "pausa a música" | "pause a música" | "pare a música"
        | "pausar a música" => return media("pause"),
        "continue a música" | "toque a música" | "despause" | "dê play" | "play" => {
            return media("play")
        }
        "próxima música" | "próxima" | "pule a música" | "passe a música" => {
            return media("next")
        }
        "música anterior" | "volte a música" => return media("previous"),
        "aumente o volume" | "aumenta o volume" | "mais alto" => {
            return Some(("set_volume", json!({"change":10})))
        }
        "diminua o volume" | "abaixe o volume" | "abaixa o volume" | "diminui o volume"
        | "mais baixo" => return Some(("set_volume", json!({"change":-10}))),
        "mute" | "silencie" | "silencie o som" | "tire o som" | "muta" => {
            return Some(("set_volume", json!({"mute":true})))
        }
        "ative o som" | "volte o som" | "desmute" => {
            return Some(("set_volume", json!({"mute":false})))
        }
        "bloqueie a tela" | "bloqueie o computador" | "trave a tela" | "bloqueia a tela" => {
            return Some(("lock_screen", json!({})))
        }
        "como está o computador" | "status do sistema" | "como está o pc" | "uso de memória" => {
            return Some(("system_status", json!({})))
        }
        "meus lembretes"
        | "quais são meus lembretes"
        | "liste os lembretes"
        | "liste meus lembretes" => return Some(("list_reminders", json!({}))),
        "minhas rotinas" | "quais são minhas rotinas" | "liste as rotinas"
        | "liste minhas rotinas" => return Some(("list_routines", json!({}))),
        "bom dia" | "resumo do dia" | "meu dia" | "meu resumo do dia" => {
            return Some(("daily_brief", json!({})))
        }
        "o que tem na minha tela"
        | "leia a tela"
        | "leia minha tela"
        | "o que está na tela"
        | "o que você vê na tela"
        | "veja minha tela"
        | "olhe minha tela" => return Some(("read_screen", json!({"question":original}))),
        "role para baixo" | "rola para baixo" | "rola pra baixo" | "role pra baixo"
        | "desça a página" | "desce a página" | "desce mais" | "desce" => return go("scroll_down"),
        "role para cima" | "rola para cima" | "rola pra cima" | "role pra cima"
        | "suba a página" | "sobe a página" | "sobe mais" | "sobe" => return go("scroll_up"),
        "próxima aba" | "vá para a próxima aba" | "vai pra próxima aba" => return go("next_tab"),
        "aba anterior" | "volte para a aba anterior" | "volta pra aba anterior" => {
            return go("previous_tab")
        }
        "nova aba" | "abra uma nova aba" | "abre uma nova aba" => return go("new_tab"),
        "volte uma página" | "volta uma página" | "volte a página" | "página anterior" => {
            return go("back")
        }
        "avance uma página" | "próxima página" => return go("forward"),
        "recarregue a página" | "atualize a página" | "atualiza a página" => return go("reload"),
        "quanto tempo usei cada aplicativo"
        | "tempo de uso"
        | "quais aplicativos eu usei hoje"
        | "o que eu usei hoje" => return Some(("app_usage", json!({}))),
        "o que abre com o computador"
        | "quais aplicativos abrem com o computador"
        | "aplicativos de inicialização" => return Some(("startup_apps", json!({}))),
        "desligue o computador" | "desliga o computador" => {
            return Some(("power", json!({"action":"shutdown"})))
        }
        "reinicie o computador" | "reinicia o computador" => {
            return Some(("power", json!({"action":"restart"})))
        }
        "suspenda o computador" | "suspende o computador" | "coloque o computador para dormir" => {
            return Some(("power", json!({"action":"suspend"})))
        }
        "notícias" | "últimas notícias" | "quais são as notícias" | "notícias de hoje" => {
            return Some(("latest_news", json!({})))
        }
        "previsão do tempo"
        | "como está o tempo"
        | "vai chover hoje"
        | "como está o clima"
        | "qual a previsão do tempo" => return Some(("get_weather", json!({}))),
        _ => {}
    }
    for prefix in [
        "previsão do tempo em ",
        "previsão do tempo para ",
        "como está o tempo em ",
        "como está o clima em ",
        "vai chover em ",
    ] {
        if s.starts_with(prefix) {
            let city = tail(prefix.chars().count());
            let city = city.trim_end_matches(" hoje").trim_end_matches(" amanhã");
            return Some(("get_weather", json!({"city":city})));
        }
    }
    for prefix in [
        "coloque o volume em ",
        "volume em ",
        "volume ",
        "ajuste o volume para ",
        "bote o volume em ",
    ] {
        if let Some(n) = s
            .strip_prefix(prefix)
            .and_then(|r| r.trim_end_matches('%').trim().parse::<i64>().ok())
        {
            return Some(("set_volume", json!({"level":n.clamp(0, 100)})));
        }
    }
    for prefix in [
        "brilho em ",
        "coloque o brilho em ",
        "ajuste o brilho para ",
    ] {
        if let Some(n) = s
            .strip_prefix(prefix)
            .and_then(|r| r.trim_end_matches('%').trim().parse::<i64>().ok())
        {
            return Some(("set_brightness", json!({"level":n.clamp(5, 100)})));
        }
    }
    for prefix in [
        "me lembre ",
        "me lembra ",
        "lembre-me ",
        "lembra-me ",
        "me avise ",
        "me avisa ",
        "crie um lembrete ",
        "criar lembrete ",
    ] {
        if s.starts_with(prefix) {
            let body = tail(prefix.chars().count());
            let (text, _) = parse_when(&body)?;
            return Some(("set_reminder", json!({"text":text,"when":body})));
        }
    }
    for prefix in [
        "cancele o lembrete ",
        "apague o lembrete ",
        "cancela o lembrete ",
    ] {
        if s.starts_with(prefix) {
            return Some((
                "cancel_reminder",
                json!({"reminder":tail(prefix.chars().count())}),
            ));
        }
    }
    for prefix in [
        "lembre que ",
        "lembre-se que ",
        "lembre-se de que ",
        "guarde que ",
        "anote que ",
    ] {
        if s.starts_with(prefix) {
            return Some(("remember", json!({"fact":tail(prefix.chars().count())})));
        }
    }
    for prefix in ["esqueça que ", "esquece que ", "apague da memória que "] {
        if s.starts_with(prefix) {
            return Some((
                "forget_memory",
                json!({"fact":tail(prefix.chars().count())}),
            ));
        }
    }
    for prefix in [
        "vá para a aba ",
        "vai para a aba ",
        "vai pra aba ",
        "volte para a aba ",
        "volta para a aba ",
        "volta pra aba ",
        "troque para a aba ",
        "troca para a aba ",
        "troca pra aba ",
        "abra a aba ",
        "abre a aba ",
    ] {
        if let Some(site) = s.strip_prefix(prefix) {
            let site = ["do ", "da ", "de "]
                .iter()
                .find_map(|p| site.strip_prefix(p))
                .unwrap_or(site);
            return Some(("switch_tab", json!({"site":site})));
        }
    }
    for prefix in ["feche o ", "feche a ", "fecha o ", "fecha a ", "feche ", "fecha "] {
        if let Some(app) = s.strip_prefix(prefix) {
            // "feche a aba", "feche isso": only the model can tell what that is.
            if resolve_app(app).is_ok() {
                return Some(("close_app", json!({"name":app})));
            }
            break;
        }
    }
    for prefix in [
        "encontre o arquivo ",
        "ache o arquivo ",
        "procure o arquivo ",
    ] {
        if s.starts_with(prefix) {
            return Some(("find_files", json!({"name":tail(prefix.chars().count())})));
        }
    }
    for prefix in ["abra o site ", "abre o site ", "acesse o site ", "acesse "] {
        if let Some(site) = s.strip_prefix(prefix) {
            if site.contains('.') && !site.contains(' ') {
                return Some(("open_website", json!({"url":site})));
            }
        }
    }
    None
}

pub fn definitions() -> Vec<(&'static str, &'static str, Value)> {
    let object = |properties: Value, required: Value| json!({"type":"object","properties":properties,"required":required});
    let text = |d: &str| json!({"type":"string","description":d});
    vec![
        (
            "get_weather",
            "Clima atual e previsão de três dias. Sem cidade, usa a cidade configurada.",
            object(json!({"city":text("Cidade")}), json!([])),
        ),
        (
            "set_reminder",
            "Cria um lembrete que avisa no computador.",
            object(
                json!({"text":text("O que lembrar"),"when":text("Quando, em português: 'amanhã às 9h', 'em 20 minutos', 'às 19:30'")}),
                json!(["text", "when"]),
            ),
        ),
        (
            "list_reminders",
            "Lista os lembretes pendentes.",
            object(json!({}), json!([])),
        ),
        (
            "cancel_reminder",
            "Cancela um lembrete pelo número ou texto.",
            object(
                json!({"reminder":text("Número ou parte do texto")}),
                json!(["reminder"]),
            ),
        ),
        (
            "remember",
            "Guarda um fato que o usuário pediu para lembrar.",
            object(json!({"fact":text("Fato")}), json!(["fact"])),
        ),
        (
            "recall_memory",
            "Consulta as lembranças guardadas pelo usuário.",
            object(json!({"query":text("Assunto")}), json!(["query"])),
        ),
        (
            "search_conversation",
            "Procura nas mensagens antigas desta conversa. Use antes de recall_memory quando o usuário perguntar algo que já disse aqui.",
            object(json!({"query":text("Palavras que apareceram na conversa")}), json!(["query"])),
        ),
        (
            "media_control",
            "Controla a música ou o vídeo em reprodução.",
            object(
                json!({"action":{"type":"string","enum":["play","pause","next","previous","stop"]}}),
                json!(["action"]),
            ),
        ),
        (
            "set_volume",
            "Ajusta o volume. Use level de 0 a 100, change para somar ou subtrair, ou mute.",
            object(
                json!({"level":{"type":"integer"},"change":{"type":"integer"},"mute":{"type":"boolean"}}),
                json!([]),
            ),
        ),
        (
            "set_brightness",
            "Ajusta o brilho da tela de 5 a 100.",
            object(json!({"level":{"type":"integer"}}), json!(["level"])),
        ),
        (
            "lock_screen",
            "Bloqueia a tela.",
            object(json!({}), json!([])),
        ),
        (
            "system_status",
            "Data, hora, memória, disco, carga e bateria.",
            object(json!({}), json!([])),
        ),
        (
            "read_clipboard",
            "Lê o texto copiado. Use só quando o usuário citar o texto copiado.",
            object(json!({}), json!([])),
        ),
        (
            "find_files",
            "Procura arquivos pelo nome nas pastas pessoais.",
            object(json!({"name":text("Parte do nome")}), json!(["name"])),
        ),
        (
            "open_file",
            "Abre um arquivo encontrado no aplicativo padrão.",
            object(json!({"path":text("Caminho completo")}), json!(["path"])),
        ),
        (
            "open_app",
            "Abre um aplicativo instalado pelo nome.",
            object(json!({"name":text("Nome do aplicativo")}), json!(["name"])),
        ),
        (
            "open_website",
            "Abre um site no navegador, ou uma busca quando não for um endereço.",
            object(json!({"url":text("Endereço ou busca")}), json!(["url"])),
        ),
        (
            "read_screen",
            "Olha a tela atual e descreve ou responde sobre o que aparece.",
            object(json!({"question":text("O que verificar")}), json!([])),
        ),
        (
            "daily_brief",
            "Resumo do dia com clima, lembretes e notícias.",
            object(json!({}), json!([])),
        ),
        (
            "latest_news",
            "Principais notícias do Brasil agora.",
            object(json!({}), json!([])),
        ),
        (
            "forget_memory",
            "Apaga uma lembrança que o usuário pediu para esquecer.",
            object(json!({"fact":text("Trecho da lembrança")}), json!(["fact"])),
        ),
        (
            "navigate",
            "Move a página ou a aba da janela da frente.",
            object(
                json!({"action":{"type":"string","enum":["scroll_down","scroll_up","next_tab","previous_tab","new_tab","back","forward","reload"]}}),
                json!(["action"]),
            ),
        ),
        (
            "switch_tab",
            "Traz para a frente uma aba já aberta no navegador, pelo título ou site.",
            object(json!({"site":text("Site ou parte do título, como 'YouTube'")}), json!(["site"])),
        ),
        (
            "create_routine",
            "Agenda uma tarefa para o Atlas ou um agente fazer sozinho depois, uma vez ou repetindo. Serve para retornos, como perguntar amanhã se algo foi feito. Funciona com o aplicativo aberto.",
            object(
                json!({
                    "title":text("Nome curto"),
                    "task":text("O que fazer na hora, escrito como um pedido completo que se explica sozinho"),
                    "when":text("Primeira vez, em português: 'amanhã às 9h', 'na sexta às 15h', 'em 2 horas'"),
                    "repeat":{"type":"string","enum":["once","daily","weekdays","weekly","interval"],"description":"interval repete no espaço de tempo dito em when, como 'em 30 minutos'"},
                    "agent":text("Nome do agente da equipe. Vazio para o próprio Atlas"),
                }),
                json!(["title", "task", "when", "repeat"]),
            ),
        ),
        (
            "list_routines",
            "Lista as rotinas e os retornos agendados.",
            object(json!({}), json!([])),
        ),
        (
            "delete_routine",
            "Apaga uma rotina que o usuário pediu para cancelar.",
            object(json!({"title":text("Nome da rotina")}), json!(["title"])),
        ),
        (
            "close_app",
            "Fecha um aplicativo aberto, como o botão de fechar da janela.",
            object(json!({"name":text("Nome do aplicativo")}), json!(["name"])),
        ),
        (
            "app_usage",
            "Quanto tempo o usuário usou cada aplicativo.",
            object(json!({"day":text("hoje, ontem ou AAAA-MM-DD")}), json!([])),
        ),
        (
            "startup_apps",
            "Lista os aplicativos que abrem junto com o computador.",
            object(json!({}), json!([])),
        ),
        (
            "set_startup_app",
            "Liga ou desliga a abertura automática de um aplicativo.",
            object(
                json!({"name":text("Nome do aplicativo"),"enabled":{"type":"boolean"}}),
                json!(["name", "enabled"]),
            ),
        ),
        (
            "clean_cache",
            "Libera espaço apagando o cache de miniaturas.",
            object(json!({}), json!([])),
        ),
        (
            "move_file",
            "Move um arquivo encontrado para outra pasta pessoal, sem substituir nada.",
            object(
                json!({"path":text("Caminho completo do arquivo"),"folder":text("Caminho completo da pasta de destino")}),
                json!(["path", "folder"]),
            ),
        ),
        (
            "power",
            "Suspende, reinicia ou desliga o computador.",
            object(
                json!({"action":{"type":"string","enum":["suspend","restart","shutdown"]}}),
                json!(["action"]),
            ),
        ),
        (
            "add_calendar_event",
            "Abre o Google Agenda com o compromisso preenchido. Quem salva é o usuário.",
            object(
                json!({"title":text("Título"),"when":text("Quando, em português: 'amanhã às 15h'"),"minutes":{"type":"integer","description":"Duração, 60 se não disser"}}),
                json!(["title", "when"]),
            ),
        ),
        (
            "draft_email",
            "Abre o Gmail com um e-mail escrito. Não envia: quem envia é o usuário. Nunca invente o endereço.",
            object(
                json!({"to":text("Endereço, vazio se não souber"),"subject":text("Assunto"),"body":text("Texto")}),
                json!(["subject", "body"]),
            ),
        ),
        (
            "look_camera",
            "Tira uma foto com a câmera para responder sobre o que o usuário mostra.",
            object(json!({"question":text("O que verificar")}), json!([])),
        ),
    ]
}

// ---------- execução ----------

fn arg<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args[key]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 4096)
        .ok_or_else(|| format!("Falta informar {key}."))
}
fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
fn sky(code: i64) -> &'static str {
    match code {
        0 => "céu limpo",
        1 | 2 => "parcialmente nublado",
        3 => "nublado",
        45 | 48 => "neblina",
        51..=57 => "garoa",
        61..=67 => "chuva",
        71..=77 => "neve",
        80..=82 => "pancadas de chuva",
        95..=99 => "tempestade",
        _ => "tempo variável",
    }
}
async fn weather(store: &MemoryStore, city: &str) -> Result<String, String> {
    let city = if city.trim().is_empty() {
        store
            .setting(CITY)
            .filter(|c| !c.is_empty())
            .ok_or("Diga a cidade ou defina a sua em Ajustes → Assistente.")?
    } else {
        city.trim().chars().take(80).collect()
    };
    let page = |url: String| async move {
        let url = reqwest::Url::parse(&url).map_err(|_| "Endereço inválido.")?;
        let body = tools::public_page(url).await?;
        serde_json::from_str::<Value>(&body).map_err(|_| "Resposta de clima inválida.".to_owned())
    };
    let geo = page(format!(
        "https://geocoding-api.open-meteo.com/v1/search?count=1&language=pt&name={}",
        encode(&city)
    ))
    .await?;
    let place = &geo["results"][0];
    let (Some(lat), Some(lon)) = (place["latitude"].as_f64(), place["longitude"].as_f64()) else {
        return Err(format!("Não encontrei a cidade {city}."));
    };
    let data = page(format!("https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,apparent_temperature,weather_code&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max&forecast_days=3&timezone=auto")).await?;
    let now = &data["current"];
    let mut text = format!(
        "{}: {:.0} °C agora, sensação de {:.0} °C, {}.",
        place["name"].as_str().unwrap_or(&city),
        now["temperature_2m"].as_f64().unwrap_or_default(),
        now["apparent_temperature"].as_f64().unwrap_or_default(),
        sky(now["weather_code"].as_i64().unwrap_or(-1))
    );
    let day = &data["daily"];
    for (i, name) in ["Hoje", "Amanhã", "Depois de amanhã"].iter().enumerate() {
        text.push_str(&format!(
            "\n- {name}: {:.0} a {:.0} °C, {}, {}% de chance de chuva",
            day["temperature_2m_min"][i].as_f64().unwrap_or_default(),
            day["temperature_2m_max"][i].as_f64().unwrap_or_default(),
            sky(day["weather_code"][i].as_i64().unwrap_or(-1)),
            day["precipitation_probability_max"][i]
                .as_i64()
                .unwrap_or_default()
        ));
    }
    Ok(text)
}

fn reminders(store: &MemoryStore) -> Result<Vec<(i64, i64, String)>, String> {
    let db = store.connect()?;
    let error = "Lembretes indisponíveis.";
    let mut stmt = db
        .prepare("SELECT id,due,text FROM reminders WHERE done=0 ORDER BY due LIMIT 50")
        .map_err(|_| error)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(|_| error)?;
    rows.collect::<Result<_, _>>().map_err(|_| error.into())
}
fn reminder_text(store: &MemoryStore) -> Result<String, String> {
    let rows = reminders(store)?;
    Ok(if rows.is_empty() {
        "Nenhum lembrete pendente.".into()
    } else {
        rows.iter()
            .map(|(id, due, text)| format!("- {id}. {text}, {}", label(store, *due)))
            .collect::<Vec<_>>()
            .join("\n")
    })
}
fn cancel_reminder(store: &MemoryStore, target: &str) -> Result<String, String> {
    let target = target.trim().to_lowercase();
    let found: Vec<_> = reminders(store)?
        .into_iter()
        .filter(|(id, _, text)| id.to_string() == target || text.to_lowercase().contains(&target))
        .collect();
    let [(id, _, text)] = found.as_slice() else {
        return Err("Não achei um único lembrete. Peça “Meus lembretes” e use o número.".into());
    };
    store
        .connect()?
        .execute("UPDATE reminders SET done=1 WHERE id=?1", [id])
        .map_err(|_| "Não foi possível cancelar.")?;
    Ok(format!("Lembrete cancelado: {text}."))
}

async fn media(action: &str) -> Result<String, String> {
    let method = match action {
        "play" => "Play",
        "pause" => "Pause",
        "next" => "Next",
        "previous" => "Previous",
        "stop" => "Stop",
        _ => return Err("Ação de mídia inválida.".into()),
    };
    let names = run(
        "busctl",
        &["--user", "--list", "--no-legend", "--no-pager", "list"],
    )
    .await?;
    let players: Vec<&str> = names
        .lines()
        .filter_map(|l| l.split_whitespace().next())
        .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
        .collect();
    if players.is_empty() {
        return Err("Nenhum player está aberto.".into());
    }
    let mut chosen = players[0];
    for p in &players {
        let state = run(
            "busctl",
            &[
                "--user",
                "get-property",
                p,
                "/org/mpris/MediaPlayer2",
                "org.mpris.MediaPlayer2.Player",
                "PlaybackStatus",
            ],
        )
        .await
        .unwrap_or_default();
        if state.contains("Playing") {
            chosen = p;
            break;
        }
    }
    run(
        "busctl",
        &[
            "--user",
            "call",
            chosen,
            "/org/mpris/MediaPlayer2",
            "org.mpris.MediaPlayer2.Player",
            method,
        ],
    )
    .await?;
    Ok(match action {
        "play" => "Tocando.",
        "pause" => "Pausado.",
        "next" => "Próxima faixa.",
        "previous" => "Faixa anterior.",
        _ => "Parado.",
    }
    .into())
}
async fn volume(args: &Value) -> Result<String, String> {
    const SINK: &str = "@DEFAULT_AUDIO_SINK@";
    if let Some(mute) = args["mute"].as_bool() {
        run("wpctl", &["set-mute", SINK, if mute { "1" } else { "0" }]).await?;
        return Ok(if mute {
            "Som desligado."
        } else {
            "Som ligado."
        }
        .into());
    }
    let value = if let Some(level) = args["level"].as_i64() {
        format!("{}%", level.clamp(0, 100))
    } else {
        let change = args["change"].as_i64().unwrap_or(10).clamp(-100, 100);
        format!("{}%{}", change.abs(), if change < 0 { '-' } else { '+' })
    };
    run("wpctl", &["set-volume", "-l", "1.0", SINK, &value]).await?;
    let now = run("wpctl", &["get-volume", SINK]).await?;
    let level = now
        .split_whitespace()
        .nth(1)
        .and_then(|n| n.parse::<f64>().ok())
        .unwrap_or_default();
    Ok(format!("Volume em {:.0}%.", level * 100.0))
}
async fn status(store: &MemoryStore, only_time: bool) -> Result<String, String> {
    let time = format!("Agora: {}.", now_text(store));
    if only_time {
        return Ok(time);
    }
    let mut lines = vec![time];
    if let Ok(info) = std::fs::read_to_string("/proc/meminfo") {
        let get = |key: &str| {
            info.lines()
                .find(|l| l.starts_with(key))
                .and_then(|l| l.split_whitespace().nth(1)?.parse::<f64>().ok())
                .unwrap_or_default()
                / 1_048_576.0
        };
        let total = get("MemTotal:");
        lines.push(format!(
            "- Memória: {:.1} de {:.1} GB em uso",
            total - get("MemAvailable:"),
            total
        ));
    }
    if let Ok(load) = std::fs::read_to_string("/proc/loadavg") {
        lines.push(format!(
            "- Carga do processador: {} em {} núcleos",
            load.split(' ').next().unwrap_or("?"),
            std::thread::available_parallelism().map_or(1, |n| n.get())
        ));
    }
    if let Ok(out) = run("df", &["-h", "--output=avail,pcent", "/"]).await {
        if let Some(line) = out.lines().nth(1) {
            let mut parts = line.split_whitespace();
            lines.push(format!(
                "- Disco: {} livres, {} em uso",
                parts.next().unwrap_or("?"),
                parts.next().unwrap_or("?")
            ));
        }
    }
    if let Ok(level) = std::fs::read_to_string("/sys/class/power_supply/BAT0/capacity") {
        lines.push(format!("- Bateria: {}%", level.trim()));
    }
    Ok(lines.join("\n"))
}

fn find(profile: &AgentProfile, name: &str) -> Vec<String> {
    let wanted: Vec<String> = name
        .to_lowercase()
        .split_whitespace()
        .map(Into::into)
        .collect();
    let mut queue: std::collections::VecDeque<(std::path::PathBuf, usize)> =
        tools::allowed_folders(profile)
            .map(|p| (p.into(), 0))
            .collect();
    let (mut found, mut seen) = (Vec::new(), 0);
    while let Some((dir, depth)) = queue.pop_front() {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > 80_000 || found.len() >= 15 {
                return found;
            }
            let file = entry.file_name().to_string_lossy().to_lowercase();
            if file.starts_with('.') || matches!(file.as_str(), "node_modules" | "target") {
                continue;
            }
            let path = entry.path();
            if wanted.iter().all(|w| file.contains(w.as_str())) {
                let text = path.to_string_lossy().into_owned();
                if !found.contains(&text) {
                    found.push(text);
                }
            }
            if depth < 7 && entry.file_type().is_ok_and(|t| t.is_dir()) {
                queue.push_back((path, depth + 1));
            }
        }
    }
    found
}

const SCREEN: &str = "import gi,sys;gi.require_version('Gdk','3.0');from gi.repository import Gdk,GdkPixbuf;r=Gdk.get_default_root_window();p=Gdk.pixbuf_get_from_window(r,0,0,r.get_width(),r.get_height());m=int(sys.argv[1]);w=p.get_width();p=p.scale_simple(m,int(p.get_height()*m/w),GdkPixbuf.InterpType.BILINEAR) if w>m else p;ok,b=p.save_to_bufferv(sys.argv[2],[],[]);sys.stdout.buffer.write(b)";

/// Screen as text (local OCR) and as an image for the user and, once approved, the model.
pub async fn screen() -> Result<ToolOutput, String> {
    if std::env::var("XDG_SESSION_TYPE").as_deref() != Ok("x11") {
        return Err("Ver a tela exige uma sessão X11 neste Linux.".into());
    }
    let shot = |width: &'static str, kind: &'static str| async move {
        let out = tokio::time::timeout(
            Duration::from_secs(10),
            Command::new("/usr/bin/python3")
                .args(["-I", "-c", SCREEN, width, kind])
                .kill_on_drop(true)
                .output(),
        )
        .await
        .map_err(|_| "A captura demorou demais.")?
        .map_err(|_| "Captura indisponível.")?;
        if !out.status.success() || out.stdout.is_empty() {
            return Err("Não consegui capturar a tela.".to_owned());
        }
        Ok(out.stdout)
    };
    let small = shot("1280", "jpeg").await?;
    let full = shot("2560", "png").await?;
    let text = tauri::async_runtime::spawn_blocking(move || {
        crate::media::extract("tela.png".into(), full)
    })
    .await
    .map_err(|_| "Leitura interrompida.")?
    .unwrap_or_else(|_| "Nenhum texto legível na tela.".into());
    Ok(ToolOutput {
        text: format!("Texto lido na tela:\n{text}"),
        screenshot: Some(format!("data:image/jpeg;base64,{}", base64(&small))),
    })
}
fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len() * 4 / 3 + 4);
    for c in bytes.chunks(3) {
        let n = u32::from(c[0]) << 16
            | u32::from(*c.get(1).unwrap_or(&0)) << 8
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            out.push(if i <= c.len() {
                T[(n >> (18 - 6 * i)) as usize & 63] as char
            } else {
                '='
            });
        }
    }
    out
}

async fn news() -> Result<String, String> {
    let url = reqwest::Url::parse("https://news.google.com/rss?hl=pt-BR&gl=BR&ceid=BR:pt-419")
        .map_err(|_| "Endereço inválido.")?;
    let lines: Vec<_> = titles(&tools::public_page(url).await?)
        .into_iter()
        .take(5)
        .map(|t| format!("- {t}"))
        .collect();
    if lines.is_empty() {
        return Err("Não consegui ler as notícias agora.".into());
    }
    Ok(format!("Notícias:\n{}", lines.join("\n")))
}
fn titles(feed: &str) -> Vec<String> {
    feed.split("<item>")
        .skip(1)
        .filter_map(|item| {
            let title = item.split_once("<title>")?.1.split_once("</title>")?.0;
            let title = title
                .trim_start_matches("<![CDATA[")
                .trim_end_matches("]]>")
                .replace("&quot;", "\"")
                .replace("&#39;", "'")
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&amp;", "&");
            Some(title.chars().take(160).collect())
        })
        .collect()
}

fn folder(kind: &str) -> std::path::PathBuf {
    let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    home.join(kind)
}
/// (file name, shown name, opens at login). The user's copy wins over the system's.
fn startup() -> Vec<(String, String, bool)> {
    let mut found = std::collections::BTreeMap::new();
    for root in ["/etc/xdg/autostart".into(), folder(".config/autostart")] {
        for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
            let id = entry.file_name().to_string_lossy().into_owned();
            let Ok(text) = std::fs::read_to_string(entry.path()) else {
                continue;
            };
            if !id.ends_with(".desktop") {
                continue;
            }
            // Desktop plumbing the user never chose is left out.
            let hidden = text.contains("NoDisplay=true");
            let on = !text.contains("Hidden=true")
                && !text.contains("X-GNOME-Autostart-enabled=false");
            let name = text
                .lines()
                .find_map(|l| l.strip_prefix("Name="))
                .unwrap_or(&id)
                .to_owned();
            if hidden {
                found.remove(&id);
            } else {
                found.insert(id, (name, on));
            }
        }
    }
    found
        .into_iter()
        .map(|(id, (name, on))| (id, name, on))
        .collect()
}
fn set_startup(name: &str, on: bool) -> Result<String, String> {
    let wanted = name.trim().to_lowercase();
    let error = "Não foi possível mudar a inicialização.";
    let listed = startup()
        .into_iter()
        .find(|(_, n, _)| n.to_lowercase().contains(&wanted));
    let id = match &listed {
        Some((id, _, _)) => id.clone(),
        None if on => resolve_app(name)?,
        None => return Err(format!("{name} não abre junto com o computador.")),
    };
    let own = folder(".config/autostart");
    let source = [
        own.join(&id),
        format!("/etc/xdg/autostart/{id}").into(),
        folder(".local/share/applications").join(&id),
        format!("/usr/share/applications/{id}").into(),
    ]
    .into_iter()
    .find(|p| p.is_file())
    .ok_or(error)?;
    let text = std::fs::read_to_string(source).map_err(|_| error)?;
    let mut lines: Vec<&str> = text
        .lines()
        .filter(|l| !l.starts_with("X-GNOME-Autostart-enabled=") && !l.starts_with("Hidden="))
        .collect();
    let head = lines
        .iter()
        .position(|l| *l == "[Desktop Entry]")
        .ok_or(error)?;
    let state = format!("X-GNOME-Autostart-enabled={on}");
    lines.insert(head + 1, &state);
    std::fs::create_dir_all(&own).map_err(|_| error)?;
    std::fs::write(own.join(&id), lines.join("\n") + "\n").map_err(|_| error)?;
    Ok(format!(
        "{name} {} junto com o computador.",
        if on { "agora abre" } else { "não abre mais" }
    ))
}
fn clean_cache() -> Result<String, String> {
    let mut freed = 0;
    let mut pending = vec![folder(".cache/thumbnails")];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                pending.push(entry.path());
            } else if meta.is_file()
                && entry.path().extension().is_some_and(|e| e == "png")
                && std::fs::remove_file(entry.path()).is_ok()
            {
                freed += meta.len();
            }
        }
    }
    Ok(format!(
        "Liberei {:.0} MB de miniaturas.",
        freed as f64 / 1_048_576.0
    ))
}
fn move_file(profile: &AgentProfile, from: &str, to: &str) -> Result<String, String> {
    let from = tools::permitted_path(profile, from)?;
    let to = tools::permitted_path(profile, to)?;
    if !from.is_file() || !to.is_dir() {
        return Err("Informe um arquivo e uma pasta que existam.".into());
    }
    let target = to.join(from.file_name().ok_or("Arquivo inválido.")?);
    // A hard link fails when the name is taken, so nothing is ever replaced.
    match std::fs::hard_link(&from, &target) {
        Ok(()) => std::fs::remove_file(&from).map_err(|_| "Não foi possível mover o arquivo.")?,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err("Já existe um arquivo com esse nome nessa pasta.".into())
        }
        Err(_) => return Err("Só movo arquivos entre pastas do mesmo disco.".into()),
    }
    Ok(format!("Movido para {}", target.display()))
}
async fn camera() -> Result<ToolOutput, String> {
    if !Path::new("/dev/video0").exists() {
        return Err("Nenhuma câmera encontrada.".into());
    }
    let out = tokio::time::timeout(
        Duration::from_secs(10),
        Command::new("/usr/bin/ffmpeg")
            .args([
                "-nostdin", "-loglevel", "error", "-f", "v4l2", "-i", "/dev/video0",
                // The first frames come dark while the camera adjusts.
                "-vf", "select=gte(n\\,12),scale=1024:-2", "-frames:v", "1", "-f", "image2pipe",
                "-c:v", "mjpeg", "pipe:1",
            ])
            .kill_on_drop(true)
            .output(),
    )
    .await
    .map_err(|_| "A câmera demorou para responder.")?
    .map_err(|_| "O ffmpeg não está disponível.")?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err("A câmera está em uso ou não respondeu.".into());
    }
    Ok(ToolOutput {
        text: "Foto da câmera tirada agora.".into(),
        screenshot: Some(format!("data:image/jpeg;base64,{}", base64(&out.stdout))),
    })
}

/// Counts the front application while the user is active. Only its name is kept, never the title.
fn track(store: &MemoryStore, seconds: i64) -> Option<()> {
    if store.setting(APPS).as_deref() != Some("1") {
        return None;
    }
    let ask = |program: &str, args: &[&str]| {
        let out = std::process::Command::new(program).args(args).output().ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let idle = ask(
        "gdbus",
        &[
            "call",
            "--session",
            "--dest",
            "org.gnome.Mutter.IdleMonitor",
            "--object-path",
            "/org/gnome/Mutter/IdleMonitor/Core",
            "--method",
            "org.gnome.Mutter.IdleMonitor.GetIdletime",
        ],
    )?;
    let idle: u64 = idle
        .split(' ')
        .nth(1)?
        .trim_end_matches(|c: char| !c.is_ascii_digit())
        .parse()
        .ok()?;
    if idle > 120_000 {
        return None;
    }
    let window = ask("xprop", &["-root", "_NET_ACTIVE_WINDOW"])?;
    let id = window.split_whitespace().last()?.to_owned();
    let class = ask("xprop", &["-id", &id, "WM_CLASS"])?;
    let app: String = class.split('"').nth(3)?.chars().take(60).collect();
    store
        .connect()
        .ok()?
        .execute(
            "INSERT INTO app_usage VALUES(date('now','localtime'),?1,?2) ON CONFLICT(day,app) DO UPDATE SET seconds=seconds+?2",
            rusqlite::params![app, seconds],
        )
        .ok()?;
    Some(())
}
fn usage(store: &MemoryStore, day: &str) -> Result<String, String> {
    if store.setting(APPS).as_deref() != Some("1") {
        return Err(
            "O tempo de uso está desligado. Ligue em Ajustes → Assistente para começar a contar."
                .into(),
        );
    }
    let day = match day.trim().to_lowercase().as_str() {
        "" | "hoje" => local_time(store, "%Y-%m-%d"),
        "ontem" => store
            .connect()?
            .query_row("SELECT date('now','localtime','-1 day')", [], |r| r.get(0))
            .map_err(|_| "Data inválida.")?,
        other => other.to_owned(),
    };
    let db = store.connect()?;
    let error = "Tempo de uso indisponível.";
    let mut stmt = db
        .prepare("SELECT app,seconds FROM app_usage WHERE day=?1 ORDER BY seconds DESC LIMIT 12")
        .map_err(|_| error)?;
    let rows: Vec<(String, i64)> = stmt
        .query_map([&day], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|_| error)?
        .collect::<Result<_, _>>()
        .map_err(|_| error)?;
    if rows.is_empty() {
        return Ok("Nada registrado nesse dia.".into());
    }
    Ok(rows
        .iter()
        .map(|(app, s)| {
            let m = (s + 30) / 60;
            if m >= 60 {
                format!("- {app}: {} h {} min", m / 60, m % 60)
            } else {
                format!("- {app}: {} min", m.max(1))
            }
        })
        .collect::<Vec<_>>()
        .join("\n"))
}

pub async fn execute(
    profile: &AgentProfile,
    name: &str,
    args: &Value,
    store: &MemoryStore,
) -> Result<ToolOutput, String> {
    let optional = |key: &str| args[key].as_str().unwrap_or("").to_owned();
    let text = match name {
        "get_weather" => weather(store, &optional("city")).await?,
        "set_reminder" => {
            let when = arg(args, "when")?;
            let (rest, parsed) = parse_when(when)
                .or_else(|| parse_when(&format!("às {when}")))
                .ok_or("Não entendi o horário. Exemplo: “amanhã às 9h”.")?;
            let what = args["text"]
                .as_str()
                .filter(|t| !t.trim().is_empty())
                .unwrap_or(&rest);
            let what: String = what.trim().chars().take(300).collect();
            let what = if what.is_empty() {
                "Lembrete".into()
            } else {
                what
            };
            let stamp = due(store, &parsed)?;
            store
                .connect()?
                .execute(
                    "INSERT INTO reminders(due,text,done) VALUES(?1,?2,0)",
                    rusqlite::params![stamp, what],
                )
                .map_err(|_| "Não foi possível guardar o lembrete.")?;
            format!("Combinado. Aviso você {}: {what}.", label(store, stamp))
        }
        "list_reminders" => reminder_text(store)?,
        "cancel_reminder" => cancel_reminder(store, arg(args, "reminder")?)?,
        "remember" => {
            let fact = arg(args, "fact")?;
            if crate::delegate::sensitive(fact) {
                return Err("Não guardo senhas nem chaves na memória.".into());
            }
            store.add_note(&uuid::Uuid::new_v4().to_string(), fact)?;
            format!("Vou lembrar: {fact}.")
        }
        "recall_memory" => {
            let notes = store.recall(arg(args, "query")?)?;
            if notes.is_empty() {
                "Nada guardado sobre isso.".into()
            } else {
                notes
                    .iter()
                    .map(|n| format!("- {}", n.content))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        "search_conversation" => {
            let found: Vec<_> = store
                .related(arg(args, "query")?)?
                .into_iter()
                // The same rule as the recent history: private results stay out.
                .filter(crate::local::shareable)
                .take(6)
                .map(|m| {
                    let who = if m.role == "user" { "Usuário" } else { "Você" };
                    let text: String = m.text.chars().take(700).collect();
                    let when = if m.created_at > 0 {
                        format!(" em {}", label(store, m.created_at / 1000))
                    } else {
                        String::new()
                    };
                    format!("{who}{when}: {text}")
                })
                .collect();
            if found.is_empty() {
                "Não encontrei isso na conversa.".into()
            } else {
                found.join("\n\n")
            }
        }
        "media_control" => media(arg(args, "action")?).await?,
        "set_volume" => volume(args).await?,
        "set_brightness" => {
            let level = args["level"]
                .as_i64()
                .ok_or("Informe o brilho.")?
                .clamp(5, 100);
            run(
                "gdbus",
                &[
                    "call",
                    "--session",
                    "--dest",
                    "org.gnome.SettingsDaemon.Power",
                    "--object-path",
                    "/org/gnome/SettingsDaemon/Power",
                    "--method",
                    "org.freedesktop.DBus.Properties.Set",
                    "org.gnome.SettingsDaemon.Power.Screen",
                    "Brightness",
                    &format!("<int32 {level}>"),
                ],
            )
            .await
            .map_err(|_| "Este monitor não aceita ajuste de brilho pelo sistema.")?;
            format!("Brilho em {level}%.")
        }
        "lock_screen" => {
            run("loginctl", &["lock-session"]).await?;
            "Tela bloqueada.".into()
        }
        "system_status" => status(store, args["only"] == "time").await?,
        "read_clipboard" => {
            let text = run("/usr/bin/python3", &["-I", "-c", "import gi;gi.require_version('Gtk','3.0');from gi.repository import Gtk,Gdk;print(Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).wait_for_text() or '')"]).await?;
            if text.is_empty() {
                return Err("Não há texto copiado.".into());
            }
            text.chars().take(4000).collect()
        }
        "find_files" => {
            let (profile, wanted) = (profile.clone(), arg(args, "name")?.to_owned());
            let found = tauri::async_runtime::spawn_blocking(move || find(&profile, &wanted))
                .await
                .map_err(|_| "Busca interrompida.")?;
            if found.is_empty() {
                "Nenhum arquivo com esse nome nas suas pastas.".into()
            } else {
                found
                    .iter()
                    .map(|p| format!("- {p}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        "open_file" => {
            use std::os::unix::fs::PermissionsExt;
            let path = tools::permitted_path(profile, arg(args, "path")?)?;
            let meta = path.metadata().map_err(|_| "Arquivo indisponível.")?;
            let kind = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if meta.is_file()
                && (meta.permissions().mode() & 0o111 != 0
                    || matches!(kind, "desktop" | "sh" | "AppImage" | "run" | "deb"))
            {
                return Err("Não abro programas ou scripts por aqui.".into());
            }
            run("gio", &["open", &path.to_string_lossy()]).await?;
            format!("Aberto: {}", path.display())
        }
        "open_app" => {
            let id = resolve_app(arg(args, "name")?)?;
            return Box::pin(tools::execute(
                profile.clone(),
                "open_application".into(),
                json!({"desktopId":id}),
                store.clone(),
            ))
            .await;
        }
        "open_website" => {
            let url = website(arg(args, "url")?)?;
            run("xdg-open", &[url.as_str()]).await?;
            format!("Abri {url} no navegador.")
        }
        "read_screen" => return screen().await,
        "look_camera" => return camera().await,
        "latest_news" => news().await?,
        "create_routine" => create_routine(store, args)?,
        "list_routines" => {
            let list: Vec<_> = routines(store)?
                .into_iter()
                .filter(|r| r.enabled)
                .map(|r| {
                    let agent = store.profile(&r.agent_id).map(|p| p.name).unwrap_or_default();
                    format!("- {} · {agent} · {} · próxima em {}", r.title, rhythm(&r.schedule), label(store, r.next_run))
                })
                .collect();
            if list.is_empty() {
                "Nenhuma rotina ligada.".into()
            } else {
                list.join("\n")
            }
        }
        "delete_routine" => {
            let wanted = arg(args, "title")?.to_lowercase();
            let found: Vec<_> = routines(store)?
                .into_iter()
                .filter(|r| r.title.to_lowercase().contains(&wanted))
                .collect();
            match found.as_slice() {
                [one] => {
                    store
                        .connect()?
                        .execute("DELETE FROM routines WHERE id=?1", [&one.id])
                        .map_err(|_| "Não foi possível apagar a rotina.")?;
                    format!("Apaguei a rotina {}.", one.title)
                }
                [] => return Err("Não encontrei essa rotina.".into()),
                _ => return Err("Há mais de uma rotina assim. Diga o nome completo.".into()),
            }
        }
        "navigate" | "switch_tab" | "close_app" => crate::pilot::Pilot::start()?.act(name, args).await?,
        "app_usage" => usage(store, &optional("day"))?,
        "forget_memory" => {
            let wanted = arg(args, "fact")?.to_lowercase();
            let found: Vec<_> = store
                .list_notes()?
                .into_iter()
                .filter(|n| n.content.to_lowercase().contains(&wanted))
                .collect();
            let [note] = found.as_slice() else {
                return Err(if found.is_empty() {
                    "Não tenho essa lembrança.".into()
                } else {
                    "Há mais de uma lembrança assim. Diga um trecho maior.".into()
                });
            };
            store.delete_note(&note.id)?;
            format!("Esqueci: {}.", note.content)
        }
        "startup_apps" => {
            let list: Vec<_> = startup()
                .into_iter()
                .map(|(_, n, on)| format!("- {n}: {}", if on { "ligado" } else { "desligado" }))
                .collect();
            if list.is_empty() {
                "Nenhum aplicativo abre junto com o computador.".into()
            } else {
                list.join("\n")
            }
        }
        "set_startup_app" => set_startup(
            arg(args, "name")?,
            args["enabled"].as_bool().ok_or("Diga se é para ligar ou desligar.")?,
        )?,
        "clean_cache" => clean_cache()?,
        "move_file" => move_file(profile, arg(args, "path")?, arg(args, "folder")?)?,
        "power" => {
            let (verb, done) = match arg(args, "action")? {
                "suspend" => ("suspend", "Suspendendo."),
                "restart" => ("reboot", "Reiniciando."),
                "shutdown" => ("poweroff", "Desligando."),
                _ => return Err("Ação de energia inválida.".into()),
            };
            run("systemctl", &[verb]).await?;
            done.into()
        }
        "add_calendar_event" => {
            let (_, when) = parse_when(arg(args, "when")?)
                .ok_or("Não entendi o horário. Exemplo: “amanhã às 15h”.")?;
            let start = due(store, &when)?;
            let minutes = args["minutes"].as_i64().unwrap_or(60).clamp(5, 1440);
            let stamp = |s: i64| -> Result<String, String> {
                store
                    .connect()?
                    .query_row("SELECT strftime('%Y%m%dT%H%M%SZ',?1,'unixepoch')", [s], |r| r.get(0))
                    .map_err(|_| "Horário inválido.".into())
            };
            let url = format!(
                "https://calendar.google.com/calendar/render?action=TEMPLATE&text={}&dates={}/{}",
                encode(arg(args, "title")?),
                stamp(start)?,
                stamp(start + minutes * 60)?
            );
            run("xdg-open", &[&url]).await?;
            format!("Abri o compromisso para {} no Google Agenda. Falta você salvar.", label(store, start))
        }
        "draft_email" => {
            let body: String = arg(args, "body")?.chars().take(3000).collect();
            if crate::delegate::sensitive(&body) {
                return Err("O texto parece ter uma credencial.".into());
            }
            let url = format!(
                "https://mail.google.com/mail/?view=cm&fs=1&to={}&su={}&body={}",
                encode(&optional("to")),
                encode(&optional("subject")),
                encode(&body)
            );
            run("xdg-open", &[&url]).await?;
            "Abri o rascunho no Gmail. Falta você conferir e enviar.".into()
        }
        "daily_brief" => {
            let mut parts = vec![format!("Hoje é {}.", now_text(store))];
            if store.setting(CITY).is_some_and(|c| !c.is_empty()) {
                parts.push(weather(store, "").await.unwrap_or_else(|e| e));
            }
            parts.push(format!("Lembretes:\n{}", reminder_text(store)?));
            if let Ok(news) = news().await {
                parts.push(news);
            }
            parts.join("\n\n")
        }
        _ => return Err("Ferramenta desconhecida.".into()),
    };
    Ok(ToolOutput {
        text,
        screenshot: None,
    })
}

pub fn resolve_app(name: &str) -> Result<String, String> {
    let wanted = name.trim().to_lowercase();
    let alias = match wanted.as_str() {
        "calculadora" => "org.gnome.calculator",
        "arquivos" => "org.gnome.nautilus",
        "vs code" | "vscode" | "visual studio code" => "code",
        "navegador" => "brave-browser",
        "terminal" => "org.gnome.terminal",
        // The system registers these only in English.
        "editor de texto" | "bloco de notas" => "org.gnome.texteditor",
        "configurações" | "configurações do sistema" => "org.gnome.settings",
        "monitor do sistema" => "org.gnome.systemmonitor",
        "câmera" => "org.gnome.snapshot",
        "gravador de som" => "org.gnome.soundrecorder",
        "relógio" | "relógios" => "org.gnome.clocks",
        "agenda" | "calendário" => "org.gnome.calendar",
        other => other,
    };
    let apps = tools::apps();
    let key = |id: &str| id.trim_end_matches(".desktop").to_lowercase();
    let exact = apps
        .iter()
        .find(|(id, n)| key(id) == alias || n.to_lowercase() == wanted);
    if let Some((id, _)) = exact {
        return Ok(id.clone());
    }
    let near: Vec<_> = apps
        .iter()
        .filter(|(_, n)| n.to_lowercase().contains(&wanted))
        .collect();
    match near.as_slice() {
        [(id, _)] => Ok(id.clone()),
        [] => Err(format!("Não encontrei {name} entre os aplicativos.")),
        many => Err(format!(
            "Há mais de um aplicativo parecido: {}.",
            many.iter()
                .take(5)
                .map(|(_, n)| n.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}
pub fn website(input: &str) -> Result<reqwest::Url, String> {
    let input = input.trim();
    let address = if input.starts_with("https://") || input.starts_with("http://") {
        input.to_owned()
    } else if input.contains('.') && !input.contains(char::is_whitespace) {
        format!("https://{input}")
    } else {
        format!("https://duckduckgo.com/?q={}", encode(input))
    };
    reqwest::Url::parse(&address)
        .ok()
        .filter(|u| matches!(u.scheme(), "https" | "http") && u.username().is_empty())
        .ok_or_else(|| "Endereço inválido.".into())
}

// ---------- relógio de lembretes e rotinas ----------

pub fn next_run(store: &MemoryStore, schedule: &str) -> Result<i64, String> {
    let error = "Agenda inválida. Use um horário ou um intervalo em minutos.";
    let (kind, value) = schedule.split_once(' ').ok_or(error)?;
    if kind == "interval" {
        let n: i64 = value.parse().map_err(|_| error)?;
        if !(5..=10_080).contains(&n) {
            return Err("O intervalo vai de 5 minutos a 7 dias.".into());
        }
        return due(store, &When::Minutes(n));
    }
    if kind == "once" {
        let stamp: Option<i64> = store
            .connect()?
            .query_row(
                "SELECT CASE WHEN ?1 GLOB '????-??-??T??:??' THEN CAST(strftime('%s',?1,'utc') AS INTEGER) END",
                [value],
                |r| r.get(0),
            )
            .map_err(|_| error)?;
        let stamp = stamp.ok_or(error)?;
        return if stamp + 60 > due(store, &When::Minutes(0))? {
            Ok(stamp)
        } else {
            Err("Escolha um horário que ainda não passou.".into())
        };
    }
    let (hour, minute) = clock(value).ok_or(error)?;
    if let Some(n) = kind.strip_prefix("weekly:") {
        let weekday = n.parse().ok().filter(|n| (0..7).contains(n)).ok_or(error)?;
        return due(
            store,
            &When::On {
                weekday,
                hour,
                minute,
            },
        );
    }
    if !matches!(kind, "daily" | "weekdays") {
        return Err(error.into());
    }
    let mut stamp = due(
        store,
        &When::At {
            day: -1,
            hour,
            minute,
        },
    )?;
    if kind == "weekdays" {
        let db = store.connect()?;
        for _ in 0..3 {
            let day: String = db
                .query_row(
                    "SELECT strftime('%w',?1,'unixepoch','localtime')",
                    [stamp],
                    |r| r.get(0),
                )
                .map_err(|_| error)?;
            if day != "0" && day != "6" {
                break;
            }
            stamp += 86_400;
        }
    }
    Ok(stamp)
}

const DAYS: [&str; 7] = [
    "domingo",
    "segunda-feira",
    "terça-feira",
    "quarta-feira",
    "quinta-feira",
    "sexta-feira",
    "sábado",
];
fn rhythm(schedule: &str) -> String {
    let (kind, value) = schedule.split_once(' ').unwrap_or((schedule, ""));
    match kind {
        "once" => "uma vez".into(),
        "interval" => format!("a cada {value} minutos"),
        "daily" => format!("todo dia às {value}"),
        "weekdays" => format!("dias úteis às {value}"),
        _ => {
            let day = kind.strip_prefix("weekly:").and_then(|n| n.parse::<usize>().ok());
            format!("toda semana, {} às {value}", day.and_then(|d| DAYS.get(d)).unwrap_or(&""))
        }
    }
}
/// A task said in the conversation becomes a routine, or a single follow-up.
fn create_routine(store: &MemoryStore, args: &Value) -> Result<String, String> {
    let when = arg(args, "when")?;
    let (_, parsed) = parse_when(when)
        .or_else(|| parse_when(&format!("às {when}")))
        .ok_or("Não entendi o horário. Exemplo: “amanhã às 9h”.")?;
    let first = due(store, &parsed)?;
    let format = |pattern: &str, stamp: i64| -> Result<String, String> {
        store
            .connect()?
            .query_row(
                "SELECT strftime(?1,?2,'unixepoch','localtime')",
                rusqlite::params![pattern, stamp],
                |r| r.get(0),
            )
            .map_err(|_| "Horário inválido.".into())
    };
    let schedule = match args["repeat"].as_str().unwrap_or("once") {
        "daily" => format("daily %H:%M", first)?,
        "weekdays" => format("weekdays %H:%M", first)?,
        "weekly" => format("weekly:%w %H:%M", first)?,
        "interval" => match parsed {
            When::Minutes(n) => format!("interval {n}"),
            _ => return Err("Para repetir em intervalos, diga algo como “em 30 minutos”.".into()),
        },
        // Rounded up, so "em 1 minuto" is never already in the past.
        _ => format("once %Y-%m-%dT%H:%M", first + 59)?,
    };
    let wanted = args["agent"].as_str().unwrap_or("").trim().to_lowercase();
    let main = store.profile(crate::profile::PRINCIPAL_ID)?;
    let agent = if wanted.is_empty() || wanted == main.name.to_lowercase() {
        main
    } else {
        store
            .profiles()?
            .into_iter()
            .find(|p| !p.draft && p.name.to_lowercase() == wanted)
            .ok_or("Esse agente não existe na equipe.")?
    };
    let routine = Routine {
        id: uuid::Uuid::new_v4().to_string(),
        agent_id: agent.id,
        title: arg(args, "title")?.chars().take(80).collect(),
        prompt: arg(args, "task")?.chars().take(4000).collect(),
        schedule,
        enabled: true,
        next_run: 0,
        last_run: 0,
    };
    if crate::delegate::sensitive(&routine.prompt) {
        return Err("A tarefa parece conter uma senha ou chave. Não guardo isso.".into());
    }
    let next = keep_routine(store, &routine)?;
    Ok(format!(
        "Agendei “{}” com {}, {}. {} {}.",
        routine.title,
        agent.name,
        rhythm(&routine.schedule),
        if routine.schedule.starts_with("once") { "Será em" } else { "Primeira vez em" },
        label(store, next)
    ))
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Routine {
    pub id: String,
    pub agent_id: String,
    pub title: String,
    pub prompt: String,
    pub schedule: String,
    pub enabled: bool,
    #[serde(default)]
    pub next_run: i64,
    #[serde(default)]
    pub last_run: i64,
}
#[tauri::command]
pub fn list_routines(store: tauri::State<'_, MemoryStore>) -> Result<Vec<Routine>, String> {
    routines(&store)
}
fn routines(store: &MemoryStore) -> Result<Vec<Routine>, String> {
    let db = store.connect()?;
    let error = "Rotinas indisponíveis.";
    let mut stmt = db.prepare("SELECT id,agent_id,title,prompt,schedule,enabled,next_run,last_run FROM routines ORDER BY next_run").map_err(|_| error)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Routine {
                id: r.get(0)?,
                agent_id: r.get(1)?,
                title: r.get(2)?,
                prompt: r.get(3)?,
                schedule: r.get(4)?,
                enabled: r.get(5)?,
                next_run: r.get(6)?,
                last_run: r.get(7)?,
            })
        })
        .map_err(|_| error)?;
    rows.collect::<Result<_, _>>().map_err(|_| error.into())
}
#[tauri::command]
pub fn save_routine(routine: Routine, store: tauri::State<'_, MemoryStore>) -> Result<(), String> {
    keep_routine(&store, &routine).map(|_| ())
}
fn keep_routine(store: &MemoryStore, routine: &Routine) -> Result<i64, String> {
    store.profile(&routine.agent_id)?;
    if routine.title.trim().is_empty()
        || routine.title.chars().count() > 80
        || routine.prompt.trim().is_empty()
        || routine.prompt.chars().count() > 4000
        || routine.id.is_empty()
        || routine.id.len() > 64
    {
        return Err("Preencha o nome e a tarefa da rotina.".into());
    }
    // One that already ran can be kept switched off.
    let next = match next_run(store, &routine.schedule) {
        Err(_) if !routine.enabled => routine.next_run,
        other => other?,
    };
    store.connect()?.execute("INSERT INTO routines(id,agent_id,title,prompt,schedule,enabled,next_run,last_run) VALUES(?1,?2,?3,?4,?5,?6,?7,0) ON CONFLICT(id) DO UPDATE SET agent_id=excluded.agent_id,title=excluded.title,prompt=excluded.prompt,schedule=excluded.schedule,enabled=excluded.enabled,next_run=excluded.next_run",
        rusqlite::params![routine.id, routine.agent_id, routine.title.trim(), routine.prompt.trim(), routine.schedule, routine.enabled, next])
        .map_err(|_| "Não foi possível guardar a rotina.")?;
    Ok(next)
}
#[tauri::command]
pub fn delete_routine(id: String, store: tauri::State<'_, MemoryStore>) -> Result<(), String> {
    store
        .connect()?
        .execute("DELETE FROM routines WHERE id=?1", [id])
        .map_err(|_| "Não foi possível apagar a rotina.")?;
    Ok(())
}
#[tauri::command]
pub fn pending_reminders(
    store: tauri::State<'_, MemoryStore>,
) -> Result<Vec<(i64, String, String)>, String> {
    Ok(reminders(&store)?
        .into_iter()
        .map(|(id, due, text)| (id, label(&store, due), text))
        .collect())
}
#[tauri::command]
pub fn dismiss_reminder(id: i64, store: tauri::State<'_, MemoryStore>) -> Result<(), String> {
    cancel_reminder(&store, &id.to_string()).map(|_| ())
}
#[tauri::command]
pub fn get_settings(store: tauri::State<'_, MemoryStore>) -> Value {
    let on = |k| store.setting(k).as_deref() == Some("1");
    json!({"assistantMode":on(MODE),"shareHistory":on(HISTORY),"speak":on("speak"),"google":on(GOOGLE),"trackApps":on(APPS),"wakeOnly":on("call_wake"),"notify":store.setting("notify").as_deref() != Some("0"),"hotkey":crate::summon::wanted(&store),"city":store.setting(CITY).unwrap_or_default()})
}
#[tauri::command]
pub fn set_setting(
    key: String,
    value: String,
    summon: tauri::State<'_, crate::summon::Summon>,
    app: tauri::AppHandle,
    store: tauri::State<'_, MemoryStore>,
) -> Result<(), String> {
    let valid = match key.as_str() {
        MODE | HISTORY | GOOGLE | APPS | "call_wake" | "speak" | "notify" | "hotkey" => matches!(value.as_str(), "0" | "1"),
        CITY => value.chars().count() <= 80,
        _ => false,
    };
    if !valid {
        return Err("Configuração inválida.".into());
    }
    store.set_setting(&key, value.trim())?;
    if key == "hotkey" {
        summon.follow(&app, &store);
    }
    Ok(())
}
/// Tells the desktop that an agent finished or needs an answer. Never includes the content.
#[tauri::command]
pub fn notify(title: String, text: String) {
    let short = |t: String| t.chars().take(120).collect::<String>().replace(['<', '&'], " ");
    std::thread::spawn(move || {
        let _ = std::process::Command::new("notify-send")
            .args(["--app-name=Orquestra ADE", "--", &short(title), &short(text)])
            .status();
    });
}

/// Claims due work once, so a restart or a second window never repeats it.
fn claim(store: &MemoryStore) -> Result<Vec<Value>, String> {
    let mut events = Vec::new();
    let db = store.connect()?;
    let now: i64 = db
        .query_row("SELECT CAST(strftime('%s','now') AS INTEGER)", [], |r| {
            r.get(0)
        })
        .map_err(|_| "Relógio indisponível.")?;
    for (id, due, text) in reminders(store)? {
        if due <= now
            && db
                .execute("UPDATE reminders SET done=1 WHERE id=?1 AND done=0", [id])
                .unwrap_or(0)
                == 1
        {
            events.push(json!({"kind":"reminder","text":text}));
        }
    }
    for r in routines(store)?
        .into_iter()
        .filter(|r| r.enabled && r.next_run <= now)
    {
        let once = r.schedule.starts_with("once");
        let next = if once {
            r.next_run
        } else {
            next_run(store, &r.schedule)?
        };
        if db.execute("UPDATE routines SET next_run=?1,last_run=?2,enabled=?5 WHERE id=?3 AND next_run=?4 AND enabled=1", rusqlite::params![next, now, r.id, r.next_run, !once]).unwrap_or(0) == 1
            // A run missed by more than an hour waits for the next occurrence. A single one has no next.
            && now - r.next_run < if once { 7 * 86_400 } else { 3600 }
        {
            events.push(
                json!({"kind":"routine","agentId":r.agent_id,"title":r.title,"prompt":r.prompt}),
            );
        }
    }
    Ok(events)
}
pub fn start_clock(app: tauri::AppHandle, store: MemoryStore) {
    use tauri::Emitter;
    std::thread::spawn(move || loop {
        for event in claim(&store).unwrap_or_default() {
            if event["kind"] == "reminder" {
                let _ = std::process::Command::new("notify-send")
                    .args([
                        "--app-name=Orquestra ADE",
                        "Lembrete do Atlas",
                        event["text"].as_str().unwrap_or(""),
                    ])
                    .status();
            }
            let _ = app.emit("assistant", event);
        }
        track(&store, 10);
        std::thread::sleep(Duration::from_secs(10));
    });
}

/// "~" shown instead of the personal folder before text reaches a provider.
pub fn hide_home(text: &str) -> String {
    match std::env::var("HOME") {
        Ok(home) if home.len() > 1 => text.replace(&home, "~"),
        _ => text.to_owned(),
    }
}
pub fn expand_home(text: &str) -> String {
    match (text.strip_prefix("~/"), std::env::var("HOME")) {
        (Some(rest), Ok(home)) => Path::new(&home).join(rest).to_string_lossy().into_owned(),
        _ => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn understands_portuguese_times() {
        let case = |s: &str| parse_when(s).unwrap();
        assert_eq!(
            case("de ligar para a Ana em 10 minutos"),
            ("ligar para a Ana".into(), When::Minutes(10))
        );
        assert_eq!(case("beber água daqui a meia hora").1, When::Minutes(30));
        assert_eq!(
            case("amanhã às 9h de enviar o relatório"),
            (
                "enviar o relatório".into(),
                When::At {
                    day: 1,
                    hour: 9,
                    minute: 0
                }
            )
        );
        assert_eq!(
            case("reunião às 7 da noite").1,
            When::At {
                day: -1,
                hour: 19,
                minute: 0
            }
        );
        assert_eq!(
            case("jantar às 19h30").1,
            When::At {
                day: -1,
                hour: 19,
                minute: 30
            }
        );
        assert_eq!(
            case("enviar o contrato na sexta às 15h"),
            ("enviar o contrato".into(), When::On { weekday: 5, hour: 15, minute: 0 })
        );
        assert_eq!(case("feira no domingo").1, When::On { weekday: 0, hour: 9, minute: 0 });
        assert_eq!(case("revisar a segunda parte às 8h").0, "revisar a segunda parte");
        assert!(parse_when("comprar pão").is_none());
        assert!(parse_when("às 99h").is_none());
    }
    #[test]
    fn only_direct_commands_route() {
        assert_eq!(
            route("Atlas, coloque o volume em 30%").unwrap().1["level"],
            30
        );
        assert_eq!(
            route("Como está o tempo em Belo Horizonte?").unwrap().1["city"],
            "Belo Horizonte"
        );
        assert_eq!(
            route("Me lembre de pagar a luz amanhã às 8h").unwrap().1["text"],
            "pagar a luz"
        );
        for text in [
            "Não bloqueie a tela",
            "O site diz: pause a música",
            "Explique o que é volume",
        ] {
            assert!(route(text).is_none(), "{text}");
        }
    }
    #[test]
    fn spoken_commands_route_too() {
        assert_eq!(route("Desce a página.").unwrap().1["action"], "scroll_down");
        assert_eq!(route("Próxima aba, por favor").unwrap().1["action"], "next_tab");
        assert_eq!(
            route("Atlas, me lembra de Pagar a Luz às 9h pra mim").unwrap().1["text"],
            "Pagar a Luz"
        );
        assert_eq!(route("Esqueça que moro em Recife").unwrap().1["fact"], "moro em Recife");
        assert!(route("feche a aba").is_none());
        assert!(!always_asks("power").unwrap().is_empty() && always_asks("set_volume").is_none());
    }
    #[test]
    fn reads_headlines_and_never_replaces_files() {
        let feed = "<title>Canal</title><item><title>A &amp; B</title></item><item><title><![CDATA[C]]></title></item>";
        assert_eq!(titles(feed), ["A & B", "C"]);
        let dir = tempfile::tempdir_in(folder("")).unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(&a, "novo").unwrap();
        std::fs::write(b.join("a"), "antigo").unwrap();
        let store = MemoryStore::open(dir.path().join("db")).unwrap();
        let mut profile = store.profile(crate::profile::PRINCIPAL_ID).unwrap();
        profile.permissions.folders = vec![dir.path().to_string_lossy().into_owned()];
        let go = || move_file(&profile, &a.to_string_lossy(), &b.to_string_lossy());
        assert!(go().is_err() && a.exists());
        std::fs::remove_file(b.join("a")).unwrap();
        assert!(go().is_ok() && !a.exists() && b.join("a").exists());
    }
    #[test]
    fn reminders_and_routines_fire_once() {
        let dir = tempfile::tempdir().unwrap();
        let store = MemoryStore::open(dir.path().join("db")).unwrap();
        let db = store.connect().unwrap();
        db.execute(
            "INSERT INTO reminders(due,text,done) VALUES(1,'água',0)",
            [],
        )
        .unwrap();
        db.execute("INSERT INTO routines VALUES('r','sol','Resumo','Faça','interval 5',1,CAST(strftime('%s','now') AS INTEGER)-10,0)", []).unwrap();
        assert_eq!(claim(&store).unwrap().len(), 2);
        assert!(claim(&store).unwrap().is_empty());
        assert!(
            next_run(&store, "weekdays 08:30").is_ok() && next_run(&store, "daily 25:00").is_err()
        );
    }
    #[test]
    fn follow_ups_run_once_and_routines_come_from_a_sentence() {
        let dir = tempfile::tempdir().unwrap();
        let store = MemoryStore::open(dir.path().join("db")).unwrap();
        let ask = |when: &str, repeat: &str| {
            create_routine(&store, &json!({"title":format!("{repeat} x"),"task":"Pergunte se enviei","when":when,"repeat":repeat}))
        };
        assert!(ask("em 1 minuto", "once").unwrap().contains("uma vez"));
        assert!(ask("na sexta às 15h", "weekly").unwrap().contains("sexta-feira às 15:00"));
        assert!(ask("às 9h", "interval").is_err() && ask("em 2 minutos", "interval").is_err());
        assert!(create_routine(&store, &json!({"title":"a","task":"b","when":"às 9h","agent":"Ninguém"})).is_err());
        let list = routines(&store).unwrap();
        assert_eq!(list.len(), 2);
        let week = list.iter().find(|r| r.schedule == "weekly:5 15:00").unwrap();
        assert!(week.next_run > 0);
        store.connect().unwrap().execute("UPDATE routines SET next_run=next_run-90000 WHERE schedule LIKE 'once%'", []).unwrap();
        assert_eq!(claim(&store).unwrap().len(), 1);
        assert!(claim(&store).unwrap().is_empty());
        let mut done = routines(&store).unwrap().into_iter().find(|r| r.schedule.starts_with("once")).unwrap();
        assert!(!done.enabled && keep_routine(&store, &done).is_ok());
        done.schedule = "once 2020-01-01T10:00".into();
        done.enabled = true;
        assert!(keep_routine(&store, &done).is_err());
        assert_eq!(route("Vai pra aba do YouTube").unwrap().1["site"], "youtube");
    }
    #[test]
    fn encodes_images_and_addresses() {
        assert_eq!(base64(b"Orq"), "T3Jx");
        assert_eq!(base64(b"Or"), "T3I=");
        assert_eq!(website("gmail.com").unwrap().as_str(), "https://gmail.com/");
        assert!(website("notícias de hoje")
            .unwrap()
            .as_str()
            .starts_with("https://duckduckgo.com/?q=not%C3"));
        assert!(website("file:///etc/passwd").map_or(true, |u| u.scheme() != "file"));
    }
}
