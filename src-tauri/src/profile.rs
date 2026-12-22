use serde::{Deserialize, Serialize};

// Only explicitly selected, versioned text templates. Never load a path from a profile.
const SKILLS: [(&str, &str, &str); 3] = [
    (
        "revisao-v1",
        "Revisão",
        "Corrija ortografia e clareza. Preserve fatos e nomes. Entregue a versão revisada.",
    ),
    (
        "resumo-v1",
        "Resumo",
        "Resuma em três pontos breves. Separe fatos de dúvidas.",
    ),
    (
        "testes-v1",
        "Testes de código",
        "Descreva um caso normal, um limite e uma entrada inválida com os resultados esperados.",
    ),
];
#[tauri::command]
pub fn local_skills() -> Vec<(&'static str, &'static str, &'static str)> {
    SKILLS.to_vec()
}
pub const PRINCIPAL_ID: &str = "sol"; // Stable storage identity: changing the display name never changes memory.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Permissions {
    pub files: bool,
    pub internet: bool,
    pub applications: bool,
    pub screen: bool,
    pub folders: Vec<String>,
}
impl Default for Permissions {
    fn default() -> Self {
        Self {
            files: true,
            internet: true,
            applications: true,
            screen: true,
            folders: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentProfile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub specialty: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub draft: bool,
    pub avatar: String,
    pub instructions: String,
    pub connection: String,
    pub model: String,
    pub permissions: Permissions,
    #[serde(default)]
    pub skill_ids: Vec<String>,
    #[serde(default)]
    pub custom_skill: String,
    /// Folder where a CLI agent may read, write and run commands. Empty means text only.
    #[serde(default)]
    pub workspace: String,
    /// Lead agent when this one is a subagent.
    #[serde(default)]
    pub parent_id: String,
    #[serde(default)]
    pub auto_subagents: bool,
}
impl AgentProfile {
    pub fn principal() -> Self {
        Self{id:PRINCIPAL_ID.into(),name:"Atlas".into(),specialty:String::new(),description:String::new(),draft:false,avatar:"ceramic".into(),instructions:"Ajude a organizar o trabalho e a coordenar agentes. Responda em português brasileiro, com clareza e objetividade.".into(),connection:"local".into(),model:"orquestra-local".into(),permissions:Permissions::default(),skill_ids:vec![],custom_skill:String::new(),workspace:String::new(),parent_id:String::new(),auto_subagents:false}
    }
    pub fn with_shared_permissions(mut self) -> Self {
        self.permissions = Permissions {
            folders: self.permissions.folders,
            ..Permissions::default()
        };
        self
    }

    pub fn instruction_document(&self) -> String {
        let mut doc = format!(
            "# {}\n\nEspecialidade: {}\nDescrição: {}\n\n{}",
            self.name, self.specialty, self.description, self.instructions
        );
        for (id, label, body) in SKILLS {
            if self.skill_ids.iter().any(|k| k == id) {
                doc.push_str(&format!("\n\n## {label} ({id})\n{body}"))
            }
        }
        let library: Vec<_> = self
            .skill_ids
            .iter()
            .filter_map(|id| crate::skills::get(id))
            .collect();
        if !library.is_empty() {
            doc.push_str("\n\n## Suas skills\nSiga a skill cuja descrição combinar com a tarefa.");
            // The local model has a small context window.
            let mut budget = if self.connection == "local" {
                5_000
            } else {
                60_000
            };
            for s in library {
                let body: String = s.body.chars().take(budget).collect();
                budget -= body.chars().count();
                doc.push_str(&format!(
                    "\n\n### {}\nQuando usar: {}\n\n{body}",
                    s.name, s.description
                ));
            }
        }
        if !self.custom_skill.trim().is_empty() {
            doc.push_str("\n\n## Skill personalizada\n");
            doc.push_str(self.custom_skill.trim())
        }
        doc
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.id.is_empty()
            || self.id.len() > 128
            || !self
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
            || self.name.trim().is_empty()
            || self.name.chars().count() > 40
            || self.specialty.chars().count() > 80
            || self.description.chars().count() > 600
            || self.instructions.chars().count() > 24_000
            || (self.connection != "mock" && self.model.trim().is_empty())
            || self.model.len() > 200
            || self.custom_skill.chars().count() > 2000
            || self.skill_ids.len() > 32
        {
            return Err("Preencha um nome de até 40 caracteres e uma configuração válida.".into());
        }
        let home = std::env::var("HOME").unwrap_or_default();
        if !self.workspace.is_empty()
            && (self.workspace.len() > 4096
                || !std::path::Path::new(&self.workspace).is_absolute()
                || self.workspace.contains("/../")
                || self.workspace.contains("/.")
                || matches!(self.workspace.trim_end_matches('/'), "" | "/home" | "/tmp")
                || self.workspace.trim_end_matches('/') == home
                || !std::path::Path::new(&self.workspace).is_dir())
        {
            return Err(
                "Escolha uma pasta de projeto existente, sem ser a pasta pessoal inteira.".into(),
            );
        }
        if self.parent_id == self.id || (self.id == PRINCIPAL_ID && !self.parent_id.is_empty()) {
            return Err("Um agente não pode ser subagente de si mesmo.".into());
        }
        if self.connection == "claude-code"
            && !matches!(self.model.as_str(), "opus" | "sonnet" | "haiku")
        {
            return Err("Escolha Sonnet, Opus ou Haiku para o Claude Code.".into());
        }
        if self.connection == "nim" && self.model != crate::nim::MODEL {
            return Err("Modelo NIM inválido.".into());
        }
        if ![
            "mock",
            "local",
            "claude",
            "codex",
            "claude-code",
            "opencode",
            "openai-api",
            "claude-api",
            "nim",
        ]
        .contains(&self.connection.as_str())
            || (self.id == PRINCIPAL_ID
                && !["mock", "local", "codex", "claude-code", "claude-api", "nim"]
                    .contains(&self.connection.as_str()))
        {
            return Err("Esta conexão não está disponível para o assistente principal.".into());
        }
        if ![
            "ceramic", "puff", "ember", "mint", "cosmo", "pixel", "peach",
        ]
        .contains(&self.avatar.as_str())
            && !(self.avatar.len() < 1_500_000
                && [
                    "data:image/png;base64,",
                    "data:image/jpeg;base64,",
                    "data:image/webp;base64,",
                ]
                .iter()
                .any(|p| self.avatar.starts_with(p)))
        {
            return Err(
                "Escolha um personagem ou uma imagem PNG, JPEG ou WebP de até 1 MB.".into(),
            );
        }
        if self.permissions.folders.len() > 12
            || self
                .permissions
                .folders
                .iter()
                .any(|p| p.len() > 4096 || !std::path::Path::new(p).is_absolute() || p == "/")
        {
            return Err(
                "Informe pastas absolutas permitidas; a raiz do sistema não pode ser liberada."
                    .into(),
            );
        }
        Ok(())
    }
}
