// Chamada de voz com o Atlas: escuta contínua, resposta falada por frases, interrupção e parada.
// Fluxo adaptado do OpenUltron 655b514d (ultron_desktop.py e pilot_mode.py, Apache-2.0): trechos
// curtos, transcrição local, descarte do próprio eco e Esc duas vezes para parar.
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    io::{BufRead, BufReader, Read, Write},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{Emitter, Manager, State};

static CALL: AtomicBool = AtomicBool::new(false);
/// True from the moment the user starts a call until it ends.
pub fn in_call() -> bool {
    CALL.load(Ordering::Relaxed)
}

#[derive(Default)]
struct Inner {
    queue: VecDeque<String>,
    talking: bool,
    /// Moves when speech is cut, so an old speaking thread knows it is over.
    cut: u64,
    spoken: (f64, f64),
    said: VecDeque<(f64, String)>,
    ear: Vec<Child>,
    watcher: Option<Child>,
    follow_until: f64,
    turn: u64,
    /// Inside a call, answer only after the word "Atlas".
    wake_only: bool,
    /// Voiceprints collected while Atlas learns the owner's voice.
    samples: Vec<Vec<f32>>,
}
/// The natural voice keeps its model loaded, so sentences start without delay.
struct Mouth {
    child: Child,
    input: ChildStdin,
    done: std::sync::mpsc::Receiver<(u64, bool)>,
    /// Sentences asked so far. A late answer to a cut sentence must not count for the next one.
    asked: u64,
}
impl Drop for Mouth {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Mouth {
    fn open() -> Option<Self> {
        let (python, model) = crate::media::natural_voice()?;
        let mut child = Command::new(python)
            .args(["-I", "-u", "-c", include_str!("speak.py")])
            .arg(model)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let (input, output) = (child.stdin.take()?, child.stdout.take()?);
        let (tell, done) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                let mut parts = line.split(' ');
                let done = parts.next() == Some("done");
                let id = parts.next().and_then(|n| n.parse().ok()).unwrap_or(0);
                if tell.send((id, done)).is_err() {
                    break;
                }
            }
        });
        Some(Self {
            child,
            input,
            done,
            asked: 0,
        })
    }
    fn say(&mut self, text: &str) -> Option<u64> {
        self.asked += 1;
        let id = self.asked;
        self.order(json!({"id":id,"text":text})).then_some(id)
    }
    fn order(&mut self, order: Value) -> bool {
        writeln!(self.input, "{order}").is_ok()
    }
}
#[derive(Clone, Default)]
pub struct Voice(Arc<Mutex<Inner>>, Arc<Mutex<Option<Mouth>>>);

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

fn end(children: impl IntoIterator<Item = Child>) {
    for mut child in children {
        let _ = child.kill();
        let _ = child.wait();
    }
}

