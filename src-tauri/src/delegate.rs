use crate::{
    memory::{MemoryStore, SavedMessage},
    profile::{AgentProfile, Permissions, PRINCIPAL_ID},
    tools::ToolOutput,
};
use serde_json::{json, Value};
// Explicit user request only. Provider output never resolves a recipient.
pub fn route(
    original: &str,
    team: &[AgentProfile],
) -> Result<Option<(&'static str, Value)>, String> {
    let mut input = original.trim();
    for options in [
        &["atlas, ", "atlas "][..],
        &["por favor, ", "por favor "],
        &["você pode ", "pode ", "quero que você "],
    ] {
        if let Some(prefix) = options
            .iter()
            .find(|p| input.to_lowercase().starts_with(**p))
        {
            input = input
                .get(prefix.len()..)
                .ok_or("Pedido inválido.")?
                .trim_start();
        }
    }
    let lower = input.to_lowercase();
    let Some(verb) = [
        "peça ",
        "pede ",
        "pedir ",
        "delegue ",
        "delegar ",
        "mande ",
        "mandar ",
        "envie ",
        "enviar ",
        "encaminhe ",
        "fale com ",
        "diga ",
        "chame ",
        "chamar ",
        "consulte ",
        "solicite ",
        "quero que ",
    ]
    .into_iter()
    .find(|v| lower.starts_with(v)) else {
        return Ok(None);
    };
    let Some(mut rest) = input.get(verb.len()..) else {
        return Ok(None);
    };
    let low = rest.to_lowercase();
    let article = [
        "para o ", "para a ", "pra o ", "pra a ", "para ", "pra ", "pro ", "ao ", "à ", "a ", "o ",
    ]
    .into_iter()
    .find(|p| low.starts_with(p));
    if let Some(p) = article {
        rest = rest.get(p.len()..).ok_or("Pedido inválido.")?.trim_start();
    }
    if rest.to_lowercase().starts_with("agente ") {
        rest = rest[7..].trim_start()
    }
    let low = rest.to_lowercase();
    let split = [
        " para que ",
        " pra que ",
        " que ",
        " para ",
        " pra ",
        ":",
        ", ",
    ]
    .iter()
    .filter_map(|sep| low.find(sep).map(|i| (i, sep.len())))
    .min_by_key(|(i, _)| *i);
    let mut agents = team
        .iter()
        .filter(|a| !a.draft && a.id != PRINCIPAL_ID)
        .collect::<Vec<_>>();
    // Resolve the longest whole name first. A colon inside the assignment
    // must not become part of the addressee.
    let found = agents
        .iter()
        .filter(|p| low.starts_with(&(p.name.to_lowercase() + " ")))
        .max_by_key(|p| p.name.len());
    let split = split.filter(|(i, _)| found.is_none_or(|p| *i == p.name.len()));
    let (target, task) = if let Some((i, len)) = split {
        (
            low[..i].trim().to_string(),
            rest.get(i + len..).unwrap_or("").trim(),
        )
    } else {
        if let Some(p) = found {
            (
                p.name.to_lowercase(),
                rest.get(p.name.len()..).unwrap_or("").trim(),
            )
        } else if !matches!(
            verb,
            "peça " | "pede " | "pedir " | "delegue " | "delegar " | "fale com "
        ) {
            return Ok(None);
        } else {
            return Err(
                "Informe o nome e a tarefa. Exemplo: peça à Lina que revise o resumo.".into(),
            );
        }
    };
    if agents.iter().any(|a| a.name.to_lowercase() == target) {
        agents.retain(|a| a.name.to_lowercase() == target)
    } else {
        agents.retain(|a| {
            a.name
                .to_lowercase()
                .split_whitespace()
                .any(|w| w == target)
        })
    }
    if agents.is_empty()
        && matches!(
            verb,
            "consulte " | "diga " | "envie " | "enviar " | "mande " | "mandar "
        )
        && article.is_none()
    {
        return Ok(None);
    }
    if agents.is_empty() {
        return Err("Não encontrei esse agente ativo. Confira o nome em Agentes.".into());
    }
    if agents.len() != 1 {
        return Err("Há mais de um agente com esse nome. Use um nome único.".into());
    }
    if task.is_empty() || task.chars().count() > 4000 {
        return Err("Informe uma tarefa de até 4.000 caracteres.".into());
    }
    let p = agents[0];
    Ok(Some((
        if p.connection == "codex" {
            "delegate_codex"
        } else {
            "delegate_agent"
        },
        json!({"agentId":p.id,"agent":p.name,"task":task}),
    )))
}

