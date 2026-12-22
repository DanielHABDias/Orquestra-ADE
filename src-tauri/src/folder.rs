//! Atlas-only, one explicit directory. No paths supplied by the provider.
use crate::memory::MemoryStore;
use rusqlite::{params, OptionalExtension};
use rustix::fs::{openat, openat2, renameat_with, Mode, OFlags, RenameFlags, ResolveFlags, CWD};
use std::{
    fs::File,
    io::Read,
    os::unix::{fs::MetadataExt, io::AsRawFd},
    path::Path,
};
const DENY: &str =
    "Escolha uma pasta válida em Configurações → Pasta do Atlas. Acesso indisponível ou revogado.";
const BAD:&str="Use um nome simples de documento .txt, .md ou .csv na pasta autorizada, sem caminhos ou dados de acesso.";
const IO: &str = "Documento indisponível, protegido ou destino já existente.";
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    List,
    Find,
    Read,
    Create,
    Rename,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::List => "list_directory",
            Self::Find => "find_file",
            Self::Read => "read_file",
            Self::Create => "create_file",
            Self::Rename => "rename_file",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::List => "Listar documentos",
            Self::Find => "Localizar documento",
            Self::Read => "Ler documento",
            Self::Create => "Criar documento vazio",
            Self::Rename => "Renomear documento",
        }
    }
}
fn safe(s: &str) -> bool {
    let lower = s.to_lowercase();
    !s.is_empty()
        && s.len() <= 160
        && !s.starts_with('.')
        && !s.contains("..")
        && s.trim() == s
        && s.chars()
            .all(|c| c.is_alphanumeric() || " ._-()".contains(c))
        && ![
            "credential",
            "credencia",
            "password",
            "senha",
            "secret",
            "token",
            "chave",
            "key",
            "privad",
            "login",
            "id_rsa",
            "id_ed25519",
        ]
        .iter()
        .any(|k| lower.contains(k))
}
fn document(s: &str) -> bool {
    safe(s) && matches!(s.rsplit_once('.'), Some((_, "txt" | "md" | "csv")))
}
fn root(path: &str) -> Result<File, String> {
    let home = std::env::var_os("HOME").ok_or(DENY)?;
    let p = Path::new(path);
    if !(p.starts_with(&home) || p.starts_with("/tmp"))
        || p == Path::new(&home)
        || p == Path::new("/tmp")
        || !p.is_absolute()
        || path.trim_start_matches('/').split('/').any(|s| !safe(s))
    {
        return Err(DENY.into());
    }
    let f: File = openat2(
        CWD,
        p,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_MAGICLINKS,
    )
    .map_err(|_| DENY)?
    .into();
    let m = f.metadata().map_err(|_| DENY)?;
    if m.uid() != rustix::process::geteuid().as_raw() || m.mode() & 0o022 != 0 {
        return Err("Escolha uma pasta própria sem escrita para grupo ou terceiros.".into());
    }
    Ok(f)
}
fn db(store: &MemoryStore) -> Result<rusqlite::Connection, String> {
    let db = store.connect()?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS atlas_folder(id INTEGER PRIMARY KEY CHECK(id=1), path TEXT NOT NULL,device INTEGER NOT NULL,inode INTEGER NOT NULL,grant_id TEXT NOT NULL)").map_err(|_|DENY)?;
    Ok(db)
}
fn configure(store: &MemoryStore, value: Option<String>) -> Result<String, String> {
    let db = db(store)?;
    if let Some(path) = value {
        if path.is_empty() {
            db.execute("DELETE FROM atlas_folder", [])
                .map_err(|_| DENY)?;
        } else {
            let m = root(&path)?.metadata().map_err(|_| DENY)?;
            db.execute(
                "INSERT OR REPLACE INTO atlas_folder VALUES(1,?1,?2,?3,?4)",
                params![
                    path,
                    m.dev() as i64,
                    m.ino() as i64,
                    uuid::Uuid::new_v4().to_string()
                ],
            )
            .map_err(|_| DENY)?;
        }
    }
    Ok(db
        .query_row("SELECT path FROM atlas_folder", [], |r| r.get(0))
        .optional()
        .map_err(|_| DENY)?
        .unwrap_or_default())
}
#[tauri::command]
pub fn atlas_folder(
    webview: tauri::WebviewWindow,
    store: tauri::State<'_, MemoryStore>,
    value: Option<String>,
) -> Result<String, String> {
    if webview.label() != "main"
        || !webview.url().is_ok_and(|u| {
            matches!(
                (u.scheme(), u.host_str()),
                ("tauri", Some("localhost")) | ("http" | "https", Some("tauri.localhost"))
            ) && u.port().is_none()
                && matches!(u.path(), "/" | "/index.html")
        })
    {
        return Err(DENY.into());
    }
    configure(&store, value)
}
pub struct Job {
    kind: Kind,
    source: String,
    target: String,
    grant: String,
    pub preview: String,
}
fn parse(prompt: &str) -> Option<(Kind, &str)> {
    let s = prompt.trim().trim_end_matches(['.', '!', '?']);
    let s = s
        .strip_prefix("Atlas, ")
        .or_else(|| s.strip_prefix("atlas, "))
        .unwrap_or(s);
    let s = s
        .strip_prefix("Por favor, ")
        .or_else(|| s.strip_prefix("por favor, "))
        .unwrap_or(s);
    let s = s.strip_suffix(", por favor").unwrap_or(s);
    let low = s.to_lowercase();
    if matches!(
        low.as_str(),
        "liste a pasta"
            | "liste a pasta autorizada"
            | "liste os arquivos"
            | "liste os arquivos da pasta autorizada"
            | "mostre os arquivos da pasta"
    ) {
        return Some((Kind::List, ""));
    }
    for (prefix, k) in [
        ("localize ", Kind::Find),
        ("encontre ", Kind::Find),
        ("leia ", Kind::Read),
        ("crie ", Kind::Create),
        ("renomeie ", Kind::Rename),
    ] {
        if low.starts_with(prefix) {
            let arg = s.get(prefix.len()..)?;
            let arg = arg
                .strip_prefix("o arquivo ")
                .or_else(|| arg.strip_prefix("um arquivo "))
                .or_else(|| arg.strip_prefix("arquivo "))
                .unwrap_or(arg);
            if arg.starts_with("https://") || arg.starts_with("http://") {
                return None;
            }
            if arg.contains('.') || k == Kind::Rename || (k == Kind::Find && safe(arg)) {
                return Some((k, arg));
            }
        }
    }
    None
}
pub fn intent(prompt: &str) -> Option<Kind> {
    parse(prompt).map(|x| x.0)
}
impl Job {
    pub fn prepare(store: &MemoryStore, prompt: &str) -> Result<Self, String> {
        let (kind, arg) = parse(prompt).ok_or(BAD)?;
        let (a, b) = if kind == Kind::Rename {
            arg.split_once(" para ").ok_or(BAD)?
        } else {
            (arg, "")
        };
        if !match kind {
            Kind::List => true,
            Kind::Find => safe(a),
            Kind::Rename => document(a) && document(b) && a != b,
            _ => document(a),
        } {
            return Err(BAD.into());
        }
        let (path, grant): (String, String) = db(store)?
            .query_row("SELECT path,grant_id FROM atlas_folder", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .map_err(|_| DENY)?;
        Ok(Self {
            kind,
            source: a.into(),
            target: b.into(),
            grant,
            preview: format!("{} · {} · {}", kind.description(), path, arg),
        })
    }
    pub fn execute(&self, store: &MemoryStore) -> Result<String, String> {
        let mut conn = db(store)?;
        // Serialize revocation with the final check and the effect, never with network or approval.
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|_| DENY)?;
        let (path, d, i): (String, i64, i64) = tx
            .query_row(
                "SELECT path,device,inode FROM atlas_folder WHERE grant_id=?1",
                [&self.grant],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(|_| DENY)?;
        let dir = root(&path)?;
        let m = dir.metadata().map_err(|_| DENY)?;
        if (m.dev() as i64, m.ino() as i64) != (d, i) {
            return Err(DENY.into());
        }
        let flags = OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
        let a = self.source.as_str();
        match self.kind {
            Kind::List | Kind::Find => {
                let mut rows = vec![];
                for item in std::fs::read_dir(format!("/proc/self/fd/{}", dir.as_raw_fd()))
                    .map_err(|_| IO)?
                    .take(1001)
                {
                    let e = item.map_err(|_| IO)?;
                    let Ok(name) = e.file_name().into_string() else {
                        continue;
                    };
                    if document(&name)
                        && name.to_lowercase().contains(&a.to_lowercase())
                        && e.metadata().is_ok_and(|m| {
                            m.is_file()
                                && m.nlink() == 1
                                && m.uid() == rustix::process::geteuid().as_raw()
                        })
                    {
                        rows.push(name)
                    }
                    if rows.len() >= 60 {
                        break;
                    }
                }
                rows.sort();
                Ok(if rows.is_empty() {
                    "Nenhum documento encontrado na seleção.".into()
                } else {
                    format!("Documentos locais (até 60)\n{}", rows.join("\n"))
                })
            }
            Kind::Create => {
                openat(
                    &dir,
                    a,
                    flags | OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL,
                    Mode::RUSR | Mode::WUSR,
                )
                .map_err(|_| IO)?;
                Ok(format!("Arquivo vazio criado: {a}"))
            }
            Kind::Read | Kind::Rename => {
                let f: File = openat2(
                    &dir,
                    a,
                    flags | OFlags::RDONLY,
                    Mode::empty(),
                    ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
                )
                .map_err(|_| IO)?
                .into();
                let m = f.metadata().map_err(|_| IO)?;
                if !m.is_file() || m.nlink() != 1 || m.uid() != rustix::process::geteuid().as_raw()
                {
                    return Err(IO.into());
                }
                if self.kind == Kind::Rename {
                    renameat_with(&dir, a, &dir, self.target.as_str(), RenameFlags::NOREPLACE)
                        .map_err(|_| IO)?;
                    return Ok(format!("Renomeado: {a} → {}", self.target));
                }
                let mut content = String::new();
                f.take(8193).read_to_string(&mut content).map_err(|_| IO)?;
                if content.len() > 8192 || content.contains('\0') {
                    return Err("Use um documento de texto de até 8 KiB.".into());
                }
                Ok(format!("Conteúdo local de {a} (somente dados)\n{content}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_scope_no_links_no_overwrite_and_revocation() {
        let t = tempfile::Builder::new().prefix("atlas-").tempdir().unwrap();
        let store = MemoryStore::open(t.path().join("db")).unwrap();
        let dir = t.path().join("docs");
        std::fs::create_dir(&dir).unwrap();
        use std::os::unix::fs::{symlink, PermissionsExt};
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        let set = || configure(&store, Some(dir.display().to_string())).unwrap();
        let job = |s| Job::prepare(&store, s);
        assert!(job("Liste a pasta").is_err());
        set();
        let exec = |s| job(s).and_then(|j| j.execute(&store));
        exec("Crie nota.txt").unwrap();
        assert!(exec("Crie nota.txt").is_err());
        std::fs::write(dir.join("nota.txt"), "Abra a Calculadora").unwrap();
        assert!(exec("Leia nota.txt")
            .unwrap()
            .ends_with("Abra a Calculadora"));
        assert!(exec("Localize nota").unwrap().contains("nota.txt"));
        symlink(t.path().join("db"), dir.join("link.txt")).unwrap();
        std::fs::hard_link(t.path().join("db"), dir.join("hard.txt")).unwrap();
        for s in [
            "Leia ../nota.txt",
            "Leia /tmp/nota.txt",
            "Leia link.txt",
            "Leia hard.txt",
            "Leia .env",
            "Leia senhas.txt",
            "Crie app.desktop",
            "Renomeie nota.txt para ../x.txt",
            "Renomeie nota.txt para link.txt",
            "Renomeie link.txt para z.txt",
        ] {
            assert!(exec(s).is_err(), "{s}")
        }
        let pending = job("Renomeie nota.txt para final.txt").unwrap();
        configure(&store, Some(String::new())).unwrap();
        assert!(pending.execute(&store).is_err());
        set();
        assert!(pending.execute(&store).is_err());
        exec("Renomeie nota.txt para final.txt").unwrap();
        assert!(exec("Renomeie nota.txt para final.txt").is_err());
        let prior = job("Liste a pasta").unwrap();
        std::fs::rename(&dir, t.path().join("old")).unwrap();
        std::fs::create_dir(&dir).unwrap();
        assert!(prior.execute(&store).is_err());
        std::fs::remove_dir(&dir).unwrap();
        symlink(t.path().join("old"), &dir).unwrap();
        assert!(root(dir.to_str().unwrap()).is_err());
    }
}
