use crate::{memory::MemoryStore, profile::AgentProfile};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tokio::sync::oneshot;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub call_id: String,
    pub name: String,
    pub args: Value,
    pub status: String,
    #[serde(default)]
    pub output: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screenshot: Option<String>,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolOutput {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screenshot: Option<String>,
}
struct Pending {
    run_id: String,
    sender: oneshot::Sender<bool>,
}
#[derive(Clone, Default)]
pub struct ToolService(Arc<Mutex<HashMap<String, Pending>>>);
impl ToolService {
    pub fn pending(&self, run: &str, id: &str) -> Result<oneshot::Receiver<bool>, String> {
        let (tx, rx) = oneshot::channel();
        self.0
            .lock()
            .map_err(|_| "Aprovações indisponíveis.")?
            .insert(
                id.into(),
                Pending {
                    run_id: run.into(),
                    sender: tx,
                },
            );
        Ok(rx)
    }
    pub fn answer(&self, id: &str, allow: bool) -> Result<(), String> {
        let pending = self
            .0
            .lock()
            .map_err(|_| "Aprovações indisponíveis.")?
            .remove(id)
            .ok_or("Esta solicitação já terminou.")?;
        let _ = pending.sender.send(allow);
        Ok(())
    }
    pub fn cleanup(&self, run: &str) {
        if let Ok(mut requests) = self.0.lock() {
            requests.retain(|_, p| p.run_id != run);
        }
    }
}
pub fn approval_required(name: &str) -> bool {
    crate::assistant::always_asks(name).is_some() || matches!(
        name,
        "save_answer"
            | "delegate_agent"
            | "delegate_codex"
            | "open_application"
            | "atlas_reader"
            | "capture_screen"
            | "web_search"
            | "read_webpage"
            | "create_agent"
    )
}
pub fn allowed(profile: &AgentProfile, name: &str) -> bool {
    if crate::assistant::handles(name) {
        return profile.id == crate::profile::PRINCIPAL_ID;
    }
    match name {
        "save_answer" | "list_directory" | "read_file" => profile.permissions.files,
        "atlas_reader" => {
            profile.id == crate::profile::PRINCIPAL_ID
                && profile.permissions.internet
                && profile.permissions.applications
        }
        "web_search" | "read_webpage" => profile.permissions.internet,
        "desktop_windows" | "list_applications" | "open_application" => {
            profile.permissions.applications
        }
        "delegate_codex" | "delegate_agent" | "create_agent" | "agent_activity" => {
            profile.id == crate::profile::PRINCIPAL_ID
        }
        "capture_screen" => profile.permissions.screen,
        _ => false,
    }
}
pub fn definitions(profile: &AgentProfile) -> Vec<Value> {
    let definitions=vec![
        ("create_agent","Cria um novo agente local após aprovação. Nunca altera agentes existentes.",json!({"type":"object","properties":{"name":{"type":"string"},"specialty":{"type":"string"},"instructions":{"type":"string"}},"required":["name","specialty","instructions"],"additionalProperties":false})),
        ("agent_activity","Lista agentes e os últimos turnos salvos, sem ler suas memórias privadas.",json!({"type":"object","properties":{},"additionalProperties":false})),
        ("list_directory","Lista os arquivos de uma pasta autorizada, sem executar nada.",json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false})),
        ("read_file","Lê um arquivo de texto em uma pasta autorizada.",json!({"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false})),
        ("web_search","Pesquisa na internet e retorna títulos e links de resultados.",json!({"type":"object","properties":{"query":{"type":"string"}},"required":["query"],"additionalProperties":false})),
        ("read_webpage","Lê o texto de uma página HTTPS pública.",json!({"type":"object","properties":{"url":{"type":"string"}},"required":["url"],"additionalProperties":false})),
        ("list_applications","Lista os aplicativos desktop instalados.",json!({"type":"object","properties":{},"additionalProperties":false})),
        ("open_application","Abre um aplicativo instalado pelo desktopId; exige confirmação do usuário.",json!({"type":"object","properties":{"desktopId":{"type":"string"}},"required":["desktopId"],"additionalProperties":false})),
        ("capture_screen","Captura a tela atual para o usuário; exige confirmação. O modelo de texto atual não interpreta imagens.",json!({"type":"object","properties":{},"additionalProperties":false})),
    ];
    definitions.into_iter().filter(|(name,_,_)|allowed(profile,name)).map(|(name,description,parameters)|json!({"type":"function","function":{"name":name,"description":description,"parameters":parameters}})).collect()
}
fn argument(args: &Value, key: &str) -> Result<String, String> {
    let s = args[key]
        .as_str()
        .ok_or_else(|| format!("Argumento obrigatório: {key}"))?;
    if s.trim().is_empty() || s.len() > 4096 {
        return Err("Argumento inválido.".into());
    }
    Ok(s.to_owned())
}
pub fn allowed_folders(profile: &AgentProfile) -> impl Iterator<Item = &str> {
    static STANDARD_FOLDERS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    let defaults = STANDARD_FOLDERS.get_or_init(|| {
        let Some(home) =
            std::env::var_os("HOME").and_then(|path| PathBuf::from(path).canonicalize().ok())
        else {
            return Vec::new();
        };
        [
            "DESKTOP",
            "DOCUMENTS",
            "DOWNLOAD",
            "MUSIC",
            "PICTURES",
            "VIDEOS",
        ]
        .into_iter()
        .filter_map(|kind| {
            let output = std::process::Command::new("/usr/bin/xdg-user-dir")
                .arg(kind)
                .output()
                .ok()?;
            if !output.status.success() {
                return None;
            }
            let path = Path::new(std::str::from_utf8(&output.stdout).ok()?.trim())
                .canonicalize()
                .ok()?;
            let relative = path.strip_prefix(&home).ok()?;
            if relative.as_os_str().is_empty()
                || relative
                    .components()
                    .any(|part| part.as_os_str().to_string_lossy().starts_with('.'))
            {
                return None;
            }
            path.into_os_string().into_string().ok()
        })
        .collect()
    });
    profile
        .permissions
        .folders
        .iter()
        .chain(defaults)
        .map(String::as_str)
}

pub(crate) fn permitted_path(profile: &AgentProfile, input: &str) -> Result<PathBuf, String> {
    let path = Path::new(input)
        .canonicalize()
        .map_err(|_| "Arquivo ou pasta não encontrado.".to_owned())?;
    let secret = path.components().any(|c| {
        let s = c.as_os_str().to_string_lossy().to_lowercase();
        [".ssh", ".gnupg", ".aws", ".azure", ".kube"].contains(&s.as_str())
            || s == ".config"
            || s == ".local"
            || s == ".cache"
            || s == ".env"
            || s.starts_with(".env.")
            || ["credentials", "secrets.json", "token.json", "login.keyring"].contains(&s.as_str())
    });
    if secret {
        return Err("Esta ferramenta não lê arquivos de credenciais.".into());
    }
    if !allowed_folders(profile).any(|r| {
        Path::new(r)
            .canonicalize()
            .map(|r| path.starts_with(r))
            .unwrap_or(false)
    }) {
        return Err("O caminho está fora das pastas permitidas para este agente.".into());
    }
    Ok(path)
}
pub(crate) fn apps() -> Vec<(String, String)> {
    let mut apps = HashMap::new();
    let mut roots = vec![PathBuf::from("/usr/share/applications")];
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join(".local/share/applications"));
    }
    for root in roots {
        if let Ok(entries) = std::fs::read_dir(root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) != Some("desktop") {
                    continue;
                }
                if let Ok(content) = std::fs::read_to_string(&path) {
                    if content
                        .lines()
                        .any(|l| l == "Hidden=true" || l == "NoDisplay=true")
                    {
                        continue;
                    }
                    let name = content.lines().find_map(|l| l.strip_prefix("Name="));
                    if let (Some(name), Some(id)) =
                        (name, path.file_name().and_then(|s| s.to_str()))
                    {
                        apps.insert(id.to_owned(), name.to_owned());
                    }
                }
            }
        }
    }
    let mut result: Vec<_> = apps.into_iter().collect();
    result.sort_by(|a, b| a.1.cmp(&b.1));
    result
}
fn public_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v) => {
            let o = v.octets();
            !(v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_broadcast()
                || v.is_multicast()
                || v.is_unspecified()
                || o[0] == 0
                || o[0] >= 224
                || (o[0] == 100 && (64..=127).contains(&o[1]))
                || o[..2] == [169, 254]
                || o[..2] == [198, 18]
                || o[..2] == [198, 19]
                || matches!(
                    &o[..3],
                    [192, 0, 0] | [192, 0, 2] | [192, 88, 99] | [198, 51, 100] | [203, 0, 113]
                ))
        }
        std::net::IpAddr::V6(v) => {
            let o = v.octets();
            if let Some(v4) = v.to_ipv4_mapped() {
                return public_ip(std::net::IpAddr::V4(v4));
            }
            o[0] & 0xe0 == 0x20
                && !(o[0] == 0x20 && o[1] == 2)
                && !(o[0] == 0x20 && o[1] == 1 && (o[2] < 2 || o[2..4] == [13, 184]))
                && o[..2] != [0x3f, 0xff]
                && !(v.is_loopback()
                    || v.is_unspecified()
                    || v.is_multicast()
                    || o[0] & 0xfe == 0xfc
                    || (o[0] == 0xfe && o[1] & 0xc0 == 0x80))
        }
    }
}
pub(crate) async fn public_page(url: reqwest::Url) -> Result<String, String> {
    fetch_page(url, true).await
}
pub(crate) async fn fetch_page(mut url: reqwest::Url, redirects: bool) -> Result<String, String> {
    use futures_util::StreamExt;
    #[cfg(debug_assertions)]
    if std::env::var_os("ORQUESTRA_DATA_DIR").is_some()
        && std::env::var("ORQUESTRA_TEST_OFFLINE").as_deref() == Ok("1")
    {
        return Err("Conexão indisponível no teste.".into());
    }
    for _ in 0..4 {
        if url.scheme() != "https"
            || !url.username().is_empty()
            || url.password().is_some()
            || url.port_or_known_default() != Some(443)
        {
            return Err("Use uma página HTTPS pública na porta padrão.".into());
        }
        let host = url.host_str().ok_or("Endereço inválido.")?.to_owned();
        let addrs: Vec<_> = tokio::net::lookup_host((host.as_str(), 443))
            .await
            .map_err(|_| "Não foi possível localizar o site.")?
            .collect();
        if addrs.is_empty() || addrs.iter().any(|a| !public_ip(a.ip())) {
            return Err("A leitura da web aceita somente sites públicos.".into());
        }
        let response = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(15))
            .resolve_to_addrs(&host, &addrs)
            .user_agent("OrquestraADE/0.1 (local assistant)")
            .build()
            .map_err(|_| "Cliente de internet indisponível.")?
            .get(url.clone())
            .send()
            .await
            .map_err(|_| "Não foi possível acessar a página.")?;
        if response.status().is_redirection() {
            if !redirects {
                return Err(
                    "O endereço redireciona. Confirme a URL final em um novo pedido.".into(),
                );
            }
            let location = response
                .headers()
                .get("location")
                .and_then(|h| h.to_str().ok())
                .ok_or("Redirecionamento inválido.")?;
            url = url
                .join(location)
                .map_err(|_| "Redirecionamento inválido.")?;
            continue;
        }
        let response = response
            .error_for_status()
            .map_err(|_| "O site recusou a leitura.")?;
        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|h| h.to_str().ok())
            .unwrap_or("");
        if !content_type.contains("text/")
            && !content_type.contains("json")
            && !content_type.contains("xml")
        {
            return Err("Esta ferramenta lê páginas de texto, não downloads.".into());
        }
        let mut body = Vec::new();
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|_| "A leitura da página foi interrompida.")?;
            if body.len() + chunk.len() > 512 * 1024 {
                return Err("A página é grande demais para esta leitura.".into());
            }
            body.extend_from_slice(&chunk);
        }
        return String::from_utf8(body).map_err(|_| "A página não está em UTF-8.".into());
    }
    Err("O site redirecionou muitas vezes.".into())
}
// NIM gets one logical target. No desktop ID, executable or parameters from the model.
fn system_apps() -> Vec<(String, String)> {
    use std::os::unix::fs::MetadataExt;
    let mut entries = Vec::new();
    let Ok(files) = std::fs::read_dir("/usr/share/applications") else {
        return entries;
    };
    for entry in files.flatten() {
        let Ok(id) = entry.file_name().into_string() else {
            continue;
        };
        if !id.ends_with(".desktop")
            || id.starts_with(['-', '.'])
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        {
            continue;
        }
        let Ok(m) = entry.metadata() else { continue };
        if !m.is_file()
            || m.mode() & 0o022 != 0
            || m.len() > 262144
            || m.uid() == rustix::process::geteuid().as_raw()
        {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        let section: Vec<_> = text
            .lines()
            .skip_while(|l| *l != "[Desktop Entry]")
            .skip(1)
            .take_while(|l| !l.starts_with('['))
            .collect();
        if !section.contains(&"Type=Application")
            || section
                .iter()
                .any(|l| matches!(*l, "Hidden=true" | "NoDisplay=true" | "Terminal=true"))
        {
            continue;
        }
        let Some(exec) = section.iter().find_map(|l| l.strip_prefix("Exec=")) else {
            continue;
        };
        let bin = exec
            .split_whitespace()
            .next()
            .unwrap_or("")
            .rsplit('/')
            .next()
            .unwrap_or("");
        if matches!(
            bin,
            "" | "sh"
                | "bash"
                | "zsh"
                | "env"
                | "pkexec"
                | "sudo"
                | "xterm"
                | "gnome-terminal"
                | "python3"
                | "python"
                | "perl"
                | "node"
        ) {
            continue;
        }
        if let Some(name) = section.iter().find_map(|l| l.strip_prefix("Name=")) {
            entries.push((id, name.to_string()))
        }
    }
    entries
}
pub fn requested_app(text: &str) -> Option<(String, String)> {
    let text = text.strip_suffix(", por favor").unwrap_or(text);
    let rest = [
        "abra ",
        "abre ",
        "abrir ",
        "inicie ",
        "pode abrir ",
        "você pode abrir ",
    ]
    .into_iter()
    .find_map(|p| text.strip_prefix(p))?;
    let target = rest
        .strip_prefix("o ")
        .or_else(|| rest.strip_prefix("a "))
        .unwrap_or(rest);
    let alias = match target {
        "caracteres" | "mapa de caracteres" => "org.gnome.characters",
        "arquivos" => "org.gnome.nautilus",
        "editor de texto" => "org.gnome.texteditor",
        "calculadora" => "org.gnome.calculator",
        _ => target,
    };
    let mut found = system_apps().into_iter().filter(|(id, name)| {
        id.trim_end_matches(".desktop").to_lowercase() == alias || name.to_lowercase() == target
    });
    let item = found.next()?;
    found.next().is_none().then_some(item)
}
pub(crate) async fn launch_system(profile: &AgentProfile, id: &str) -> Result<(), String> {
    if !allowed(profile, "open_application") || !system_apps().iter().any(|(key, _)| key == id) {
        return Err("Aplicativo indisponível ou não autorizado.".into());
    }
    let file = Path::new("/usr/share/applications").join(id);
    let mut cmd = tokio::process::Command::new("/usr/bin/gio");
    cmd.arg("launch")
        .arg(file)
        .env("PATH", "/usr/bin:/bin")
        .env_remove("NVIDIA_API_KEY")
        .env_remove("ORQUESTRA_OPENAI_API_KEY")
        .env_remove("ORQUESTRA_ANTHROPIC_API_KEY")
        .env_remove("OPENAI_API_KEY")
        .env_remove("ANTHROPIC_API_KEY")
        .env_remove("CODEX_API_KEY")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    let status = tokio::time::timeout(std::time::Duration::from_secs(8), cmd.status())
        .await
        .map_err(|_| "A abertura não foi confirmada a tempo. Verifique a janela.")?
        .map_err(|_| "Não consegui iniciar o lançador do Linux.")?;
    if !status.success() {
        return Err("O Linux recusou a abertura da Calculadora.".into());
    }
    Ok(())
}

pub async fn execute(
    profile: AgentProfile,
    name: String,
    args: Value,
    store: MemoryStore,
) -> Result<ToolOutput, String> {
    if !allowed(&profile, &name) {
        return Err("Esta ferramenta não está permitida para este agente.".into());
    }
    if crate::assistant::handles(&name) {
        return crate::assistant::execute(&profile, &name, &args, &store).await;
    }
    if name == "save_answer" {
        return crate::export::save(&store, &args).map(|text| ToolOutput {
            text,
            screenshot: None,
        });
    }
    if name == "atlas_reader" || name == "desktop_windows" {
        let text = if name == "atlas_reader" {
            crate::reader::execute(&args).await?
        } else {
            crate::desktop::windows(&args).await?
        };
        return Ok(ToolOutput {
            text,
            screenshot: None,
        });
    }
    if name == "create_agent" || name == "agent_activity" {
        return tauri::async_runtime::spawn_blocking(move || {
            if name == "agent_activity" {
                return crate::delegate::activity(store);
            }
            crate::delegate::create(
                store,
                &argument(&args, "name")?,
                &argument(&args, "specialty")?,
                &argument(&args, "instructions")?,
                &profile.model,
                false,
            )
        })
        .await
        .map_err(|_| "A operação da equipe foi interrompida.")?;
    }
    let data = store.data_directory();
    if name == "web_search" {
        return crate::search::search(&argument(&args, "query")?).await;
    }
    if name == "read_webpage" {
        let url = reqwest::Url::parse(&argument(&args, "url")?).map_err(|_| "URL inválida.")?;
        let html = public_page(url.clone()).await?;
        let document = scraper::Html::parse_document(&html);
        let selector = scraper::Selector::parse("title,h1,h2,h3,p,li,article pre").unwrap();
        let text = document
            .select(&selector)
            .flat_map(|node| node.text())
            .collect::<Vec<_>>()
            .join(" ");
        if text.trim().is_empty() {
            return Err("O site não retornou texto legível.".into());
        }
        return Ok(ToolOutput {
            text: format!(
                "Fonte: {url}\n{}",
                text.chars().take(12000).collect::<String>()
            ),
            screenshot: None,
        });
    }
    tauri::async_runtime::spawn_blocking(move || {
        let text=match name.as_str(){
            "list_directory"=>{let p=permitted_path(&profile,&argument(&args,"path")?)?;let mut rows=Vec::new();for entry in std::fs::read_dir(p).map_err(|_|"Não foi possível listar a pasta.")?.take(200){let e=entry.map_err(|_|"Não foi possível ler um item.")?;rows.push(format!("{} {}",if e.file_type().map(|t|t.is_dir()).unwrap_or(false){"pasta"}else{"arquivo"},e.file_name().to_string_lossy()));}rows.sort();rows.join("\n")},
            "read_file"=>{let p=permitted_path(&profile,&argument(&args,"path")?)?;let file=std::fs::File::open(p).map_err(|_|"Não foi possível abrir o arquivo.")?;use std::io::Read;let mut bytes=Vec::new();file.take(128*1024+1).read_to_end(&mut bytes).map_err(|_|"Não foi possível ler o arquivo.")?;if bytes.len()>128*1024{return Err("O arquivo excede o limite de 128 KB.".into());}String::from_utf8(bytes).map_err(|_|"Este arquivo não é texto UTF-8.".to_owned())?.chars().take(12000).collect()},
            "list_applications"=>apps().into_iter().take(150).map(|(id,name)|format!("{id} — {name}")).collect::<Vec<_>>().join("\n"),
            "open_application"=>{let id=argument(&args,"desktopId")?;if !apps().iter().any(|(i,_)|i==&id){return Err("Escolha um desktopId da lista de aplicativos instalados.".into());}let status=std::process::Command::new("gtk-launch").arg(&id).status().map_err(|_|"Não foi possível abrir o aplicativo.")?;if !status.success(){return Err("O Linux recusou a abertura do aplicativo.".into());}format!("Aplicativo aberto: {id}")},
            "capture_screen"=>{std::fs::create_dir_all(data.join("captures")).map_err(|_|"Pasta de capturas indisponível.")?;let script="import gi,base64;gi.require_version('Gdk','3.0');from gi.repository import Gdk,GdkPixbuf;r=Gdk.get_default_root_window();p=Gdk.pixbuf_get_from_window(r,0,0,r.get_width(),r.get_height());p=p.scale_simple(1024,int(p.get_height()*1024/p.get_width()),GdkPixbuf.InterpType.BILINEAR) if p.get_width()>1024 else p;ok,b=p.save_to_bufferv('png',[],[]);print(base64.b64encode(b).decode())";let out=std::process::Command::new("python3").args(["-c",script]).output().map_err(|_|"Captura indisponível neste Linux.")?;if !out.status.success()||out.stdout.len()>4_000_000{return Err("A captura exige uma sessão X11 e GTK Python neste Linux.".into());}let image=format!("data:image/png;base64,{}",String::from_utf8_lossy(&out.stdout).trim());return Ok(ToolOutput{text:"Tela capturada e exibida para você. O modelo de texto atual não interpreta essa imagem.".into(),screenshot:Some(image)});},
            _=>return Err("Ferramenta desconhecida.".into()),
        };
        Ok(ToolOutput{text,screenshot:None})
    }).await.map_err(|_|"A execução da ferramenta foi interrompida.".to_owned())?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reader_rejects_nonpublic_networks() {
        for ip in [
            "::1",
            "::ffff:127.0.0.1",
            "fe80::1",
            "fc00::1",
            "192.168.1.3",
            "169.254.169.254",
            "100.64.0.1",
            "127.0.0.1",
            "192.0.2.4",
            "2001:db8::1",
            "2002::1",
        ] {
            assert!(!public_ip(ip.parse().unwrap()), "{ip}");
        }
    }
    #[test]
    fn restricts_file_roots_and_credentials() {
        let mut p = AgentProfile::principal();
        p.permissions.files = true;
        p.permissions.folders = vec![env!("CARGO_MANIFEST_DIR").into()];
        assert!(permitted_path(&p, env!("CARGO_MANIFEST_DIR")).is_ok());
        assert!(permitted_path(&p, "/etc/passwd").is_err());
        assert!(allowed(&p, "open_application"));
        assert!(approval_required("open_application"));
        p.permissions.applications = false;
        assert!(!allowed(&p, "open_application"));
        assert!(!public_ip("127.0.0.1".parse().unwrap()));
        assert!(!public_ip("::ffff:127.0.0.1".parse().unwrap()));
    }
    #[tokio::test]
    async fn cancellation_removes_pending_approvals() {
        let gateway = ToolService::default();
        let receiver = gateway.pending("run", "action").unwrap();
        gateway.cleanup("run");
        assert!(receiver.await.is_err());
        assert!(gateway.answer("action", true).is_err());
    }
}
