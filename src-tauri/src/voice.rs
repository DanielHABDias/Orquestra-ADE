// Resposta falada e escuta com a palavra "Atlas". Fluxo adaptado do OpenUltron
// 655b514d (ultron_desktop.py, Apache-2.0): trechos curtos, transcrição local e janela de continuação.
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{Emitter, State};

#[derive(Default)]
struct Inner {
    speaking: Option<u32>,
    spoken: (f64, f64),
    listener: Option<(Child, Child)>,
    follow_until: f64,
    turn: u64,
}
#[derive(Clone, Default)]
pub struct Voice(Arc<Mutex<Inner>>);

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}
/// Text for the ear: no code, links or Markdown marks, and only the opening of long answers.
pub fn spoken(text: &str) -> String {
    let mut out = String::new();
    let mut code = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            code = !code;
            continue;
        }
        if code || line.trim_start().starts_with('|') {
            continue;
        }
        let words: Vec<_> = line
            .split_whitespace()
            .filter(|w| !w.contains("://"))
            .collect();
        let line: String = words
            .join(" ")
            .chars()
            .filter(|c| !matches!(c, '*' | '`' | '#' | '_' | '>' | '[' | ']'))
            .collect();
        let line = line.trim().trim_start_matches("- ").trim();
        if !line.is_empty() {
            out.push_str(line);
            out.push_str(if line.ends_with(['.', '!', '?', ':']) {
                " "
            } else {
                ". "
            });
        }
    }
    let out = out.trim();
    if out.chars().count() <= 600 {
        return out.into();
    }
    let short: String = out.chars().take(600).collect();
    match short.rfind(". ") {
        Some(i) => format!("{} O restante está na tela.", &short[..=i]),
        None => short,
    }
}

impl Voice {
    fn hush(&self) {
        if let Ok(mut inner) = self.0.lock() {
            if inner.speaking.take().is_some() {
                let _ = Command::new("spd-say").arg("-C").status();
                inner.spoken.1 = now();
            }
        }
    }
    pub fn stop(&self) {
        self.hush();
        if let Ok(mut inner) = self.0.lock() {
            if let Some((mut mic, mut ear)) = inner.listener.take() {
                let _ = mic.kill();
                let _ = ear.kill();
                let _ = mic.wait();
                let _ = ear.wait();
            }
        }
    }
}

#[tauri::command]
pub fn speak(text: String, voice: State<'_, Voice>, app: tauri::AppHandle) -> Result<(), String> {
    let text = spoken(&text);
    if text.is_empty() {
        return Ok(());
    }
    voice.hush();
    let mut child = Command::new("spd-say")
        .args(["-w", "-l", "pt-BR", "-r", "10", "--", &text])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Instale o speech-dispatcher para ouvir as respostas.")?;
    let id = child.id();
    if let Ok(mut inner) = voice.0.lock() {
        inner.speaking = Some(id);
        inner.spoken = (now(), f64::MAX);
    }
    let voice = voice.inner().clone();
    std::thread::spawn(move || {
        let _ = app.emit("voice", json!({"kind":"speaking"}));
        let _ = child.wait();
        if let Ok(mut inner) = voice.0.lock() {
            if inner.speaking == Some(id) {
                inner.speaking = None;
                inner.spoken.1 = now();
                inner.follow_until = now() + 8.0;
            }
        }
        let _ = app.emit("voice", json!({"kind":"quiet"}));
    });
    Ok(())
}
#[tauri::command]
pub fn stop_speaking(voice: State<'_, Voice>) {
    voice.hush();
}

#[derive(Debug, PartialEq)]
pub enum Heard {
    Ignore,
    Stop,
    Wake,
    Command(String),
}
/// What one transcribed burst means. `follow` is true right after Atlas spoke or was called.
pub fn understand(text: &str, follow: bool, speaking: bool) -> Heard {
    let text = text.trim();
    let words: Vec<&str> = text.split_whitespace().collect();
    let plain = |w: &str| {
        w.trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
            .replace('á', "a")
    };
    let wake = words.iter().take(4).position(|w| {
        matches!(
            plain(w).as_str(),
            "atlas" | "atlás" | "atlaz" | "atilas" | "altas"
        )
    });
    let rest = wake.map(|i| {
        words[i + 1..]
            .join(" ")
            .trim_start_matches([',', '.', ' '])
            .to_owned()
    });
    let said = plain(rest.as_deref().unwrap_or(text));
    let stop = [
        "pare",
        "para",
        "silêncio",
        "chega",
        "cancela",
        "cancelar",
        "pare de falar",
    ];
    if (speaking || follow || wake.is_some()) && stop.contains(&said.as_str()) {
        return Heard::Stop;
    }
    if speaking && wake.is_none() {
        return Heard::Ignore;
    }
    // Phrases Whisper invents from silence or music.
    let noise = said.is_empty()
        || [
            "legendas pela",
            "legenda por",
            "inscreva-se",
            "obrigado por assistir",
            "tchau tchau",
        ]
        .iter()
        .any(|n| said.starts_with(n));
    match rest {
        Some(r) if r.chars().count() < 2 => Heard::Wake,
        Some(r) => Heard::Command(r),
        None if follow && !noise && words.len() > 1 => Heard::Command(text.into()),
        None => Heard::Ignore,
    }
}

