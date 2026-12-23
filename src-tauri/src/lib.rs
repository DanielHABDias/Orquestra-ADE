mod agent_loop;
mod assistant;
mod claude_code;
mod codex;
mod delegate;
mod desktop;
mod embedding;
mod export;
mod folder;
mod guard;
mod http;
mod local;
mod mcp;
mod media;
mod memory;
mod nim;
mod pilot;
mod profile;
mod reader;
mod remote;
mod runtime;
mod search;
mod skills;
mod summon;
mod team;
mod tools;
mod voice;
mod workflow;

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
/// Providers read the attachment inside the message. What does not fit is said, never cut in silence.
fn with_attachment(request: &mut RunRequest, room: usize) {
    let Some(text) = &request.attachment else {
        return;
    };
    let total = text.chars().count();
    let part: String = text.chars().take(room).collect();
    request
        .prompt
        .push_str(&format!("\n\nConteúdo do anexo:\n{part}"));
    if total > room {
        request.prompt.push_str(&format!("\n[O anexo tem {total} caracteres e só os primeiros {room} estão aqui. Avise o usuário.]"));
    }
}

#[tauri::command]
async fn start_run(
    mut request: RunRequest,
    on_event: Channel<RunEvent>,
    manager: State<'_, RunManager>,
    memory: State<'_, MemoryStore>,
    gateway: State<'_, ToolService>,
) -> Result<(), String> {
    if request.session_id != format!("thread-{}", request.agent_id) {
        return Err("A conversa não pertence a este agente.".into());
    }
    let store = memory.scoped(&request.agent_id)?;
    let mut profile = store.profile(&request.agent_id)?;
    if profile.draft {
        return Err("Revise e salve o rascunho antes de usar este agente.".into());
    }
    if !["mock", "local"].contains(&request.engine.as_str()) {
        return Err("Selecione execução local ou demonstração.".into());
    }
    if request.image.as_ref().is_some_and(|i| {
        i.len() > 3_000_000 || !i.starts_with("data:image/jpeg;base64,")
    }) || request
        .attachment
        .as_ref()
        .is_some_and(|a| a.chars().count() > 60_000)
    {
        return Err("Anexo grande demais.".into());
    }
    let travels = request.engine == "local" && remote::configured(&profile);
    let assisted = (profile.connection == "nim" && assistant::enabled(&store))
        || claude_code::assists(&store, &profile);
    let group = if profile.id == profile::PRINCIPAL_ID
        && request.engine == "local"
        && (request.attachment.is_none() || travels)
    {
        team::group(&request.prompt, &store.profiles()?)
    } else {
        None
    };
    // Keep explicit desktop and search actions local even after a chat model switch.
    if profile.id == profile::PRINCIPAL_ID
        && remote::configured(&profile)
        && (assisted
            || !(profile.connection == "nim"
                && nim::Operation::requested(&request.prompt).is_some()))
        && request.attachment.is_none()
        && ((!assisted && search::requested_query(&request.prompt).is_some())
            || desktop::direct(&request.prompt, &store.profiles()?, assisted)?
                // With the vision model available, it looks at the screen itself.
                .is_some_and(|(tool, _)| !(assisted && tool == "read_screen"))
            || request
                .prompt
                .trim()
                .to_lowercase()
                .starts_with("salve a resposta do "))
    {
        if profile.connection == "nim"
            && !assisted
            && desktop::direct(&request.prompt, &store.profiles()?, assisted)?
                .is_some_and(|(tool, _)| tool == "open_application")
        {
            return Err("Escolha pelo nome exato um aplicativo instalado pelo sistema.".into());
        }
        profile.connection = "local".into();
        profile.model = "orquestra-local".into();
    }
    if group.is_some()
        || (request.engine == "local"
            && (request.attachment.is_none() || travels)
            && request.image.is_none()
            && (profile.connection == "local" || remote::configured(&profile))
            && team::leads(&store, &profile))
    {
        let cancellation = manager.register(&request)?;
        with_attachment(&mut request, 6_000);
        let manager = manager.inner().clone();
        let gateway = gateway.inner().clone();
        tauri::async_runtime::spawn(team::produce(
            request,
            cancellation,
            manager,
            profile,
            gateway,
            store,
            group,
            move |event| on_event.send(event).map_err(|_| ()),
        ));
        return Ok(());
    }
    if request.engine == "local" && remote::configured(&profile) {
        let cancellation = manager.register(&request)?;
        with_attachment(&mut request, 40_000);
        let manager = manager.inner().clone();
        let remote_gateway = gateway.inner().clone();
        tauri::async_runtime::spawn(async move {
            local::produce_remote(
                request,
                cancellation,
                manager,
                profile,
                remote_gateway,
                store,
                |event| on_event.send(event).map_err(|_| ()),
            )
            .await;
        });
        return Ok(());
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
        Ok((s.context(&prompt, &session)?, s.recent(20, 0)?))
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
async fn delete_profile(id: String, store: State<'_, MemoryStore>) -> Result<(), String> {
    memory_call(store.inner().clone(), move |s| s.delete_profile(&id)).await
}
#[tauri::command]
fn agent_file(id: String, store: State<'_, MemoryStore>) -> Result<String, String> {
    store.profile(&id)?;
    Ok(store.agent_file(&id).to_string_lossy().into_owned())
}
#[tauri::command]
async fn load_thread(
    agent_id: String,
    limit: Option<usize>,
    skip: Option<usize>,
    store: State<'_, MemoryStore>,
) -> Result<Vec<SavedMessage>, String> {
    memory_call(store.inner().clone(), move |s| {
        let scoped = s.scoped(&agent_id)?;
        match limit {
            Some(limit) => scoped.recent(limit.min(10_000), skip.unwrap_or(0)),
            None => scoped.thread(),
        }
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
async fn search_messages(
    query: String,
    store: State<'_, MemoryStore>,
) -> Result<Vec<memory::Found>, String> {
    memory_call(store.inner().clone(), move |s| s.search_messages(&query)).await
}
#[tauri::command]
fn load_queue(
    agent_id: String,
    store: State<'_, MemoryStore>,
) -> Result<Vec<memory::Waiting>, String> {
    Ok(store.scoped(&agent_id)?.queue())
}
#[tauri::command]
fn save_queue(
    agent_id: String,
    items: Vec<memory::Waiting>,
    store: State<'_, MemoryStore>,
) -> Result<(), String> {
    store.scoped(&agent_id)?.set_queue(&items)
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
    if matches!(
        name.as_str(),
        "save_answer"
            | "desktop_windows"
            | "atlas_reader"
            | "delegate_codex"
            | "create_agent"
            | "agent_activity"
            | "delegate_agent"
    ) {
        return Err("Use a conversa do Atlas para trabalhar com a equipe.".into());
    }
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
fn recording_level(recorder: State<'_, media::Recorder>) -> u8 {
    recorder.level()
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

pub fn create_local_agent_from_stdin() -> Result<String, String> {
    use std::{io::Read, path::PathBuf};

    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Draft {
        name: String,
        specialty: String,
        instructions: String,
    }
    let mut input = Vec::new();
    std::io::stdin()
        .take(24_001)
        .read_to_end(&mut input)
        .map_err(|_| "Não foi possível ler o perfil.")?;
    if input.len() > 24_000 {
        return Err("Perfil grande demais.".into());
    }
    let draft: Draft = serde_json::from_slice(&input).map_err(|_| "Perfil inválido.")?;
    if draft.instructions.trim().is_empty() || draft.instructions.chars().count() > 4000 {
        return Err("Informe instruções de até 4.000 caracteres.".into());
    }
    let directory = if let Some(path) = std::env::var_os("ORQUESTRA_DATA_DIR") {
        PathBuf::from(path)
    } else {
        let data_home = std::env::var_os("XDG_DATA_HOME")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
            })
            .ok_or("Pasta de dados indisponível.")?;
        data_home.join("com.orquestra.ade")
    };
    let store = MemoryStore::open(directory.join("experience.sqlite3"))?;
    let atlas = store.profile(profile::PRINCIPAL_ID)?;
    let model = if atlas.connection == "local" {
        atlas.model
    } else {
        "orquestra-local".into()
    };
    Ok(delegate::create(
        store,
        &draft.name,
        &draft.specialty,
        &draft.instructions,
        &model,
        true,
    )?
    .text)
}

pub fn run() {
    tauri::Builder::default()
        .manage(RunManager::default())
        .manage(ToolService::default())
        .manage(media::Recorder::default())
        .manage(voice::Voice::default())
        .manage(summon::Summon::default())
        .setup(|app| {
            let directory = std::env::var_os("ORQUESTRA_DATA_DIR")
                .map(std::path::PathBuf::from)
                .unwrap_or(app.path().app_local_data_dir()?);
            let memory = MemoryStore::open(directory.join("experience.sqlite3"))
                .map_err(std::io::Error::other)?;
            assistant::start_clock(app.handle().clone(), memory.clone());
            app.state::<summon::Summon>().follow(app.handle(), &memory);
            app.manage(memory);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            workflow::workflow_step,
            workflow::workflow_load,
            workflow::workflow_save,
            start_run,
            cancel_run,
            list_profiles,
            save_profile,
            delete_profile,
            agent_file,
            assistant::get_settings,
            assistant::set_setting,
            assistant::list_routines,
            assistant::save_routine,
            assistant::delete_routine,
            assistant::pending_reminders,
            assistant::dismiss_reminder,
            skills::list_skills,
            skills::import_skill,
            skills::delete_skill,
            skills::discover_skills,
            team::draft_agent,
            voice::speak,
            voice::stop_speaking,
            voice::start_call,
            voice::end_call,
            voice::mute_call,
            voice::show_main,
            voice::owner_voice,
            voice::learn_voice,
            voice::forget_voice,
            load_thread,
            search_messages,
            load_queue,
            save_queue,
            export::export_conversation,
            assistant::notify,
            append_turn,
            list_memories,
            add_memory,
            delete_memory,
            local_status,
            remote::claude_models,
            claude_code::claude_code_status,
            claude_code::claude_code_login,
            profile::local_skills,
            codex::codex_status,
            folder::atlas_folder,
            nim::nim_reveal_key,
            nim::nim_available,
            nim::nim_vault_present,
            nim::nim_save_key,
            nim::nim_remove_key,
            embedding_status,
            index_memory,
            answer_tool,
            run_tool,
            extract_attachment,
            recording_level,
            start_recording,
            cancel_recording,
            transcribe_recording
        ])
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            if let tauri::WindowEvent::Focused(front) = event {
                voice::show_pill(window.app_handle(), !front);
            }
            if matches!(event, tauri::WindowEvent::Destroyed) {
                window.state::<RunManager>().cancel_all();
                window.state::<media::Recorder>().cancel();
                window.state::<voice::Voice>().stop();
                window.state::<summon::Summon>().stop();
                if let Some(pill) = window.app_handle().get_webview_window("call") {
                    let _ = pill.destroy();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("Não foi possível iniciar o Orquestra ADE");
}
