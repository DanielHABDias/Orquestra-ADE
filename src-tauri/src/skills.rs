// Biblioteca de skills: textos SKILL.md importados pelo usuário e guardados no banco local.
// Uma skill é instrução para o agente. Ela nunca é executada nem concede permissões.
use crate::memory::MemoryStore;
use serde::Serialize;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{OnceLock, RwLock},
};

const MAX: usize = 40_000;

#[derive(Clone, Serialize)]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub body: String,
}
fn library() -> &'static RwLock<BTreeMap<String, Skill>> {
    static LIBRARY: OnceLock<RwLock<BTreeMap<String, Skill>>> = OnceLock::new();
    LIBRARY.get_or_init(Default::default)
}
pub fn get(id: &str) -> Option<Skill> {
    library().read().ok()?.get(id).cloned()
}
pub fn all() -> Vec<Skill> {
    library()
        .read()
        .map(|l| l.values().cloned().collect())
        .unwrap_or_default()
}
pub fn load(store: &MemoryStore) -> Result<(), String> {
    let db = store.connect()?;
    let error = "Skills indisponíveis.";
    let mut stmt = db
        .prepare("SELECT id,name,description,body FROM skills")
        .map_err(|_| error)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Skill {
                id: r.get(0)?,
                name: r.get(1)?,
                description: r.get(2)?,
                body: r.get(3)?,
            })
        })
        .map_err(|_| error)?;
    let mut map = library().write().map_err(|_| error)?;
    map.clear();
    for s in rows.flatten() {
        map.insert(s.id.clone(), s);
    }
    Ok(())
}

fn slug(name: &str) -> String {
    let text: String = name
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ã' | 'â' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'õ' | 'ô' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            c if c.is_ascii_alphanumeric() => c,
            _ => '-',
        })
        .collect();
    text.split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .chars()
        .take(60)
        .collect()
}
/// Reads the YAML front matter fields used by Claude Code and Codex skills.
pub fn parse(content: &str, fallback: &str) -> Result<Skill, String> {
    let content = content.trim_start_matches('\u{feff}').trim();
    if content.is_empty() || content.len() > MAX {
        return Err("Use um SKILL.md com texto de até 40 KB.".into());
    }
    let (mut name, mut description, mut body) = (String::new(), String::new(), content);
    if let Some((head, rest)) = content
        .strip_prefix("---")
        .and_then(|rest| rest.split_once("\n---"))
    {
        body = rest.trim_start_matches('-').trim();
        let mut folded = false;
        for line in head.lines() {
            let value = |v: &str| v.trim().trim_matches(['"', '\'']).to_owned();
            if let Some(v) = line.strip_prefix("name:") {
                name = value(v);
                folded = false;
            } else if let Some(v) = line.strip_prefix("description:") {
                let v = value(v);
                folded = v.is_empty() || matches!(v.as_str(), ">" | "|" | ">-" | "|-");
                description = if folded { String::new() } else { v };
            } else if folded && line.starts_with(' ') {
                description.push_str(line.trim());
                description.push(' ');
            } else {
                folded = false;
            }
        }
    }
    if name.is_empty() {
        name = body
            .lines()
            .find_map(|l| l.strip_prefix("# "))
            .unwrap_or(fallback)
            .trim()
            .to_owned();
    }
    let id = slug(&name);
    if id.is_empty() || body.is_empty() {
        return Err("A skill precisa de um nome e de um texto.".into());
    }
    Ok(Skill {
        id: format!("lib-{id}"),
        name: name.chars().take(80).collect(),
        description: description.trim().chars().take(600).collect(),
        body: body.to_owned(),
    })
}
fn save(store: &MemoryStore, skill: &Skill) -> Result<(), String> {
    store.connect()?.execute("INSERT INTO skills(id,name,description,body) VALUES(?1,?2,?3,?4) ON CONFLICT(id) DO UPDATE SET name=excluded.name,description=excluded.description,body=excluded.body",
        [&skill.id, &skill.name, &skill.description, &skill.body]).map_err(|_| "Não foi possível guardar a skill.")?;
    load(store)
}

#[tauri::command]
pub fn list_skills() -> Vec<Skill> {
    let mut list: Vec<Skill> = crate::profile::local_skills()
        .into_iter()
        .map(|(id, name, body)| Skill {
            id: id.into(),
            name: name.into(),
            description: body.into(),
            body: body.into(),
        })
        .collect();
    list.extend(all());
    list
}
#[tauri::command]
pub fn import_skill(
    name: String,
    content: String,
    store: tauri::State<'_, MemoryStore>,
) -> Result<Skill, String> {
    let skill = parse(&content, name.trim_end_matches(".md"))?;
    save(&store, &skill)?;
    Ok(skill)
}
#[tauri::command]
pub fn delete_skill(id: String, store: tauri::State<'_, MemoryStore>) -> Result<(), String> {
    store
        .connect()?
        .execute("DELETE FROM skills WHERE id=?1", [id])
        .map_err(|_| "Não foi possível remover a skill.")?;
    load(&store)
}

fn walk(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    if depth > 7 || found.len() >= 300 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name == "SKILL.md" {
            found.push(entry.path());
        } else if entry.file_type().is_ok_and(|t| t.is_dir())
            && !matches!(name.to_str(), Some("node_modules" | ".git" | "target"))
        {
            walk(&entry.path(), depth + 1, found);
        }
    }
}
fn read(path: &Path) -> Option<Skill> {
    if path.metadata().ok()?.len() > MAX as u64 {
        return None;
    }
    let fallback = path.parent()?.file_name()?.to_string_lossy().into_owned();
    parse(&std::fs::read_to_string(path).ok()?, &fallback).ok()
}
/// Looks for SKILL.md in a chosen folder, or where Claude Code and Codex keep theirs.
fn discover(folder: &str) -> Result<Vec<(String, Skill)>, String> {
    let mut paths = Vec::new();
    if folder.trim().is_empty() {
        let home = PathBuf::from(std::env::var_os("HOME").ok_or("Pasta pessoal indisponível.")?);
        for dir in [
            ".claude/skills",
            ".claude/plugins/cache",
            ".codex/skills",
            ".codex/plugins/cache",
            ".agents/skills",
        ] {
            walk(&home.join(dir), 0, &mut paths);
        }
    } else {
        let root = PathBuf::from(crate::assistant::expand_home(folder.trim()));
        if !root.is_absolute() || !root.is_dir() {
            return Err("Informe uma pasta existente, com o caminho completo.".into());
        }
        walk(&root, 0, &mut paths);
    }
    let mut unique = BTreeMap::new();
    for path in paths {
        if let Some(skill) = read(&path) {
            unique.insert(
                skill.id.clone(),
                (path.to_string_lossy().into_owned(), skill),
            );
        }
    }
    Ok(unique.into_values().collect())
}
#[tauri::command]
pub async fn discover_skills(folder: String) -> Result<Vec<(String, Skill)>, String> {
    tauri::async_runtime::spawn_blocking(move || discover(&folder))
        .await
        .map_err(|_| "Busca interrompida.")?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_front_matter_and_plain_files() {
        let s = parse("---\nname: revisão-técnica\ndescription: >\n  Revisa código\n  com evidência\n---\n# Revisão\nLeia o diff.", "x").unwrap();
        assert_eq!(
            (s.id.as_str(), s.description.as_str()),
            ("lib-revisao-tecnica", "Revisa código com evidência")
        );
        assert!(s.body.starts_with("# Revisão"));
        assert_eq!(
            parse("Só texto.", "minha skill").unwrap().id,
            "lib-minha-skill"
        );
        assert!(parse("", "x").is_err());
    }
}
