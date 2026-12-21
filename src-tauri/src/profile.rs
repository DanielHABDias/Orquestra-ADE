use serde::{Deserialize, Serialize};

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
    pub avatar: String,
    pub instructions: String,
    pub connection: String,
    pub model: String,
    pub permissions: Permissions,
    #[serde(default)]
    pub skill_ids: Vec<String>,
}
impl AgentProfile {
    pub fn principal() -> Self {
        Self{id:PRINCIPAL_ID.into(),name:"Atlas".into(),specialty:String::new(),description:String::new(),avatar:"ceramic".into(),instructions:"Ajude a organizar o trabalho e a coordenar agentes. Responda em português brasileiro, com clareza e objetividade.".into(),connection:"local".into(),model:"orquestra-local".into(),permissions:Permissions::default(),skill_ids:vec![]}
    }
    pub fn with_shared_permissions(mut self) -> Self {
        self.permissions = Permissions {
            folders: self.permissions.folders,
            ..Permissions::default()
        };
        self
    }

    pub fn instruction_document(&self) -> String {
        format!(
            "# {}\n\nEspecialidade: {}\nDescrição: {}\n\n{}",
            self.name, self.specialty, self.description, self.instructions
        )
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
            || self.instructions.chars().count() > 8000
            || (self.connection != "mock" && self.model.trim().is_empty())
            || self.model.len() > 200
            || self.skill_ids.len() > 32
        {
            return Err("Preencha um nome de até 40 caracteres e uma configuração válida.".into());
        }
        if !["mock", "local", "claude", "codex", "opencode"].contains(&self.connection.as_str())
            || (self.id == PRINCIPAL_ID && !["mock", "local"].contains(&self.connection.as_str()))
        {
            return Err("O assistente principal usa somente IAs gratuitas; conexões pagas pertencem aos agentes.".into());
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
