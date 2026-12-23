use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
};

const MAX_FILE: usize = 4 * 1024 * 1024;
const MAX_AUDIO: u64 = 60 * 16_000 * 2;
static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

fn private_file() -> std::io::Result<File> {
    let serial = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("orquestra-{}-{serial}", std::process::id()));
    let file = OpenOptions::new()
        .create_new(true)
        .read(true)
        .write(true)
        .mode(0o600)
        .open(&path)?;
    fs::remove_file(path)?;
    Ok(file)
}

fn app_directory() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .unwrap_or_default()
        .join("orquestra-ade")
}

/// The optional natural voice of the answers.
pub(crate) fn natural_voice() -> Option<(PathBuf, PathBuf)> {
    #[cfg(debug_assertions)]
    if std::env::var_os("ORQUESTRA_PLAIN_VOICE").is_some() {
        return None;
    }
    let root = app_directory();
    let (python, model) = (
        root.join("speech-venv/bin/python"),
        root.join("voice/faber.onnx"),
    );
    (python.is_file() && model.is_file() && model.with_extension("onnx.json").is_file())
        .then_some((python, model))
}
/// The model that tells voices apart and the owner's voiceprint, which may not exist yet.
pub(crate) fn owner_voice() -> Option<(PathBuf, PathBuf)> {
    let root = app_directory();
    let model = root.join("voice/owner.onnx");
    let print = std::env::var_os("ORQUESTRA_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("voice"))
        .join("owner.json");
    model.is_file().then_some((model, print))
}

fn input(bytes: &[u8]) -> std::io::Result<File> {
    let mut file = private_file()?;
    file.write_all(bytes)?;
    file.seek(SeekFrom::Start(0))?;
    Ok(file)
}

fn process_text(mut command: Command, input: File, error: &str) -> Result<String, String> {
    let mut output = private_file().map_err(|_| error)?;
    let status = command
        .stdin(input)
        .stdout(output.try_clone().map_err(|_| error)?)
        .stderr(Stdio::null())
        .status()
        .map_err(|_| error)?;
    if !status.success() {
        return Err(error.into());
    }
    output.seek(SeekFrom::Start(0)).map_err(|_| error)?;
    let mut bytes = Vec::new();
    output
        .take(240_000)
        .read_to_end(&mut bytes)
        .map_err(|_| error)?;
    bounded_text(&String::from_utf8_lossy(&bytes))
}

fn bounded_text(text: &str) -> Result<String, String> {
    let result: String = text.trim().chars().take(60_000).collect();
    if result.is_empty() {
        return Err("Nenhum texto foi encontrado.".into());
    }
    Ok(result)
}

pub fn extract(name: String, bytes: Vec<u8>) -> Result<String, String> {
    if name.len() > 1024 || bytes.is_empty() || bytes.len() > MAX_FILE {
        return Err("Escolha um arquivo de até 4 MB.".into());
    }
    let extension = name
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let error = "Não foi possível ler o anexo no computador.";
    let mut command = Command::new("/usr/bin/timeout");
    command.args([
        "--kill-after=2s",
        "20s",
        "/usr/bin/prlimit",
        "--as=805306368",
        "--fsize=1048576",
        "--",
    ]);
    command.env("OMP_THREAD_LIMIT", "2");
    match extension.as_str() {
        "txt" | "md" | "csv" | "json" | "log" => {
            let text = std::str::from_utf8(&bytes)
                .map_err(|_| "O arquivo de texto precisa estar em UTF-8.")?;
            return bounded_text(text);
        }
        "pdf" if bytes.starts_with(b"%PDF-") => {
            command.args(["/usr/bin/pdftotext", "-f", "1", "-l", "5", "-", "-"]);
        }
        "png" if bytes.starts_with(b"\x89PNG\r\n\x1a\n") => configure_ocr(&mut command)?,
        "jpg" | "jpeg" if bytes.starts_with(b"\xff\xd8\xff") => configure_ocr(&mut command)?,
        _ => return Err("Use TXT, MD, CSV, JSON, LOG, PDF, PNG ou JPEG.".into()),
    }
    process_text(command, input(&bytes).map_err(|_| error)?, error)
}

fn configure_ocr(command: &mut Command) -> Result<(), String> {
    let root = app_directory().join("ocr");
    let private = root.join("usr/bin/tesseract");
    if private.is_file() {
        command.env("LD_LIBRARY_PATH", root.join("usr/lib/x86_64-linux-gnu"));
        command.env(
            "TESSDATA_PREFIX",
            root.join("usr/share/tesseract-ocr/5/tessdata"),
        );
        command.arg(private);
    } else if PathBuf::from("/usr/bin/tesseract").is_file() {
        command.arg("/usr/bin/tesseract");
    } else {
        return Err("Instale o OCR local Tesseract para extrair texto de fotos.".into());
    }
    command.args(["stdin", "stdout", "-l", "por+eng"]);
    Ok(())
}

#[derive(Default)]
pub struct Recorder(Mutex<Option<Capture>>);

struct Capture {
    process: Child,
    audio: File,
    worker: Option<Child>,
}

impl Drop for Capture {
    fn drop(&mut self) {
        if let Some(mut worker) = self.worker.take() {
            drop(worker.stdin.take());
            std::thread::spawn(move || {
                let _ = worker.wait();
            });
        }
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

pub(crate) fn speech_paths() -> Result<(PathBuf, PathBuf), String> {
    let root = app_directory();
    let python = root.join("speech-venv/bin/python");
    let fast = root.join("speech-fast");
    let model = if fast.join("model.bin").is_file() {
        fast
    } else {
        root.join("speech-model")
    };
    if python.is_file() && model.join("model.bin").is_file() {
        Ok((python, model))
    } else {
        Err("O transcritor Whisper local ainda precisa ser instalado neste computador.".into())
    }
}

impl Recorder {
    pub fn start(&self) -> Result<(), String> {
        let (python, model) = speech_paths()?;
        let mut active = self.0.lock().map_err(|_| "Gravação indisponível.")?;
        if active.is_some() {
            return Err("Já há uma gravação em andamento.".into());
        }
        let error = "Não foi possível abrir o microfone. Verifique a entrada de áudio do Linux.";
        let audio = private_file().map_err(|_| error)?;
        let process = Command::new("/usr/bin/ffmpeg")
            .args([
                "-nostdin",
                "-loglevel",
                "error",
                "-f",
                "pulse",
                "-i",
                "default",
                "-t",
                "60",
                "-ac",
                "1",
                "-ar",
                "16000",
                "-f",
                "s16le",
                "pipe:1",
            ])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(audio.try_clone().map_err(|_| error)?)
            .spawn()
            .map_err(|_| error)?;
        let mut capture = Capture {
            process,
            audio,
            worker: None,
        };
        capture.worker = Some(
            Command::new("/usr/bin/timeout")
                .args(["--kill-after=2s", "180s"])
                .arg(python)
                .args(["-I", "-c", include_str!("speech.py")])
                .arg(model)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|_| "Falha ao iniciar o Whisper.")?,
        );
        *active = Some(capture);
        Ok(())
    }

    pub fn cancel(&self) {
        if let Ok(mut active) = self.0.lock() {
            active.take();
        }
    }

    pub fn level(&self) -> u8 {
        use std::os::unix::fs::FileExt;
        let Ok(active) = self.0.lock() else { return 0 };
        let Some(c) = active.as_ref() else { return 0 };
        let mut buf = [0u8; 3200];
        let end = c.audio.metadata().map(|m| m.len()).unwrap_or(0);
        let n = c
            .audio
            .read_at(&mut buf, end.saturating_sub(3200))
            .unwrap_or(0);
        let peak = buf[..n]
            .chunks_exact(2)
            .map(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs())
            .max()
            .unwrap_or(0);
        ((peak as f32 / 16000.).sqrt() * 100.).min(100.) as u8
    }
    pub fn finish(&self) -> Result<(File, Child), String> {
        let mut capture = self
            .0
            .lock()
            .map_err(|_| "Gravação indisponível.")?
            .take()
            .ok_or("Não há uma gravação em andamento.")?;
        let _ = capture.process.kill();
        let _ = capture.process.wait();
        let size = capture
            .audio
            .metadata()
            .map_err(|_| "Gravação indisponível.")?
            .len();
        if !(8000..=MAX_AUDIO).contains(&size) {
            return Err(
                "Não houve áudio suficiente. Confira o microfone e grave novamente.".into(),
            );
        }
        capture
            .audio
            .seek(SeekFrom::Start(0))
            .map_err(|_| "Gravação indisponível.")?;
        let file = capture
            .audio
            .try_clone()
            .map_err(|_| "Gravação indisponível.")?;
        Ok((
            file,
            capture.worker.take().ok_or("Transcritor indisponível.")?,
        ))
    }
}

pub fn transcribe((mut audio, mut worker): (File, Child)) -> Result<String, String> {
    let error = "O Whisper local não conseguiu transcrever a gravação.";
    let sent = std::io::copy(&mut audio, &mut worker.stdin.take().ok_or(error)?);
    let output = worker.wait_with_output().map_err(|_| error)?;
    if sent.is_err() || !output.status.success() {
        return Err(error.into());
    }
    bounded_text(&String::from_utf8_lossy(&output.stdout))
}
