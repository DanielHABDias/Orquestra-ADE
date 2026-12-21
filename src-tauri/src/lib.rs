mod delegate;
mod embedding;
mod local;
mod media;
mod memory;
mod profile;
mod runtime;
mod tools;

use memory::{MemoryNote, MemoryStore, SavedMessage};
use profile::AgentProfile;
use runtime::{RunEvent, RunManager, RunRequest};
use tauri::{ipc::Channel, Manager, State};
use tools::{ToolOutput, ToolService};

async fn memory_call<T: Send + 'static>(
    store: MemoryStore,
    action: impl FnOnce(MemoryStore) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || action(store))
        .await
        .map_err(|_| "A tarefa de memória foi interrompida.".to_owned())?
}
fn index_in_background(store: MemoryStore) {
    tauri::async_runtime::spawn(async move {
        let _ = embedding::index(store).await;
    });
}
#[tauri::command]
async fn start_run(
    request: RunRequest,
    on_event: Channel<RunEvent>,
    manager: State<'_, RunManager>,
    memory: State<'_, MemoryStore>,
    gateway: State<'_, ToolService>,
) -> Result<(), String> {
    if request.session_id != format!("thread-{}", request.agent_id) {
        return Err("A conversa não pertence a este agente.".into());
    }
    let store = memory.scoped(&request.agent_id)?;
    let profile = store.profile(&request.agent_id)?;
    if !["mock", "local"].contains(&request.engine.as_str()) {
        return Err("Selecione execução local ou demonstração.".into());
    }
    if request.engine == "local" && profile.connection != "local" {
        return Err(format!("A conexão {} ainda não está integrada. A configuração foi salva; nenhum outro modelo será usado no lugar.",profile.connection));
    }
    if let Some(attachment) = &request.attachment {
        if request.engine != "local" || attachment.chars().count() > 5000 {
            return Err(
                "Anexos de até 5.000 caracteres de texto são processados no modo local.".into(),
            );
        }
    }
    let prompt = request.prompt.clone();
    let session = request.session_id.clone();
    let (mut notes, history) = memory_call(store.clone(), move |s| {
        Ok((s.context(&prompt, &session)?, s.thread()?))
    })
    .await?;
    if request.engine == "local" {
        if let Ok(semantic) = embedding::recall(store.clone(), request.prompt.clone()).await {
            for note in semantic {
                if !notes.contains(&note) {
                    notes.push(note);
                }
            }
        }
    }
    notes.truncate(7);
    let cancellation = manager.register(&request)?;
    let manager = manager.inner().clone();
    let gateway = gateway.inner().clone();
    tauri::async_runtime::spawn(async move {
        if request.engine == "local" {
            local::produce(
                request,
                cancellation,
                manager,
                notes,
                history,
                profile,
                store,
                gateway,
                |event| on_event.send(event).map_err(|_| ()),
            )
            .await;
        } else {
            runtime::produce(request, cancellation, manager, |event| {
                on_event.send(event).map_err(|_| ())
            })
            .await;
        }
    });
    Ok(())
}
#[tauri::command]
async fn cancel_run(run_id: String, manager: State<'_, RunManager>) -> Result<(), String> {
    manager.cancel(&run_id)
}
#[tauri::command]
async fn list_profiles(store: State<'_, MemoryStore>) -> Result<Vec<AgentProfile>, String> {
    memory_call(store.inner().clone(), |s| s.profiles()).await
}
#[tauri::command]
async fn save_profile(profile: AgentProfile, store: State<'_, MemoryStore>) -> Result<(), String> {
    memory_call(store.inner().clone(), move |s| s.save_profile(&profile)).await
}
#[tauri::command]
async fn load_thread(
    agent_id: String,
    store: State<'_, MemoryStore>,
) -> Result<Vec<SavedMessage>, String> {
    memory_call(store.inner().clone(), move |s| {
        s.scoped(&agent_id)?.thread()
    })
    .await
}
#[tauri::command]
async fn append_turn(
    agent_id: String,
    messages: Vec<SavedMessage>,
    store: State<'_, MemoryStore>,
) -> Result<(), String> {
    let scoped = store.scoped(&agent_id)?;
    memory_call(scoped.clone(), move |s| s.append_turn(&messages)).await?;
    index_in_background(scoped);
    Ok(())
}
#[tauri::command]
async fn list_memories(
    agent_id: String,
    store: State<'_, MemoryStore>,
) -> Result<Vec<MemoryNote>, String> {
    memory_call(store.inner().clone(), move |s| {
        s.scoped(&agent_id)?.list_notes()
    })
    .await
}
#[tauri::command]
async fn add_memory(
    agent_id: String,
    id: String,
    content: String,
    store: State<'_, MemoryStore>,
) -> Result<(), String> {
    let scoped = store.scoped(&agent_id)?;
    memory_call(scoped.clone(), move |s| s.add_note(&id, &content)).await?;
    index_in_background(scoped);
    Ok(())
}
#[tauri::command]
async fn delete_memory(
    agent_id: String,
    id: String,
    store: State<'_, MemoryStore>,
) -> Result<(), String> {
    memory_call(store.inner().clone(), move |s| {
        s.scoped(&agent_id)?.delete_note(&id)
    })
    .await
}
#[tauri::command]
async fn local_status() -> local::LocalStatus {
    local::status().await
}
#[tauri::command]
async fn embedding_status(
    agent_id: String,
    store: State<'_, MemoryStore>,
) -> Result<embedding::EmbeddingStatus, String> {
    Ok(embedding::status(store.scoped(&agent_id)?).await)
}
#[tauri::command]
async fn index_memory(agent_id: String, store: State<'_, MemoryStore>) -> Result<usize, String> {
    embedding::index(store.scoped(&agent_id)?).await
}
#[tauri::command]
async fn answer_tool(
    call_id: String,
    allow: bool,
    gateway: State<'_, ToolService>,
) -> Result<(), String> {
    gateway.answer(&call_id, allow)
}
#[tauri::command]
async fn run_tool(
    agent_id: String,
    name: String,
    args: serde_json::Value,
    store: State<'_, MemoryStore>,
) -> Result<ToolOutput, String> {
    let scoped = store.scoped(&agent_id)?;
    let profile = scoped.profile(&agent_id)?;
    tools::execute(profile, name, args, scoped).await
}