impl Voice {
    fn hush(&self) {
        let was = self.0.lock().is_ok_and(|mut i| {
            i.queue.clear();
            i.cut += 1;
            if i.talking {
                i.spoken.1 = now();
            }
            std::mem::take(&mut i.talking)
        });
        if was {
            match self.1.lock() {
                Ok(mut mouth) if mouth.is_some() => {
                    if !mouth
                        .as_mut()
                        .is_some_and(|m| m.order(json!({"stop":true})))
                    {
                        *mouth = None;
                    }
                }
                _ => {
                    let _ = Command::new("spd-say").arg("-C").status();
                }
            }
        }
    }
    fn deafen(&self) {
        let ear = match self.0.lock() {
            Ok(mut i) => {
                i.turn += 1;
                std::mem::take(&mut i.ear)
            }
            Err(_) => return,
        };
        end(ear);
    }
    pub fn stop(&self) {
        CALL.store(false, Ordering::Relaxed);
        self.hush();
        self.deafen();
        let watcher = self.0.lock().ok().and_then(|mut i| i.watcher.take());
        end(watcher);
    }
    /// Speaks one sentence with the natural voice and waits. False when it is not available.
    fn natural(&self, text: &str, cut: u64) -> bool {
        let id = {
            let Ok(mut mouth) = self.1.lock() else {
                return false;
            };
            if mouth.is_none() {
                *mouth = Mouth::open();
            }
            let mut id = mouth.as_mut().and_then(|m| m.say(text));
            // It leaves by itself after a long silence.
            if id.is_none() && mouth.is_some() {
                *mouth = Mouth::open();
                id = mouth.as_mut().and_then(|m| m.say(text));
            }
            let Some(id) = id else {
                *mouth = None;
                return false;
            };
            id
        };
        let end = now() + 90.0;
        loop {
            if !self.0.lock().is_ok_and(|i| i.cut == cut) {
                return true;
            }
            let answer = match self.1.lock() {
                Ok(mouth) => match mouth.as_ref() {
                    Some(m) => m.done.try_recv(),
                    None => return false,
                },
                Err(_) => return false,
            };
            match answer {
                Ok((of, done)) if of == id => return done,
                Ok(_) => {}
                Err(std::sync::mpsc::TryRecvError::Empty) if now() < end => {
                    std::thread::sleep(std::time::Duration::from_millis(15))
                }
                Err(_) => {
                    if let Ok(mut mouth) = self.1.lock() {
                        *mouth = None;
                    }
                    return false;
                }
            }
        }
    }
    fn say(&self, app: &tauri::AppHandle, text: String) {
        let Ok(mut inner) = self.0.lock() else { return };
        inner.queue.push_back(text);
        if inner.talking {
            return;
        }
        inner.talking = true;
        inner.spoken = (now(), f64::MAX);
        let (voice, app, cut) = (self.clone(), app.clone(), inner.cut);
        drop(inner);
        std::thread::spawn(move || {
            let _ = app.emit("voice", json!({"kind":"speaking"}));
            loop {
                let next = match voice.0.lock() {
                    Ok(mut i) if i.cut == cut => match i.queue.pop_front() {
                        Some(text) => {
                            i.said.push_back((now(), text.clone()));
                            if i.said.len() > 12 {
                                i.said.pop_front();
                            }
                            text
                        }
                        None => {
                            i.talking = false;
                            i.spoken.1 = now();
                            i.follow_until = now() + 8.0;
                            break;
                        }
                    },
                    _ => break,
                };
                if voice.natural(&next, cut) || !voice.0.lock().is_ok_and(|i| i.cut == cut) {
                    continue;
                }
                let done = Command::new("spd-say")
                    .args(["-w", "-l", "pt-BR", "-r", "10", "--", &next])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                if done.is_err() {
                    let _ = app.emit("voice", json!({"kind":"mute"}));
                }
            }
            if voice.0.lock().is_ok_and(|i| !i.talking) {
                let _ = app.emit("voice", json!({"kind":"quiet"}));
            }
        });
    }
}

/// With `more`, waits for what is being said. Otherwise replaces it.
#[tauri::command]
pub fn speak(text: String, more: Option<bool>, voice: State<'_, Voice>, app: tauri::AppHandle) {
    let text = spoken(&text);
    if !more.unwrap_or(false) {
        voice.hush();
    }
    if text.chars().any(char::is_alphanumeric) {
        voice.say(&app, text);
    }
}
#[tauri::command]
pub fn stop_speaking(voice: State<'_, Voice>) {
    voice.hush();
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 2)
        .map(Into::into)
        .collect()
}
/// Share of the heard words that Atlas itself just said.
fn echoed(heard: &str, said: &str) -> f64 {
    let (heard, said) = (words(heard), words(said));
    if heard.is_empty() {
        return 0.0;
    }
    heard.iter().filter(|w| said.contains(w)).count() as f64 / heard.len() as f64
}

