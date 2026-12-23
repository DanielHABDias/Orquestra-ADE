// Atalho global para chamar o Atlas de qualquer programa. No X11, um processo próprio segura
// só essa combinação de teclas, sem ler as outras.
use crate::memory::MemoryStore;
use serde_json::json;
use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::Mutex,
};
use tauri::Emitter;

#[derive(Default)]
pub struct Summon(Mutex<Option<Child>>);

pub fn wanted(store: &MemoryStore) -> bool {
    store.setting("hotkey").as_deref() != Some("0")
}
impl Summon {
    /// Starts or stops the shortcut to match the setting.
    pub fn follow(&self, app: &tauri::AppHandle, store: &MemoryStore) {
        self.stop();
        if !wanted(store) || std::env::var("XDG_SESSION_TYPE").as_deref() != Ok("x11") {
            return;
        }
        let child = Command::new("/usr/bin/python3")
            .args(["-I", "-c", include_str!("hotkey.py")])
            .env_remove("NVIDIA_API_KEY")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut child) = child else { return };
        let Some(output) = child.stdout.take() else {
            return;
        };
        if let Ok(mut held) = self.0.lock() {
            *held = Some(child);
        }
        let app = app.clone();
        std::thread::spawn(move || {
            for _ in BufReader::new(output).lines().map_while(Result::ok) {
                crate::voice::show_main(app.clone());
                let _ = app.emit("assistant", json!({"kind":"summon"}));
            }
        });
    }
    pub fn stop(&self) {
        if let Some(mut child) = self.0.lock().ok().and_then(|mut held| held.take()) {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