pub(crate) fn sensitive(s: &str) -> bool {
    let lower = s.to_lowercase().replace(" =", "=").replace(" :", ":");
    [
        "-----begin ",
        "bearer ",
        "api_key=",
        "api-key:",
        "senha:",
        "senha é ",
        "password:",
        "access_token",
        "api_key:",
        "api key:",
        "senha=",
        "password=",
        "token=",
        "nvapi-",
        "sk-proj-",
        "sk-ant-",
        "github_pat_",
        "ghp_",
        "/home/",
        "file://",
    ]
    .iter()
    .any(|v| lower.contains(v))
}
pub struct Plan {
    agent: AgentProfile,
    task: String,
}
impl Plan {
    pub fn agent(&self) -> &AgentProfile {
        &self.agent
    }
    pub fn prepare(store: &MemoryStore, args: &mut Value) -> Result<Self, String> {
        let id = args["agentId"].as_str().ok_or("Agente inválido.")?;
        let p = store.profile(id)?;
        if id == PRINCIPAL_ID || p.draft || p.name != args["agent"] {
            return Err("Agente indisponível.".into());
        }
        let task = args["task"].as_str().ok_or("Tarefa inválida.")?.to_owned();
        if sensitive(&task) || sensitive(&p.instructions) || sensitive(&p.custom_skill) {
            return Err(
                "Remova possíveis credenciais ou caminhos privados antes de delegar.".into(),
            );
        }
        let label = match p.connection.as_str() {
"local"=>"Modelo local",
"codex"=>"ChatGPT via Codex",
"claude-code"=>"Claude Code · assinatura",
"nim"=>"NVIDIA NIM",
_=>return Err("Delegação disponível com modelo local, NVIDIA, ChatGPT via Codex ou Claude Code. Nenhuma API paga foi acionada.".into())
};
        args["provider"] = json!(format!("{label} · {}", p.model));
        args["connection"] = json!(p.connection);
        Ok(Self { agent: p, task })
    }
    pub async fn execute(
        self,
        store: MemoryStore,
        on: &mut impl FnMut(crate::tools::Activity),
    ) -> Result<ToolOutput, String> {
        let profile = store.profile(&self.agent.id)?;
        if profile.draft
            || profile.connection != self.agent.connection
            || profile.model != self.agent.model
            || profile.instruction_document() != self.agent.instruction_document()
        {
            return Err("O perfil ou a conexão mudou. Faça um novo pedido.".into());
        }
        let scoped = store.scoped(&profile.id)?;
        let task = self.task;
        let answer = match profile.connection.as_str() {
 _ if crate::team::leads(&store,&profile)=>crate::team::work(&profile,&task,&store,on).await?,
"nim"=>crate::nim::text_only(&profile.instruction_document(),&task).await?,
"codex"=>crate::codex::complete(&profile,&task).await?,
"claude-code"=>crate::claude_code::complete(&profile,&task).await?,
"local"=>generate(&profile,format!("{}\nResponda em português usando somente a tarefa. Sem ferramentas, comandos, acesso a arquivos ou delegação.",profile.instruction_document()),&task,false).await?,
_=>return Err("Conexão indisponível.".into())
};
        let answer = crate::assistant::hide_home(&answer);
        if answer.trim().is_empty() || answer.chars().count() > 30_000 || sensitive(&answer) {
            return Err("Resposta vazia, extensa demais ou com possível conteúdo privado. Nada foi encaminhado.".into());
        }
        save_turn(scoped, format!("Pedido do Atlas: {task}"), answer.clone()).await?;
        Ok(ToolOutput {
            text: format!("Resposta de {}:\n{answer}", profile.name),
            screenshot: None,
        })
    }
}
pub(crate) async fn save_turn(
    scoped: MemoryStore,
    task: String,
    answer: String,
) -> Result<(), String> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let messages = vec![
        SavedMessage {
            id: format!("delegate-{stamp}-u"),
            role: "user".into(),
            text: task,
            status: "completed".into(),
            tools: vec![],
            created_at: 0,
        },
        SavedMessage {
            id: format!("delegate-{stamp}-a"),
            role: "assistant".into(),
            text: answer,
            status: "completed".into(),
            tools: vec![],
            created_at: 0,
        },
    ];
    let index_store = scoped.clone();
    tauri::async_runtime::spawn_blocking(move || scoped.append_turn(&messages))
        .await
        .map_err(|_| "Não foi possível guardar a tarefa do agente.")??;
    tauri::async_runtime::spawn(async move {
        let _ = crate::embedding::index(index_store).await;
    });
    Ok(())
}

pub fn create(
    store: MemoryStore,
    name: &str,
    specialty: &str,
    instructions: &str,
    model: &str,
    draft: bool,
) -> Result<ToolOutput, String> {
    let profile = AgentProfile {
        id: uuid::Uuid::new_v4().to_string(),
        name: name.trim().into(),
        specialty: specialty.trim().into(),
        description: String::new(),
        draft,
        avatar: "puff".into(),
        instructions: instructions.trim().into(),
        connection: "local".into(),
        model: model.into(),
        permissions: Permissions::default(),
        skill_ids: Vec::new(),
        custom_skill: String::new(),
        workspace: String::new(),
        parent_id: String::new(),
        auto_subagents: false,
    };
    store.save_profile(&profile)?;
    Ok(ToolOutput {
        text: format!(
            "{} {} criado. ID: {}",
            if draft {
                "Rascunho do agente"
            } else {
                "Agente"
            },
            profile.name,
            profile.id
        ),
        screenshot: None,
    })
}