#[derive(Debug, PartialEq)]
pub enum Heard {
    Ignore,
    Stop,
    Wake,
    End,
    Command(String),
}
#[derive(Clone, Copy, Default)]
pub struct Moment<'a> {
    /// Atlas spoke or was called a moment ago.
    pub follow: bool,
    /// The burst overlaps Atlas talking.
    pub speaking: bool,
    /// A call without the wake word: everything said is for Atlas.
    pub open: bool,
    /// What Atlas said in the last seconds.
    pub said: &'a str,
}
/// What one transcribed burst means.
pub fn understand(text: &str, moment: Moment<'_>) -> Heard {
    let Moment {
        follow,
        speaking,
        open,
        said: own,
    } = moment;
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
        "para de falar",
        "pare tudo",
        "para tudo",
        "pode parar",
        "espera",
        "espere",
    ];
    if in_call() && (open || wake.is_some()) && farewell(&said) {
        return Heard::End;
    }
    // While Atlas talks, Whisper may garble the ending: "podi parar".
    let cut_in = speaking
        && words.len() <= 2
        && self::words(&said)
            .iter()
            .any(|w| ["pare", "para", "parar", "chega", "silêncio"].contains(&w.as_str()));
    if cut_in
        || (speaking || follow || open || wake.is_some()) && stop.contains(&said.as_str())
    {
        return Heard::Stop;
    }
    if wake.is_none() {
        // The microphone also hears the loudspeaker. A real interruption has words of its own.
        let own = echoed(text, own);
        let echo = own >= 0.7;
        let interrupts = open && self::words(text).len() >= 3 && own < 0.3;
        if echo || (speaking && !interrupts) {
            return Heard::Ignore;
        }
    }
    // Phrases Whisper invents from silence or music.
    let noise = !said.chars().any(char::is_alphanumeric)
        || [
            "legendas pela",
            "legenda por",
            "inscreva-se",
            "obrigado por assistir",
            "tchau tchau",
            "obrigado por ver",
            "e aí",
        ]
        .iter()
        .any(|n| said.starts_with(n));
    match rest {
        Some(r) if r.chars().count() < 2 => Heard::Wake,
        Some(r) => Heard::Command(r),
        None if (follow || open)
            && !noise
            && (words.len() > 1 || short(&said) || crate::assistant::route(text).is_some()) =>
        {
            Heard::Command(text.into())
        }
        None => Heard::Ignore,
    }
}

/// One-word answers worth hearing. Whisper invents other lone words from noise.
fn short(said: &str) -> bool {
    matches!(
        said,
        "sim" | "não" | "nao" | "pode" | "confirmo" | "confirma" | "confirmar" | "claro" | "isso"
            | "ok" | "okay" | "negativo" | "continue" | "continua" | "autorizo"
    )
}
fn farewell(said: &str) -> bool {
    let said = said.trim_start_matches("pode ");
    [
        "encerrar a chamada",
        "encerrar chamada",
        "encerre a chamada",
        "encerra a chamada",
        "desligar a chamada",
        "desligue a chamada",
        "desliga a chamada",
        "finalizar a chamada",
        "finalize a chamada",
    ]
    .contains(&said)
}

fn source() -> Vec<String> {
    #[cfg(debug_assertions)]
    if let (Some(_), Ok(file)) = (
        std::env::var_os("ORQUESTRA_DATA_DIR"),
        std::env::var("ORQUESTRA_TEST_AUDIO"),
    ) {
        return vec!["-re".into(), "-i".into(), file];
    }
    ["-f", "pulse", "-i", "default"].map(Into::into).into()
}

