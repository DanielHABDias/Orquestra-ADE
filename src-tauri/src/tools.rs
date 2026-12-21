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
    matches!(name, "open_application" | "capture_screen")
}
pub fn allowed(profile: &AgentProfile, name: &str) -> bool {
    match name {
        "list_directory" | "read_file" => profile.permissions.files,
        "web_search" | "read_webpage" => profile.permissions.internet,
        "list_applications" | "open_application" => profile.permissions.applications,
        "delegate_agent" => profile.id == crate::profile::PRINCIPAL_ID,
        "capture_screen" => profile.permissions.screen,
        _ => false,
    }
}
pub fn definitions(profile: &AgentProfile) -> Vec<Value> {
    let definitions=vec![
        ("delegate_agent","Delega uma tarefa a um agente criado pelo usuário, pelo agentId exato.",json!({"type":"object","properties":{"agentId":{"type":"string"},"task":{"type":"string"}},"required":["agentId","task"],"additionalProperties":false})),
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

fn permitted_path(profile: &AgentProfile, input: &str) -> Result<PathBuf, String> {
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
fn apps() -> Vec<(String, String)> {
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
                || o[..2] == [169, 254])
        }
        std::net::IpAddr::V6(v) => {
            let o = v.octets();
            if let Some(v4) = v.to_ipv4_mapped() {
                return public_ip(std::net::IpAddr::V4(v4));
            }
            !(v.is_loopback()
                || v.is_unspecified()
                || v.is_multicast()
                || o[0] & 0xfe == 0xfc
                || (o[0] == 0xfe && o[1] & 0xc0 == 0x80))
        }
    }
}
async fn public_page(mut url: reqwest::Url) -> Result<String, String> {
    use futures_util::StreamExt;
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
        if !content_type.contains("text/") && !content_type.contains("json") {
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
pub async fn execute(
    profile: AgentProfile,
    name: String,
    args: Value,
    store: MemoryStore,
) -> Result<ToolOutput, String> {
    if !allowed(&profile, &name) {
        return Err("Esta ferramenta não está permitida para este agente.".into());
    }
    if name == "delegate_agent" {
        return crate::delegate::run(store, argument(&args, "agentId")?, argument(&args, "task")?)
            .await;
    }
    let data = store.data_directory();
    if name == "web_search" || name == "read_webpage" {
        let search = name == "web_search";
        let url = if search {
            let mut u = reqwest::Url::parse("https://html.duckduckgo.com/html/").unwrap();
            u.query_pairs_mut()
                .append_pair("q", &argument(&args, "query")?);
            u
        } else {
            reqwest::Url::parse(&argument(&args, "url")?).map_err(|_| "URL inválida.")?
        };
        let html = public_page(url.clone()).await?;
        let document = scraper::Html::parse_document(&html);
        let text = if search {
            let selector = scraper::Selector::parse("a.result__a").unwrap();
            document
                .select(&selector)
                .take(6)
                .map(|n| {
                    format!(
                        "{} — {}",
                        n.text().collect::<Vec<_>>().join(" "),
                        result_url(n.value().attr("href").unwrap_or(""))
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            let selector = scraper::Selector::parse("title,h1,h2,h3,p,li,article pre").unwrap();
            document
                .select(&selector)
                .flat_map(|n| n.text())
                .collect::<Vec<_>>()
                .join(" ")
        };
        if text.trim().is_empty() {
            return Err("O site não retornou texto legível ou bloqueou a pesquisa. Tente ler um link público diretamente.".into());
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
fn result_url(raw: &str) -> String {
    let absolute = if raw.starts_with("//") {
        format!("https:{raw}")
    } else {
        raw.to_owned()
    };
    if let Ok(url) = reqwest::Url::parse(&absolute) {
        if let Some((_, target)) = url.query_pairs().find(|(key, _)| key == "uddg") {
            return target.into_owned();
        }
    }
    absolute
}
#[cfg(test)]
mod tests {
    use super::*;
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