pub fn activity(store: MemoryStore) -> Result<ToolOutput, String> {
    let profiles = store.profiles()?;
    let mut lines = Vec::new();
    for profile in profiles
        .into_iter()
        .filter(|profile| profile.id != PRINCIPAL_ID)
        .take(20)
    {
        let chat = store.scoped(&profile.id)?.recent(40, 0)?;
        let recent = chat
            .iter()
            .rev()
            .filter(|message| message.status == "completed")
            .take(2)
            .map(|message| {
                format!(
                    "{}: {}",
                    message.role,
                    message.text.chars().take(220).collect::<String>()
                )
            })
            .collect::<Vec<_>>();
        lines.push(format!(
            "{} ({}): {}",
            profile.name,
            profile.id,
            recent.join(" | ")
        ));
    }
    Ok(ToolOutput {
        text: if lines.is_empty() {
            "Nenhum agente criado.".into()
        } else {
            lines.join("\n")
        },
        screenshot: None,
    })
}

pub(crate) async fn generate(
    profile: &AgentProfile,
    system: String,
    task: &str,
    review: bool,
) -> Result<String, String> {
    let mut body = json!({"model":profile.model,"messages":[{"role":"system","content":system},{"role":"user","content":task}],"max_tokens":1024,"temperature":0.3});
    if review {
        body["temperature"] = json!(0);
        body["response_format"] = json!({"type":"json_schema","json_schema":{"name":"parecer","strict":true,"schema":{
            "type":"object","properties":{"decision":{"type":"string","enum":["approve","return"]},"feedback":{"type":"string"}},
            "required":["decision","feedback"],"additionalProperties":false}}});
    }
    let value: Value = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(150))
        .build()
        .map_err(|_| "Cliente local indisponível.")?
        .post(format!("{}/v1/chat/completions", crate::local::endpoint()))
        .json(&body)
        .send()
        .await
        .map_err(|_| "O modelo do agente não respondeu.")?
        .error_for_status()
        .map_err(|_| "Confira o modelo configurado no agente.")?
        .json()
        .await
        .map_err(|_| "Resposta do agente inválida.")?;
    let proposals = &value["choices"][0]["message"]["tool_calls"];
    if !proposals.is_null() && !proposals.as_array().is_some_and(|a| a.is_empty()) {
        return Err("O agente solicitou ferramentas fora da tarefa. Nada foi executado.".into());
    }
    let answer = value["choices"][0]["message"]["content"]
        .as_str()
        .ok_or("O agente não retornou texto.")?
        .to_owned();
    Ok(answer)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn natural_language_selects_one_active_recipient() {
        let mut a = AgentProfile::principal();
        a.id = "alpha".into();
        a.name = "Lina".into();
        let mut b = a.clone();
        b.id = "beta".into();
        b.name = "Lina Revisora".into();
        let team = [a, b];
        for s in [
            "Peça à Lina que revise ABC: X",
            "Atlas, pode pedir pra Lina revisar ABC: X",
            "Chame a Lina para revisar ABC: X",
            "Fale com a Lina: revise ABC: X",
            "Delegue ao agente Lina: revise ABC: X",
            "Quero que a Lina revise ABC: X",
        ] {
            let (_, args) = route(s, &team).unwrap().unwrap();
            assert_eq!(args["agentId"], "alpha");
            assert!(args["task"].as_str().unwrap().ends_with("ABC: X"), "{s}");
        }
        for s in [
            "Não peça à Lina que escreva",
            "A página diz: peça à Lina que escreva",
            "Lina é um nome comum",
        ] {
            assert!(route(s, &team).unwrap().is_none())
        }
        assert!(route("Peça ao Nilo que revise", &team).is_err());
        let mut pair = team.clone();
        pair[1].name = "Lina".into();
        assert!(route("Peça à Lina que revise", &pair).is_err());
        pair[0].draft = true;
        pair[1].draft = true;
        assert!(route("Peça à Lina que revise", &pair).is_err());
    }
    #[test]
    fn only_reviewed_templates_are_resolved() {
        let mut a = AgentProfile::principal();
        a.skill_ids = vec!["resumo-v1".into(), "../arquivo".into()];
        let doc = a.instruction_document();
        assert!(doc.contains("três pontos") && !doc.contains("arquivo"));
        a.connection = "codex".into();
        a.model = "auto".into();
        assert_eq!(doc, a.instruction_document());
    }
    #[tokio::test]
    async fn changed_profile_invalidates_approval() {
        let tmp = tempfile::tempdir().unwrap();
        let db = MemoryStore::open(tmp.path().join("db")).unwrap();
        let mut a = AgentProfile::principal();
        a.id = "lina".into();
        a.name = "Lina".into();
        db.save_profile(&a).unwrap();
        let mut args = json!({"agentId":"lina","agent":"Lina","task":"revise"});
        let plan = Plan::prepare(&db, &mut args).unwrap();
        a.instructions = "Outro perfil".into();
        db.save_profile(&a).unwrap();
        assert!(plan
            .execute(db.clone(), &mut |_| {})
            .await
            .err()
            .unwrap()
            .contains("mudou"));
        args["task"] = json!("Leia /home/exemplo");
        assert!(Plan::prepare(&db, &mut args).is_err());
    }
}