impl Voice {
    fn hear(&self, app: &tauri::AppHandle) -> Result<(), String> {
        self.deafen();
        let (python, model) = crate::media::speech_paths()?;
        let error = "Não foi possível abrir o microfone.";
        let mut mic = Command::new("/usr/bin/ffmpeg")
            .args(["-nostdin", "-loglevel", "error"])
            .args(source())
            .args(["-ac", "1", "-ar", "16000", "-f", "s16le", "pipe:1"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| error)?;
        let pipe = mic.stdout.take().ok_or(error)?;
        let ear = Command::new(python)
            .args(["-I", "-u", "-c"])
            .arg(concat!(
                include_str!("voiceprint.py"),
                include_str!("listen.py")
            ))
            .arg(model)
            .args(
                crate::media::owner_voice()
                    .filter(|(_, print)| print.is_file())
                    .map(|(model, print)| [model, print])
                    .into_iter()
                    .flatten(),
            )
            .stdin(pipe)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let mut ear = match ear {
            Ok(ear) => ear,
            Err(_) => {
                end([mic]);
                return Err("Falha ao iniciar o Whisper.".into());
            }
        };
        let output = ear.stdout.take().ok_or(error)?;
        let turn = {
            let mut inner = self.0.lock().map_err(|_| error)?;
            inner.ear = vec![mic, ear];
            inner.turn += 1;
            inner.turn
        };
        let (voice, app) = (self.clone(), app.clone());
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                let Ok(event) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if event["kind"] != "text" {
                    let _ = app.emit("voice", event);
                    continue;
                }
                voice.heard(&app, &event);
            }
            if voice.0.lock().is_ok_and(|i| i.turn == turn) {
                voice.stop();
                let _ = app.emit("voice", json!({"kind":"off"}));
            }
        });
        Ok(())
    }
    fn heard(&self, app: &tauri::AppHandle, event: &Value) {
        let (start, end) = (
            event["start"].as_f64().unwrap_or_default(),
            event["end"].as_f64().unwrap_or_default(),
        );
        let text = event["text"].as_str().unwrap_or("");
        let heard = {
            let Ok(i) = self.0.lock() else { return };
            let said: Vec<_> = i
                .said
                .iter()
                .filter(|(at, _)| now() - at < 25.0)
                .map(|(_, t)| t.as_str())
                .collect();
            let speaking = start < i.spoken.1 + 0.4 && end > i.spoken.0;
            understand(
                text,
                Moment {
                    follow: start < i.follow_until && !i.talking,
                    speaking,
                    open: !i.wake_only,
                    // Long after it stopped talking, repeating its words is a real request.
                    said: &if start < i.spoken.1 + 2.0 {
                        said.join(" ")
                    } else {
                        String::new()
                    },
                },
            )
        };
        let answer = match heard {
            Heard::Ignore => json!({"kind":"ready"}),
            Heard::Stop => {
                self.hush();
                json!({"kind":"stop"})
            }
            Heard::End => {
                self.stop();
                json!({"kind":"off"})
            }
            Heard::Wake => {
                self.hush();
                if let Ok(mut i) = self.0.lock() {
                    i.follow_until = now() + 8.0;
                }
                json!({"kind":"wake"})
            }
            Heard::Command(text) => {
                self.hush();
                json!({"kind":"command","text":text})
            }
        };
        let _ = app.emit("voice", answer);
    }
    /// Esc twice stops Atlas from any window.
    fn watch(&self, app: &tauri::AppHandle) {
        let child = Command::new("/usr/bin/python3")
            .args(["-I", "-c", include_str!("escape.py")])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut child) = child else { return };
        let Some(output) = child.stdout.take() else {
            return;
        };
        if let Ok(mut inner) = self.0.lock() {
            inner.watcher = Some(child);
        }
        let (voice, app) = (self.clone(), app.clone());
        std::thread::spawn(move || {
            for _ in BufReader::new(output).lines().map_while(Result::ok) {
                voice.hush();
                let _ = app.emit("voice", json!({"kind":"stop"}));
            }
        });
    }
}

const PILL: &str = "call";
/// Small floating window, so the call stays visible while Atlas works in other programs.
fn pill(app: &tauri::AppHandle) -> tauri::Result<()> {
    if app.get_webview_window(PILL).is_some() {
        return Ok(());
    }
    let (width, height) = (372.0, 92.0);
    let mut window = tauri::WebviewWindowBuilder::new(
        app,
        PILL,
        tauri::WebviewUrl::App("index.html#chamada".into()),
    )
    .title("Chamada com o Atlas")
    .inner_size(width, height)
    // GTK gives fixed-size windows at least 200 pixels, so the limits do that job.
    .min_inner_size(width, height)
    .max_inner_size(width, height)
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .visible_on_all_workspaces(true)
    .skip_taskbar(true)
    // Clicking "Sim" must not take the focus from the program Atlas is using.
    .focusable(false)
    .focused(false)
    .visible(false);
    if let Some(m) = app.primary_monitor()? {
        let area = m.work_area();
        let scale = m.scale_factor();
        window = window.position(
            (f64::from(area.position.x) + f64::from(area.size.width)) / scale - width - 20.0,
            (f64::from(area.position.y) + f64::from(area.size.height)) / scale - height - 20.0,
        );
    }
    window.build().map(|_| ())
}
/// Shown only while the user is looking at something else.
pub fn show_pill(app: &tauri::AppHandle, show: bool) {
    if let Some(w) = app.get_webview_window(PILL) {
        let _ = if show && in_call() { w.show() } else { w.hide() };
    }
}

