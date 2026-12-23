use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use crate::profile::{AgentProfile, PRINCIPAL_ID};

#[derive(Clone)]
pub struct MemoryStore {
    path: PathBuf,
    agent_id: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryNote {
    pub id: String,
    pub content: String,
    pub created_at: i64,
}

#[cfg(test)]
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub updated_at: i64,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SavedMessage {
    pub id: String,
    pub role: String,
    pub text: String,
    pub status: String,
    #[serde(default)]
    pub tools: Vec<crate::tools::Activity>,
    /// Milliseconds. Zero in messages from before this was kept.
    #[serde(default, rename = "createdAt")]
    pub created_at: i64,
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
fn saved(r: &rusqlite::Row<'_>) -> rusqlite::Result<SavedMessage> {
    Ok(SavedMessage {
        id: r.get(0)?,
        role: r.get(1)?,
        text: r.get(2)?,
        status: r.get(3)?,
        tools: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default(),
        created_at: r.get(5)?,
    })
}
fn db_error(_: rusqlite::Error) -> String {
    "Não foi possível acessar a memória local.".into()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub id: String,
    pub agent_id: String,
    pub role: String,
    pub text: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Waiting {
    pub id: String,
    pub text: String,
}
impl MemoryStore {
    pub fn open(path: PathBuf) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|_| "Não foi possível criar a pasta da memória.")?;
        }
        let store = Self {
            path,
            agent_id: PRINCIPAL_ID.into(),
        };
        let connection = store.connect()?;
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(db_error)?;
        if version > 5 {
            return Err(
                "Esta memória foi criada por uma versão mais recente do aplicativo.".into(),
            );
        }
        if version > 0 && version < 5 {
            let backups = store.data_directory().join("backups");
            std::fs::create_dir_all(&backups).map_err(|_| {
                "Não foi possível preparar uma cópia da memória antes da atualização."
            })?;
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let backup = backups.join(format!("experience-v{version}-{stamp}.sqlite3"));
            connection
                .execute("VACUUM INTO ?", [backup.to_string_lossy().as_ref()])
                .map_err(|_| {
                    "Não foi possível copiar a memória antes da atualização.".to_owned()
                })?;
        }
        connection.execute_batch("PRAGMA journal_mode=WAL;
            CREATE TABLE IF NOT EXISTS memories (id TEXT PRIMARY KEY, agent_id TEXT NOT NULL, content TEXT NOT NULL, created_at INTEGER NOT NULL);
            CREATE VIRTUAL TABLE IF NOT EXISTS memory_search USING fts5(content, content='memories', content_rowid='rowid', tokenize='unicode61 remove_diacritics 2');
            CREATE TRIGGER IF NOT EXISTS memories_insert AFTER INSERT ON memories BEGIN INSERT INTO memory_search(rowid, content) VALUES(new.rowid,new.content); END;
            CREATE TRIGGER IF NOT EXISTS memories_delete AFTER DELETE ON memories BEGIN INSERT INTO memory_search(memory_search,rowid,content) VALUES('delete',old.rowid,old.content); END;
            CREATE TABLE IF NOT EXISTS conversations (id TEXT PRIMARY KEY, agent_id TEXT NOT NULL, title TEXT NOT NULL, updated_at INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS messages (id TEXT PRIMARY KEY, session_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE, position INTEGER NOT NULL, role TEXT NOT NULL, text TEXT NOT NULL, status TEXT NOT NULL);
            CREATE INDEX IF NOT EXISTS messages_session ON messages(session_id,position);
            CREATE TABLE IF NOT EXISTS app_settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS reminders(id INTEGER PRIMARY KEY, due INTEGER NOT NULL, text TEXT NOT NULL, done INTEGER NOT NULL DEFAULT 0);
            CREATE TABLE IF NOT EXISTS routines(id TEXT PRIMARY KEY, agent_id TEXT NOT NULL, title TEXT NOT NULL, prompt TEXT NOT NULL, schedule TEXT NOT NULL, enabled INTEGER NOT NULL, next_run INTEGER NOT NULL, last_run INTEGER NOT NULL DEFAULT 0);
            CREATE TABLE IF NOT EXISTS app_usage(day TEXT NOT NULL, app TEXT NOT NULL, seconds INTEGER NOT NULL, PRIMARY KEY(day,app));
            CREATE TABLE IF NOT EXISTS skills(id TEXT PRIMARY KEY, name TEXT NOT NULL, description TEXT NOT NULL, body TEXT NOT NULL);
            ") .map_err(db_error)?;
        if version < 2 {
            connection.execute_batch("BEGIN IMMEDIATE;
                CREATE VIRTUAL TABLE IF NOT EXISTS message_search USING fts5(text, content='messages', content_rowid='rowid', tokenize='unicode61 remove_diacritics 2');
                CREATE TRIGGER IF NOT EXISTS messages_insert AFTER INSERT ON messages BEGIN INSERT INTO message_search(rowid,text) VALUES(new.rowid,new.text); END;
                CREATE TRIGGER IF NOT EXISTS messages_delete AFTER DELETE ON messages BEGIN INSERT INTO message_search(message_search,rowid,text) VALUES('delete',old.rowid,old.text); END;
                INSERT INTO message_search(message_search) VALUES('rebuild');
                PRAGMA user_version=2;
                COMMIT;").map_err(db_error)?;
        }
        if version < 3 {
            connection.execute_batch("BEGIN IMMEDIATE;
                CREATE TABLE IF NOT EXISTS agent_profiles(id TEXT PRIMARY KEY,profile_json TEXT NOT NULL);
                CREATE TABLE IF NOT EXISTS embeddings(agent_id TEXT NOT NULL,source_kind TEXT NOT NULL,source_id TEXT NOT NULL,model TEXT NOT NULL,body TEXT NOT NULL,vector TEXT NOT NULL,PRIMARY KEY(agent_id,source_kind,source_id,model));
                CREATE TRIGGER IF NOT EXISTS memories_embedding_delete AFTER DELETE ON memories BEGIN DELETE FROM embeddings WHERE source_kind='note' AND source_id=old.id AND agent_id=old.agent_id; END;
                CREATE TRIGGER IF NOT EXISTS messages_embedding_delete AFTER DELETE ON messages BEGIN DELETE FROM embeddings WHERE source_kind='message' AND source_id=old.id; END;
                PRAGMA user_version=3;
                COMMIT;").map_err(db_error)?;
        }
        if version < 4 {
            connection.execute_batch("ALTER TABLE messages ADD COLUMN tools TEXT NOT NULL DEFAULT '[]'; PRAGMA user_version=4;").map_err(db_error)?;
        }
        if version < 5 {
            connection.execute_batch("ALTER TABLE messages ADD COLUMN created_at INTEGER NOT NULL DEFAULT 0; PRAGMA user_version=5;").map_err(db_error)?;
        }
        let principal =
            serde_json::to_string(&AgentProfile::principal()).map_err(|_| "Perfil inválido.")?;
        connection
            .execute(
                "INSERT OR IGNORE INTO agent_profiles(id,profile_json) VALUES(?,?)",
                params![PRINCIPAL_ID, principal],
            )
            .map_err(db_error)?;
        crate::skills::load(&store)?;
        Ok(store)
    }

    pub(crate) fn connect(&self) -> Result<Connection, String> {
        let connection = Connection::open(&self.path).map_err(db_error)?;
        connection
            .busy_timeout(Duration::from_secs(3))
            .map_err(db_error)?;
        connection
            .execute_batch("PRAGMA foreign_keys=ON;")
            .map_err(db_error)?;
        Ok(connection)
    }

    pub fn setting(&self, key: &str) -> Option<String> {
        self.connect()
            .ok()?
            .query_row("SELECT value FROM app_settings WHERE key=?", [key], |r| {
                r.get(0)
            })
            .ok()
    }
    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), String> {
        self.connect()?
            .execute("INSERT INTO app_settings(key,value) VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [key, value])
            .map_err(db_error)?;
        Ok(())
    }
    /// AGENTS.md kept beside the database so the user can read or reuse it elsewhere.
    pub fn agent_file(&self, id: &str) -> PathBuf {
        self.data_directory()
            .join("agents")
            .join(id)
            .join("AGENTS.md")
    }
    /// Removes the agent and everything it owned. Subagents stay, without a lead.
    pub fn delete_profile(&self, id: &str) -> Result<(), String> {
        if id == PRINCIPAL_ID {
            return Err("O assistente principal não pode ser excluído.".into());
        }
        let team = self.profiles()?;
        let mut connection = self.connect()?;
        let tx = connection.transaction().map_err(db_error)?;
        for mut p in team.into_iter().filter(|p| p.parent_id == id) {
            p.parent_id.clear();
            let json = serde_json::to_string(&p).map_err(|_| "Perfil inválido.")?;
            tx.execute(
                "UPDATE agent_profiles SET profile_json=? WHERE id=?",
                [json, p.id],
            )
            .map_err(db_error)?;
        }
        for sql in [
            "DELETE FROM messages WHERE session_id IN (SELECT id FROM conversations WHERE agent_id=?)",
            "DELETE FROM conversations WHERE agent_id=?",
            "DELETE FROM memories WHERE agent_id=?",
            "DELETE FROM embeddings WHERE agent_id=?",
            "DELETE FROM routines WHERE agent_id=?",
            "DELETE FROM app_settings WHERE key='queue:'||?",
            "DELETE FROM agent_profiles WHERE id=?",
        ] {
            tx.execute(sql, [id]).map_err(db_error)?;
        }
        tx.commit().map_err(db_error)?;
        if let Some(folder) = self.agent_file(id).parent() {
            let _ = std::fs::remove_file(folder.join("AGENTS.md"));
            let _ = std::fs::remove_dir(folder);
        }
        Ok(())
    }

    pub fn agent_id(&self) -> &str {
        &self.agent_id
    }
    pub fn scoped(&self, id: &str) -> Result<Self, String> {
        self.profile(id)?;
        Ok(Self {
            path: self.path.clone(),
            agent_id: id.to_owned(),
        })
    }
    pub fn data_directory(&self) -> PathBuf {
        self.path.parent().unwrap().to_path_buf()
    }
    pub fn profiles(&self) -> Result<Vec<AgentProfile>, String> {
        let connection = self.connect()?;
        let mut stmt=connection.prepare("SELECT profile_json FROM agent_profiles ORDER BY CASE WHEN id='sol' THEN 0 ELSE 1 END,rowid").map_err(db_error)?;
        let jsons = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(db_error)?;
        jsons
            .map(|r| {
                serde_json::from_str::<AgentProfile>(&r.map_err(db_error)?)
                    .map(AgentProfile::with_shared_permissions)
                    .map_err(|_| "Perfil salvo inválido.".into())
            })
            .collect()
    }
    pub fn profile(&self, id: &str) -> Result<AgentProfile, String> {
        let json: String = self
            .connect()?
            .query_row(
                "SELECT profile_json FROM agent_profiles WHERE id=?",
                [id],
                |r| r.get(0),
            )
            .map_err(|_| "Agente não encontrado.".to_owned())?;
        serde_json::from_str::<AgentProfile>(&json)
            .map(AgentProfile::with_shared_permissions)
            .map_err(|_| "Perfil salvo inválido.".into())
    }
    pub fn save_profile(&self, profile: &AgentProfile) -> Result<(), String> {
        profile.validate()?;
        let json = serde_json::to_string(profile).map_err(|_| "Perfil inválido.")?;
        self.connect()?.execute("INSERT INTO agent_profiles(id,profile_json) VALUES(?,?) ON CONFLICT(id) DO UPDATE SET profile_json=excluded.profile_json",params![profile.id,json]).map_err(db_error)?;
        let file = self.agent_file(&profile.id);
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
            let _ = std::fs::write(&file, profile.instruction_document());
        }
        Ok(())
    }
    pub fn thread(&self) -> Result<Vec<SavedMessage>, String> {
        let connection = self.connect()?;
        let mut stmt=connection.prepare("SELECT m.id,m.role,m.text,m.status,m.tools,m.created_at FROM messages m JOIN conversations c ON c.id=m.session_id WHERE c.agent_id=? ORDER BY c.updated_at,m.position").map_err(db_error)?;
        let rows = stmt
            .query_map([&self.agent_id], saved)
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)
    }
    /// The end of the conversation, oldest first. Only these messages are read from disk.
    pub fn recent(&self, limit: usize, skip: usize) -> Result<Vec<SavedMessage>, String> {
        let connection = self.connect()?;
        // The inner search uses only the index. Texts and results are read afterwards.
        let mut stmt = connection.prepare_cached("WITH last AS (SELECT m.rowid AS r,c.updated_at AS u,m.position AS p FROM conversations c JOIN messages m ON m.session_id=c.id WHERE c.agent_id=? ORDER BY u DESC,p DESC LIMIT ? OFFSET ?) SELECT m.id,m.role,m.text,m.status,m.tools,m.created_at FROM last JOIN messages m ON m.rowid=last.r ORDER BY last.u,last.p").map_err(db_error)?;
        let rows = stmt
            .query_map(params![self.agent_id, limit as i64, skip as i64], saved)
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)
    }
    pub fn append_turn(&self, messages: &[SavedMessage]) -> Result<(), String> {
        if messages.is_empty()
            || messages.len() > 2
            || messages.iter().any(|m| {
                m.text.len() > 40000
                    || !["user", "assistant"].contains(&m.role.as_str())
                    || !["completed", "cancelled", "failed"].contains(&m.status.as_str())
                    || serde_json::to_string(&m.tools)
                        .map(|s| s.len() > 100000)
                        .unwrap_or(true)
            })
        {
            return Err("Turno inválido.".into());
        }
        let mut connection = self.connect()?;
        let tx = connection.transaction().map_err(db_error)?;
        let session = format!("thread-{}", self.agent_id);
        tx.execute("INSERT INTO conversations(id,agent_id,title,updated_at) VALUES(?,?,?,?) ON CONFLICT(id) DO UPDATE SET updated_at=excluded.updated_at",params![session,self.agent_id,"Conversa contínua",now()]).map_err(db_error)?;
        let position: i64 = tx
            .query_row(
                "SELECT COALESCE(MAX(position),-1)+1 FROM messages WHERE session_id=?",
                [&session],
                |r| r.get(0),
            )
            .map_err(db_error)?;
        for (offset, m) in messages.iter().enumerate() {
            tx.execute("INSERT OR IGNORE INTO messages(id,session_id,position,role,text,status,tools,created_at) VALUES(?,?,?,?,?,?,?,?)",params![m.id,session,position+offset as i64,m.role,m.text,m.status,serde_json::to_string(&m.tools).map_err(|_|"Atividades inválidas.")?,if m.created_at > 0 { m.created_at } else { now() }]).map_err(db_error)?;
        }
        tx.commit().map_err(db_error)
    }
    /// Finds messages in every conversation. The last word may be incomplete.
    pub fn search_messages(&self, query: &str) -> Result<Vec<Found>, String> {
        let terms: Vec<String> = query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .take(12)
            .map(|s| format!("\"{}\"*", s.to_lowercase()))
            .collect();
        if terms.concat().chars().filter(|c| c.is_alphanumeric()).count() < 3 {
            return Ok(vec![]);
        }
        let connection = self.connect()?;
        let mut statement = connection.prepare("SELECT m.id,c.agent_id,m.role,snippet(message_search,0,'','','…',14) FROM message_search s JOIN messages m ON m.rowid=s.rowid JOIN conversations c ON c.id=m.session_id JOIN agent_profiles p ON p.id=c.agent_id WHERE message_search MATCH ? ORDER BY m.rowid DESC LIMIT 20").map_err(db_error)?;
        let rows = statement
            .query_map([terms.join(" ")], |r| {
                Ok(Found {
                    id: r.get(0)?,
                    agent_id: r.get(1)?,
                    role: r.get(2)?,
                    text: r.get(3)?,
                })
            })
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)
    }
    /// Messages of this agent's conversation about a subject, the closest first.
    pub fn related(&self, query: &str) -> Result<Vec<SavedMessage>, String> {
        let terms: Vec<String> = query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| s.chars().count() > 2)
            .take(12)
            .map(|s| format!("\"{}\"*", s.to_lowercase()))
            .collect();
        if terms.is_empty() {
            return Ok(vec![]);
        }
        let connection = self.connect()?;
        let mut statement = connection.prepare("SELECT m.id,m.role,m.text,m.status,m.tools,m.created_at FROM message_search s JOIN messages m ON m.rowid=s.rowid JOIN conversations c ON c.id=m.session_id WHERE message_search MATCH ? AND c.agent_id=? ORDER BY bm25(message_search) LIMIT 20").map_err(db_error)?;
        let rows = statement
            .query_map(params![terms.join(" OR "), &self.agent_id], saved)
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)
    }
    /// Requests waiting for this agent. They outlive the app and never start by themselves.
    pub fn queue(&self) -> Vec<Waiting> {
        self.setting(&format!("queue:{}", self.agent_id))
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default()
    }
    pub fn set_queue(&self, items: &[Waiting]) -> Result<(), String> {
        if items.len() > 20 || items.iter().any(|i| i.text.chars().count() > 8000) {
            return Err("A fila aceita até 20 pedidos.".into());
        }
        let json = serde_json::to_string(items).map_err(|_| "Fila inválida.")?;
        self.set_setting(&format!("queue:{}", self.agent_id), &json)
    }
    pub fn list_notes(&self) -> Result<Vec<MemoryNote>, String> {
        let connection = self.connect()?;
        let mut statement = connection.prepare("SELECT id,content,created_at FROM memories WHERE agent_id=? ORDER BY created_at DESC LIMIT 200").map_err(db_error)?;
        let rows = statement
            .query_map([&self.agent_id], |r| {
                Ok(MemoryNote {
                    id: r.get(0)?,
                    content: r.get(1)?,
                    created_at: r.get(2)?,
                })
            })
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)
    }

    pub fn add_note(&self, id: &str, content: &str) -> Result<(), String> {
        if id.is_empty()
            || id.len() > 128
            || content.trim().is_empty()
            || content.chars().count() > 2000
        {
            return Err("Escreva uma lembrança com até 2.000 caracteres.".into());
        }
        self.connect()?
            .execute(
                "INSERT INTO memories(id,agent_id,content,created_at) VALUES(?,?,?,?)",
                params![id, &self.agent_id, content.trim(), now()],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn delete_note(&self, id: &str) -> Result<(), String> {
        self.connect()?
            .execute(
                "DELETE FROM memories WHERE id=? AND agent_id=?",
                params![id, &self.agent_id],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn recall(&self, query: &str) -> Result<Vec<MemoryNote>, String> {
        let terms: Vec<String> = query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| s.chars().count() > 2)
            .take(24)
            .map(|s| format!("\"{}\"", s.to_lowercase()))
            .collect();
        if terms.is_empty() {
            return Ok(vec![]);
        }
        let connection = self.connect()?;
        let mut statement = connection.prepare("SELECT m.id,m.content,m.created_at FROM memory_search s JOIN memories m ON m.rowid=s.rowid WHERE memory_search MATCH ? AND m.agent_id=? ORDER BY bm25(memory_search) LIMIT 5").map_err(db_error)?;
        let rows = statement
            .query_map(params![terms.join(" OR "), &self.agent_id], |r| {
                Ok(MemoryNote {
                    id: r.get(0)?,
                    content: r.get(1)?,
                    created_at: r.get(2)?,
                })
            })
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)
    }

    #[cfg(test)]
    pub fn conversations(&self) -> Result<Vec<Conversation>, String> {
        let connection = self.connect()?;
        let mut statement = connection.prepare("SELECT id,title,updated_at FROM conversations WHERE agent_id=? ORDER BY updated_at DESC LIMIT 50").map_err(db_error)?;
        let rows = statement
            .query_map([&self.agent_id], |r| {
                Ok(Conversation {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    updated_at: r.get(2)?,
                })
            })
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)
    }

    pub fn context(&self, query: &str, current_session: &str) -> Result<Vec<String>, String> {
        let mut notes = self.recall(query)?;
        if notes.is_empty() {
            notes = self.list_notes()?.into_iter().take(3).collect();
        }
        let mut result: Vec<String> = notes
            .into_iter()
            .take(3)
            .map(|n| n.content.chars().take(300).collect())
            .collect();
        let terms: Vec<String> = query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| s.chars().count() > 2)
            .take(24)
            .map(|s| format!("\"{}\"", s.to_lowercase()))
            .collect();
        if !terms.is_empty() {
            let connection = self.connect()?;
            let mut statement=connection.prepare("SELECT m.text FROM message_search s JOIN messages m ON m.rowid=s.rowid JOIN conversations c ON c.id=m.session_id WHERE message_search MATCH ? AND c.agent_id=? AND c.id<>? AND m.role='user' ORDER BY bm25(message_search) LIMIT 2").map_err(db_error)?;
            let rows = statement
                .query_map(
                    params![terms.join(" OR "), &self.agent_id, current_session],
                    |r| r.get::<_, String>(0),
                )
                .map_err(db_error)?;
            for row in rows {
                result.push(format!(
                    "Você disse em uma conversa anterior: {}",
                    row.map_err(db_error)?.chars().take(300).collect::<String>()
                ));
            }
        }
        Ok(result)
    }

    #[cfg(test)]
    pub fn messages(&self, session_id: &str) -> Result<Vec<SavedMessage>, String> {
        let connection = self.connect()?;
        let mut statement = connection.prepare("SELECT m.id,m.role,m.text,m.status,m.tools,m.created_at FROM messages m JOIN conversations c ON c.id=m.session_id WHERE c.id=? AND c.agent_id=? ORDER BY m.position LIMIT 500").map_err(db_error)?;
        let rows = statement
            .query_map(params![session_id, &self.agent_id], saved)
            .map_err(db_error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db_error)
    }

    #[cfg(test)]
    pub fn save(&self, session_id: &str, messages: &[SavedMessage]) -> Result<(), String> {
        if session_id.is_empty()
            || session_id.len() > 128
            || messages.len() > 500
            || messages.iter().any(|m| {
                m.id.len() > 128
                    || m.text.len() > 40000
                    || !["user", "assistant"].contains(&m.role.as_str())
                    || !["completed", "cancelled", "failed"].contains(&m.status.as_str())
            })
        {
            return Err("Conversa inválida para a memória local.".into());
        }
        if messages.is_empty() {
            return Ok(());
        }
        let title: String = messages.first().unwrap().text.chars().take(60).collect();
        let mut connection = self.connect()?;
        let tx = connection.transaction().map_err(db_error)?;
        tx.execute("INSERT INTO conversations(id,agent_id,title,updated_at) VALUES(?,?,?,?) ON CONFLICT(id) DO UPDATE SET title=excluded.title,updated_at=excluded.updated_at",params![session_id,&self.agent_id,title,now()]).map_err(db_error)?;
        tx.execute("DELETE FROM messages WHERE session_id=?", [session_id])
            .map_err(db_error)?;
        for (index, message) in messages.iter().enumerate() {
            tx.execute(
                "INSERT INTO messages(id,session_id,position,role,text,status,tools) VALUES(?,?,?,?,?,?,?)",
                params![
                    message.id,
                    session_id,
                    index as i64,
                    message.role,
                    message.text,
                    message.status,
                    serde_json::to_string(&message.tools).map_err(|_|"Atividades inválidas.")?
                ],
            )
            .map_err(db_error)?;
        }
        tx.commit().map_err(db_error)
    }

    #[cfg(test)]
    pub fn forget_conversation(&self, id: &str) -> Result<(), String> {
        self.connect()?
            .execute(
                "DELETE FROM conversations WHERE id=? AND agent_id=?",
                params![id, &self.agent_id],
            )
            .map_err(db_error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn store() -> MemoryStore {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../work/memory-tests")
            .join(format!(
                "{}-{}-{}.sqlite3",
                std::process::id(),
                now(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
        MemoryStore::open(path).unwrap()
    }
    #[test]
    fn reads_only_the_end_of_the_conversation() {
        let store = store();
        for i in 0..5 {
            store
                .append_turn(&[SavedMessage {
                    id: format!("m{i}"),
                    role: "user".into(),
                    text: format!("texto {i}"),
                    status: "completed".into(),
                    tools: vec![],
                    created_at: 0,
                }])
                .unwrap();
        }
        let ids = |limit, skip| {
            let found = store.recent(limit, skip).unwrap();
            found.into_iter().map(|m| m.id).collect::<Vec<_>>()
        };
        assert_eq!(ids(2, 0), ["m3", "m4"]);
        assert_eq!(ids(2, 2), ["m1", "m2"]);
        assert_eq!(ids(9, 0).len(), store.thread().unwrap().len());
    }
    #[test]
    fn finds_messages_and_keeps_the_queue() {
        let store = store();
        let said = |id: &str, text: &str| SavedMessage {
            id: id.into(),
            role: "user".into(),
            text: text.into(),
            status: "completed".into(),
            tools: vec![],
            created_at: 0,
        };
        store
            .append_turn(&[said("a", "O orçamento da cozinha ficou pronto"), said("b", "Outra coisa")])
            .unwrap();
        let found = store.search_messages("orcamento cozi").unwrap();
        assert_eq!((found.len(), found[0].id.as_str()), (1, "a"));
        assert!(store.search_messages("co").unwrap().is_empty() && store.search_messages("\" OR *").unwrap().is_empty());
        let items = vec![Waiting { id: "1".into(), text: "Depois resuma".into() }];
        store.set_queue(&items).unwrap();
        assert_eq!(MemoryStore::open(store.path.clone()).unwrap().queue(), items);
        assert!(store.set_queue(&vec![items[0].clone(); 21]).is_err());
    }
    #[test]
    fn memories_survive_reopen_and_search_handles_accents_and_fts_syntax() {
        let store = store();
        store
            .add_note(
                "m1",
                "Meu projeto se chama Orquestra e prefiro respostas em português.",
            )
            .unwrap();
        let reopened = MemoryStore::open(store.path.clone()).unwrap();
        assert_eq!(reopened.recall("portugues OR \" *").unwrap().len(), 1);
        assert_eq!(reopened.recall("astronomia").unwrap().len(), 0);
        reopened.delete_note("m1").unwrap();
        assert!(store.recall("Orquestra").unwrap().is_empty());
    }
    #[test]
    fn identities_keep_their_memory_when_renamed_and_do_not_share_threads() {
        let root = store();
        root.add_note("principal-note", "Meu projeto é Orquestra.")
            .unwrap();
        let mut principal = root.profile(PRINCIPAL_ID).unwrap();
        principal.name = "Ultron".into();
        principal.avatar = "cosmo".into();
        root.save_profile(&principal).unwrap();
        assert_eq!(root.list_notes().unwrap().len(), 1);
        let mut agent = principal.clone();
        agent.id = "writer".into();
        agent.name = "Roteirista".into();
        agent.connection = "claude".into();
        agent.model = "opus-configurado-pelo-usuario".into();
        root.save_profile(&agent).unwrap();
        let writer = root.scoped("writer").unwrap();
        assert!(writer.list_notes().unwrap().is_empty());
        writer
            .add_note("writer-note", "O projeto deste agente é Nebulosa.")
            .unwrap();
        writer
            .append_turn(&[SavedMessage {
                id: "writer-message".into(),
                role: "user".into(),
                text: "Apenas no escritor.".into(),
                status: "completed".into(),
                tools: vec![],
                created_at: 0,
            }])
            .unwrap();
        assert!(root.thread().unwrap().is_empty());
        assert_eq!(writer.thread().unwrap().len(), 1);
        assert!(!root.list_notes().unwrap()[0].content.contains("Nebulosa"));
        principal.connection = "claude".into();
        assert!(root.save_profile(&principal).is_err());
        let reopened = MemoryStore::open(root.path.clone()).unwrap();
        assert_eq!(reopened.profile(PRINCIPAL_ID).unwrap().name, "Ultron");
        assert_eq!(
            reopened.scoped("writer").unwrap().thread().unwrap().len(),
            1
        );
    }
    #[test]
    fn conversation_roundtrip_and_deletion_are_atomic() {
        let store = store();
        let messages = vec![SavedMessage {
            id: "message-1".into(),
            role: "user".into(),
            text: "Olá 🌞".into(),
            status: "completed".into(),
            tools: vec![],
            created_at: 0,
        }];
        store.save("s1", &messages).unwrap();
        assert!(store
            .save("s1", &[messages[0].clone(), messages[0].clone()])
            .is_err());
        assert_eq!(store.messages("s1").unwrap().len(), 1);
        let reopened = MemoryStore::open(store.path.clone()).unwrap();
        assert_eq!(reopened.messages("s1").unwrap()[0].text, "Olá 🌞");
        assert_eq!(reopened.conversations().unwrap().len(), 1);
        assert_eq!(
            reopened
                .context("linguagem favorita", "other")
                .unwrap()
                .len(),
            0
        );
        let remembered = vec![SavedMessage {
            id: "fact".into(),
            role: "user".into(),
            text: "Minha linguagem favorita é Rust.".into(),
            status: "completed".into(),
            tools: vec![],
            created_at: 0,
        }];
        store.save("s2", &remembered).unwrap();
        assert!(reopened.context("linguagem favorita", "new").unwrap()[0].contains("Rust"));
        assert!(reopened
            .context("linguagem favorita", "s2")
            .unwrap()
            .is_empty());
        reopened.forget_conversation("s2").unwrap();
        assert!(reopened
            .context("linguagem favorita", "new")
            .unwrap()
            .is_empty());
        reopened.forget_conversation("s1").unwrap();
        assert!(store.messages("s1").unwrap().is_empty());
    }

    #[test]
    fn upgrades_history_index_without_losing_data_and_rejects_future_version() {
        let store = store();
        store.add_note("pref", "Prefiro português.").unwrap();
        store
            .save(
                "old",
                &[SavedMessage {
                    id: "old-message".into(),
                    role: "user".into(),
                    text: "O projeto antigo era Aurora.".into(),
                    status: "completed".into(),
                    tools: vec![],
                    created_at: 0,
                }],
            )
            .unwrap();
        let connection = store.connect().unwrap();
        connection.execute_batch("DROP TRIGGER messages_insert; DROP TRIGGER messages_delete; DROP TABLE message_search; ALTER TABLE messages DROP COLUMN tools; ALTER TABLE messages DROP COLUMN created_at; PRAGMA user_version=1;").unwrap();
        let migrated = MemoryStore::open(store.path.clone()).unwrap();
        assert_eq!(migrated.list_notes().unwrap().len(), 1);
        assert_eq!(migrated.messages("old").unwrap().len(), 1);
        assert!(migrated
            .context("projeto antigo", "new")
            .unwrap()
            .iter()
            .any(|s| s.contains("Aurora")));
        connection.execute_batch("PRAGMA user_version=99;").unwrap();
        assert!(MemoryStore::open(store.path.clone()).is_err());
        assert_eq!(
            connection
                .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            99
        );
        assert_eq!(migrated.messages("old").unwrap().len(), 1);
    }
}