#[tauri::command]
pub fn listen(on: bool, voice: State<'_, Voice>, app: tauri::AppHandle) -> Result<(), String> {
    voice.stop();
    if !on {
        return Ok(());
    }
    let (python, model) = crate::media::speech_paths()?;
    let error = "Não foi possível abrir o microfone.";
    let mut mic = Command::new("/usr/bin/ffmpeg")
        .args([
            "-nostdin",
            "-loglevel",
            "error",
            "-f",
            "pulse",
            "-i",
            "default",
            "-ac",
            "1",
            "-ar",
            "16000",
            "-f",
            "s16le",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| error)?;
    let pipe = mic.stdout.take().ok_or(error)?;
    let ear = Command::new(python)
        .args(["-I", "-u", "-c", include_str!("listen.py")])
        .arg(model)
        .stdin(pipe)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let mut ear = match ear {
        Ok(ear) => ear,
        Err(_) => {
            let _ = mic.kill();
            let _ = mic.wait();
            return Err("Falha ao iniciar o Whisper.".into());
        }
    };
    let output = ear.stdout.take().ok_or(error)?;
    let turn = {
        let mut inner = voice.0.lock().map_err(|_| error)?;
        inner.listener = Some((mic, ear));
        inner.turn += 1;
        inner.turn
    };
    let voice = voice.inner().clone();
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            let Ok(event) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if event["kind"] != "text" {
                let _ = app.emit("voice", event);
                continue;
            }
            let (start, end) = (
                event["start"].as_f64().unwrap_or_default(),
                event["end"].as_f64().unwrap_or_default(),
            );
            let (follow, speaking) = match voice.0.lock() {
                Ok(i) => (
                    start < i.follow_until && i.speaking.is_none(),
                    start < i.spoken.1 + 0.3 && end > i.spoken.0,
                ),
                Err(_) => break,
            };
            let heard = understand(event["text"].as_str().unwrap_or(""), follow, speaking);
            let answer = match heard {
                Heard::Ignore => json!({"kind":"ready"}),
                Heard::Stop => {
                    voice.hush();
                    json!({"kind":"stop"})
                }
                Heard::Wake => {
                    voice.hush();
                    if let Ok(mut i) = voice.0.lock() {
                        i.follow_until = now() + 8.0;
                    }
                    json!({"kind":"wake"})
                }
                Heard::Command(text) => {
                    voice.hush();
                    json!({"kind":"command","text":text})
                }
            };
            let _ = app.emit("voice", answer);
        }
        if voice.0.lock().is_ok_and(|i| i.turn == turn) {
            let _ = app.emit("voice", json!({"kind":"off"}));
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wake_word_and_follow_up() {
        assert_eq!(
            understand("Atlas, que horas são?", false, false),
            Heard::Command("que horas são?".into())
        );
        assert_eq!(understand("Ei, Atlas.", false, false), Heard::Wake);
        assert_eq!(
            understand("vamos almoçar agora", false, false),
            Heard::Ignore
        );
        assert_eq!(
            understand("e amanhã de manhã?", true, false),
            Heard::Command("e amanhã de manhã?".into())
        );
        assert_eq!(
            understand("isso foi o Atlas falando", false, true),
            Heard::Command("falando".into())
        );
        assert_eq!(
            understand("o tempo hoje está bom", false, true),
            Heard::Ignore
        );
        assert_eq!(understand("Pare!", false, true), Heard::Stop);
    }
    #[test]
    fn speech_skips_markup() {
        assert_eq!(
            spoken("**Olá**\n```rs\nx\n```\n- item https://a.b"),
            "Olá. item."
        );
    }
}