#[tauri::command]
async fn extract_attachment(name: String, bytes: Vec<u8>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || media::extract(name, bytes))
        .await
        .map_err(|_| "Leitura interrompida.")?
}

#[tauri::command]
fn start_recording(recorder: State<'_, media::Recorder>) -> Result<(), String> {
    recorder.start()
}

#[tauri::command]
fn cancel_recording(recorder: State<'_, media::Recorder>) {
    recorder.cancel();
}

#[tauri::command]
async fn transcribe_recording(recorder: State<'_, media::Recorder>) -> Result<String, String> {
    let audio = recorder.finish()?;
    tauri::async_runtime::spawn_blocking(move || media::transcribe(audio))
        .await
        .map_err(|_| "Transcrição interrompida.")?
}

pub fn run() {
    tauri::Builder::default()
        .manage(RunManager::default())
        .manage(ToolService::default())
        .manage(media::Recorder::default())
        .setup(|app| {
            let directory = std::env::var_os("ORQUESTRA_DATA_DIR")
                .map(std::path::PathBuf::from)
                .unwrap_or(app.path().app_local_data_dir()?);
            let memory = MemoryStore::open(directory.join("experience.sqlite3"))
                .map_err(std::io::Error::other)?;
            app.manage(memory);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            start_run,
            cancel_run,
            list_profiles,
            save_profile,
            load_thread,
            append_turn,
            list_memories,
            add_memory,
            delete_memory,
            local_status,
            embedding_status,
            index_memory,
            answer_tool,
            run_tool,
            extract_attachment,
            start_recording,
            cancel_recording,
            transcribe_recording
        ])
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                window.state::<RunManager>().cancel_all();
                window.state::<media::Recorder>().cancel();
            }
        })
        .run(tauri::generate_context!())
        .expect("Não foi possível iniciar o Orquestra ADE");
}