#[tauri::command]
pub async fn start_call(
    wake_only: bool,
    voice: State<'_, Voice>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    voice.stop();
    voice.hear(&app)?;
    if let Ok(mut inner) = voice.0.lock() {
        inner.wake_only = wake_only;
        inner.said.clear();
    }
    CALL.store(true, Ordering::Relaxed);
    voice.watch(&app);
    // The call works without the floating window.
    let _ = pill(&app);
    Ok(())
}
#[tauri::command]
pub async fn end_call(voice: State<'_, Voice>, app: tauri::AppHandle) -> Result<(), String> {
    voice.stop();
    show_pill(&app, false);
    Ok(())
}
/// Muted, the microphone is really closed.
#[tauri::command]
pub async fn mute_call(
    muted: bool,
    voice: State<'_, Voice>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    if !in_call() {
        return Err("Não há chamada em andamento.".into());
    }
    if muted {
        voice.deafen();
        Ok(())
    } else {
        voice.hear(&app)
    }
}
/// Whether Atlas can tell voices apart, already knows the owner, and which voice it speaks with.
#[tauri::command]
pub fn owner_voice() -> Value {
    let found = crate::media::owner_voice();
    json!({
        "available": found.is_some(),
        "learned": found.is_some_and(|(_, print)| print.is_file()),
        "natural": crate::media::natural_voice().is_some(),
    })
}
/// Records five seconds of the owner. After the third sample the voiceprint is kept on this computer.
#[tauri::command]
pub async fn learn_voice(step: usize, voice: State<'_, Voice>) -> Result<bool, String> {
    if in_call() {
        return Err("Encerre a chamada antes de ensinar sua voz.".into());
    }
    let (python, _) = crate::media::speech_paths()?;
    let (model, print) = crate::media::owner_voice().ok_or("O modelo de voz não está instalado.")?;
    let sample = tauri::async_runtime::spawn_blocking(move || sample(python, model))
        .await
        .map_err(|_| "Falha ao gravar.")??
        .ok_or("Não ouvi bem. Fale a frase inteira, perto do microfone.")?;
    let mut inner = voice.0.lock().map_err(|_| "Voz indisponível.")?;
    if step == 0 {
        inner.samples.clear();
    }
    if step != inner.samples.len() {
        return Err("Comece de novo pela primeira frase.".into());
    }
    if inner.samples.iter().any(|s| alike(s, &sample) < 0.3) {
        return Err("Esta gravação soou como outra voz. Repita a frase sem outros sons por perto.".into());
    }
    inner.samples.push(sample);
    if inner.samples.len() < 3 {
        return Ok(false);
    }
    let owner = average(&std::mem::take(&mut inner.samples));
    let keep = || -> std::io::Result<()> {
        use std::os::unix::fs::OpenOptionsExt;
        let part = print.with_extension("part");
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&part)?;
        file.write_all(json!(owner).to_string().as_bytes())?;
        std::fs::rename(part, &print)
    };
    keep().map_err(|_| "Não foi possível guardar sua voz.")?;
    Ok(true)
}
#[tauri::command]
pub fn forget_voice() -> Result<(), String> {
    match crate::media::owner_voice() {
        Some((_, print)) if print.is_file() => {
            std::fs::remove_file(print).map_err(|_| "Não foi possível apagar sua voz.".into())
        }
        _ => Ok(()),
    }
}
fn sample(
    python: std::path::PathBuf,
    model: std::path::PathBuf,
) -> Result<Option<Vec<f32>>, String> {
    let error = "Não foi possível abrir o microfone.";
    let mut mic = Command::new("/usr/bin/ffmpeg")
        .args(["-nostdin", "-loglevel", "error"])
        .args(source())
        .args(["-t", "5", "-ac", "1", "-ar", "16000", "-f", "s16le", "pipe:1"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| error)?;
    let mut audio = Vec::new();
    let read = mic
        .stdout
        .take()
        .map(|mut out| out.read_to_end(&mut audio));
    end([mic]);
    if !matches!(read, Some(Ok(n)) if n > 0) {
        return Err(error.into());
    }
    let mut child = Command::new(python)
        .args(["-I", "-c"])
        .arg(concat!(include_str!("voiceprint.py"), include_str!("learn.py")))
        .arg(model)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Falha ao analisar a voz.")?;
    if let Some(mut input) = child.stdin.take() {
        let _ = input.write_all(&audio);
    }
    let out = child
        .wait_with_output()
        .map_err(|_| "Falha ao analisar a voz.")?;
    serde_json::from_slice(&out.stdout).map_err(|_| "Falha ao analisar a voz.".into())
}
fn alike(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
fn average(samples: &[Vec<f32>]) -> Vec<f32> {
    let mut sum = vec![0.0; samples.first().map_or(0, Vec::len)];
    for s in samples {
        for (total, v) in sum.iter_mut().zip(s) {
            *total += v;
        }
    }
    let size = alike(&sum, &sum).sqrt().max(f32::EPSILON);
    sum.iter().map(|v| v / size).collect()
}

#[tauri::command]
pub fn show_main(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wake(text: &str, follow: bool, speaking: bool) -> Heard {
        understand(
            text,
            Moment {
                follow,
                speaking,
                ..Default::default()
            },
        )
    }
    fn call(text: &str, speaking: bool, said: &str) -> Heard {
        understand(
            text,
            Moment {
                open: true,
                speaking,
                said,
                ..Default::default()
            },
        )
    }
    #[test]
    fn a_call_hears_everything_but_itself() {
        let command = |t: &str| Heard::Command(t.into());
        assert_eq!(call("Abre a calculadora.", false, ""), command("Abre a calculadora."));
        assert_eq!(call("Sim.", false, ""), command("Sim."));
        assert_eq!(call("Você.", false, ""), Heard::Ignore);
        let said = "Abri a calculadora e o resultado é cinquenta e seis";
        assert_eq!(call("a calculadora e o resultado", true, said), Heard::Ignore);
        assert_eq!(call("resultado é cinquenta e seis", false, said), Heard::Ignore);
        assert_eq!(
            call("agora multiplica por doze", true, said),
            command("agora multiplica por doze")
        );
        assert_eq!(call("Pare!", true, said), Heard::Stop);
        assert_eq!(call("Podi parar.", true, said), Heard::Stop);
    }
    #[test]
    fn wake_word_and_follow_up() {
        assert_eq!(
            wake("Atlas, que horas são?", false, false),
            Heard::Command("que horas são?".into())
        );
        assert_eq!(wake("Ei, Atlas.", false, false), Heard::Wake);
        assert_eq!(
            wake("vamos almoçar agora", false, false),
            Heard::Ignore
        );
        assert_eq!(
            wake("e amanhã de manhã?", true, false),
            Heard::Command("e amanhã de manhã?".into())
        );
        assert_eq!(
            wake("isso foi o Atlas falando", false, true),
            Heard::Command("falando".into())
        );
        assert_eq!(
            wake("o tempo hoje está bom", false, true),
            Heard::Ignore
        );
        assert_eq!(wake("Pare!", false, true), Heard::Stop);
    }
    #[test]
    fn voiceprints_average_to_unit_length() {
        let owner = average(&[vec![1.0, 0.0], vec![0.0, 1.0]]);
        assert!((alike(&owner, &owner) - 1.0).abs() < 1e-5);
        assert!((alike(&owner, &[1.0, 0.0]) - 0.7071).abs() < 1e-3);
    }
    #[test]
    fn speech_skips_markup() {
        assert_eq!(
            spoken("**Olá**\n```rs\nx\n```\n- item https://a.b"),
            "Olá. item."
        );
    }
}
