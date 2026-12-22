use crate::tools::{public_page, ToolOutput};
use reqwest::Url;
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Deserialize)]
struct Item {
    title: String,
    #[serde(alias = "link")]
    url: String,
    #[serde(default, alias = "description")]
    content: String,
}

#[derive(Deserialize)]
struct Feed {
    channel: Channel,
}

#[derive(Deserialize)]
struct Channel {
    #[serde(rename = "item", default)]
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Wikipedia {
    query: WikiResults,
}

#[derive(Deserialize)]
struct WikiResults {
    search: Vec<WikiItem>,
}

#[derive(Deserialize)]
struct WikiItem {
    title: String,
    pageid: u64,
    snippet: String,
}

pub(crate) fn requested_query(prompt: &str) -> Option<&str> {
    let prompt = prompt.trim();
    let lower = prompt.to_lowercase();
    let prefix = ["pesquise ", "busque na internet ", "procure na internet "]
        .into_iter()
        .find(|prefix| lower.starts_with(prefix));
    let query = if let Some(prefix) = prefix {
        prompt[prefix.len()..].trim()
    } else if lower.starts_with("descreva ") && lower.ends_with(" sem spoilers") {
        prompt["descreva ".len()..prompt.len() - " sem spoilers".len()].trim()
    } else if natural_candidate(prompt)
        && ([
            "hoje",
            "agora",
            "ontem",
            "amanhã",
            "atual",
            "últim",
            "ultim",
            "recente",
            "lançamento",
            "estreia",
            "estreou",
            "lançou",
            "notícias",
            "noticias",
            "previsão",
            "cotação",
            "placar",
            "preço",
            "quanto custa",
            "quando sai",
            "quando chega",
            "quem ganhou",
            "quem venceu",
            "sem spoiler",
            "novidades",
            "em cartaz",
            "mais novo",
            "mais nova",
            "onde assistir",
            "que horas",
            "resultado do jogo",
            "dólar",
            "tempo em",
            "clima em",
        ]
        .iter()
        .any(|term| lower.contains(term))
            || [
                "quem é ",
                "quem foi ",
                "quando foi ",
                "quando será ",
                "onde fica ",
                "o que aconteceu ",
                "quais são as novidades ",
                "me fale sobre ",
                "me fala sobre ",
            ]
            .iter()
            .any(|start| lower.starts_with(start)))
    {
        let subject = prompt.trim_end_matches('?').trim();
        let prefix = [
            "quando estreia ",
            "quando estreou ",
            "quando sai ",
            "quando chega ",
            "qual é a versão atual do ",
            "qual a versão atual do ",
            "qual é a última versão do ",
            "me fale sobre ",
            "me fala sobre ",
            "quem é ",
            "quem foi ",
            "onde fica ",
            "quanto custa ",
        ]
        .into_iter()
        .find(|prefix| lower.starts_with(prefix));
        prefix
            .and_then(|prefix| subject.get(prefix.len()..))
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .unwrap_or(subject)
    } else {
        return None;
    };
    (!query.is_empty() && query.chars().count() <= 240 && !query.contains('\n')).then_some(query)
}

pub fn natural_candidate(prompt: &str) -> bool {
    let text = prompt.trim().to_lowercase();
    let words = format!(" {} ", text.replace(|c: char| !c.is_alphanumeric(), " "));
    !text.is_empty()
        && text.chars().count() <= 200
        && !text.contains(['@', '/', '\\', '\n', '=', '`'])
        && !text
            .split(|c: char| !c.is_ascii_digit())
            .any(|part| part.len() > 5)
        && ![
            "meu",
            "minha",
            "meus",
            "minhas",
            "nossa",
            "nosso",
            "senha",
            "token",
            "cpf",
            "cnpj",
            "chave",
            "anexo",
            "arquivo",
            "pasta",
            "agente",
            "agentes",
            "computador",
            "janela",
            "janelas",
            "prodemge",
            "sisap",
            "sysadp",
            "fipa",
            "privado",
            "confidencial",
            "memória",
            "código",
            "conversa",
            "você",
            "voce",
        ]
        .iter()
        .any(|w| words.contains(&format!(" {w} ")))
        && ![
            "crie ",
            "escreva ",
            "abra ",
            "resuma ",
            "leia ",
            "traduza ",
            "liste ",
            "salve ",
            "peça ",
            "delegue ",
            "não pesquise",
            "não busque",
            "sem pesquisar",
        ]
        .iter()
        .any(|w| text.starts_with(w))
        && !text.contains("sem internet")
        && !text.contains("não pesquise")
}
pub fn supported(answer: &str, evidence: &str) -> bool {
    // Exclude URLs and citation indices. They often contain unrelated dates or IDs.
    let text = evidence
        .lines()
        .filter(|line| !line.starts_with("https://"))
        .map(|line| line.split_once("] ").map_or(line, |(_, v)| v))
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let numbers = |s: &str| {
        s.split(|c: char| !c.is_ascii_digit())
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let facts = numbers(&text);
    let answer = answer.to_lowercase();
    if answer.contains("http://") || answer.contains("https://") {
        return false;
    }
    for month in [
        "janeiro",
        "fevereiro",
        "março",
        "abril",
        "maio",
        "junho",
        "julho",
        "agosto",
        "setembro",
        "outubro",
        "novembro",
        "dezembro",
    ] {
        if answer.contains(month) && !text.contains(month) {
            return false;
        }
    }
    numbers(&answer).iter().all(|n| facts.contains(n))
}
pub fn unavailable(text: &str) -> bool {
    let lower = text.to_lowercase();
    [
        "não tenho acesso",
        "não consigo acessar",
        "não posso acessar",
        "não tenho informações",
        "não possuo acesso",
        "não posso pesquisar",
        "não sei",
        "não consigo pesquisar",
        "não tenho como verificar",
        "não posso navegar",
        "não consigo consultar",
        "sem acesso à internet",
    ]
    .iter()
    .any(|s| lower.contains(s))
}

async fn bing(query: &str) -> Option<Vec<Item>> {
    let mut url = Url::parse("https://www.bing.com/search").unwrap();
    url.query_pairs_mut()
        .append_pair("format", "rss")
        .append_pair("q", query);
    let body = public_page(url).await.ok()?;
    Some(quick_xml::de::from_str::<Feed>(&body).ok()?.channel.items)
}

async fn wikipedia(query: &str) -> Option<Vec<Item>> {
    let mut url = Url::parse("https://pt.wikipedia.org/w/api.php").unwrap();
    url.query_pairs_mut().extend_pairs([
        ("action", "query"),
        ("list", "search"),
        ("format", "json"),
        ("srlimit", "4"),
        ("srsearch", query),
    ]);
    let body = public_page(url).await.ok()?;
    let response: Wikipedia = serde_json::from_str(&body).ok()?;
    Some(
        response
            .query
            .search
            .into_iter()
            .map(|item| Item {
                title: item.title,
                url: format!("https://pt.wikipedia.org/?curid={}", item.pageid),
                content: item.snippet,
            })
            .collect(),
    )
}

fn excerpt(input: &str, max: usize) -> String {
    scraper::Html::parse_fragment(input)
        .root_element()
        .text()
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max)
        .collect()
}

fn sources(items: Vec<Item>) -> Vec<String> {
    let mut seen = HashSet::new();
    items
        .into_iter()
        .filter(|item| {
            !item.title.trim().is_empty()
                && Url::parse(&item.url).is_ok_and(|url| {
                    url.scheme() == "https"
                        && url.username().is_empty()
                        && url.password().is_none()
                        && url.port_or_known_default() == Some(443)
                })
                && seen.insert(item.url.clone())
        })
        .take(6)
        .enumerate()
        .map(|(index, item)| {
            format!(
                "[{}] {}\n{}\n{}",
                index + 1,
                excerpt(&item.title, 120),
                item.url,
                excerpt(&item.content, 260)
            )
        })
        .collect()
}

pub(crate) async fn search(query: &str) -> Result<ToolOutput, String> {
    let query = query.trim();
    if query.is_empty() || query.chars().count() > 240 || query.contains('\n') {
        return Err("Use uma consulta pública de até 240 caracteres em uma linha.".into());
    }
    let mut items = bing(query).await.unwrap_or_default();
    let lower = query.to_lowercase();
    let terms = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|term| {
            term.len() >= 4
                && ![
                    "qual",
                    "como",
                    "quando",
                    "hoje",
                    "mais",
                    "atual",
                    "onde",
                    "para",
                    "agora",
                    "sobre",
                    "está",
                    "esta",
                    "versão",
                    "última",
                    "preço",
                    "notícias",
                    "tempo",
                    "previsão",
                ]
                .contains(term)
        })
        .collect::<Vec<_>>();
    if !terms.is_empty() {
        items.retain(|item| {
            let body = format!("{} {}", item.title, item.content).to_lowercase();
            terms.iter().any(|t| body.contains(t))
        });
    }
    let mut results = sources(items);
    if results.is_empty() {
        results = sources(wikipedia(query).await.unwrap_or_default());
    }
    if results.is_empty() {
        return Err(
            "A pesquisa não retornou fontes. Tente outra consulta ou cole um link público.".into(),
        );
    }
    Ok(ToolOutput {
        text: results.join("\n\n"),
        screenshot: None,
    })
}

#[derive(Clone, Copy)]
pub(crate) enum Verification {
    Release(&'static str, &'static str),
    Movie(bool),
}

pub(crate) fn verification(prompt: &str, query: &str) -> Option<Verification> {
    let lower = prompt.to_lowercase();
    if lower.contains("versão") || lower.contains("versao") {
        for (product, repo) in [
            ("Rust", "rust-lang/rust"),
            ("Deno", "denoland/deno"),
            ("Node.js", "nodejs/node"),
            ("Go", "golang/go"),
        ] {
            if query.eq_ignore_ascii_case(product) {
                return Some(Verification::Release(product, repo));
            }
        }
    }
    if lower.contains("estreia") || lower.contains("estreou") || lower.contains("sem spoiler") {
        return Some(Verification::Movie(
            lower.contains("estreia") || lower.contains("estreou"),
        ));
    }
    None
}
impl Verification {
    pub(crate) fn destination(self) -> &'static str {
        match self {
            Self::Release("Rust", _) => "GitHub oficial do Rust e blog.rust-lang.org",
            Self::Release(_, _) => "Repositório oficial no GitHub",
            Self::Movie(_) => "Bing e páginas de cinema da Ingresso.com",
        }
    }
    pub(crate) async fn read(self, query: &str) -> Result<ToolOutput, String> {
        let result = tokio::time::timeout(std::time::Duration::from_secs(24), async {
            match self {
                Self::Release(product, repo) => release(product, repo).await,
                Self::Movie(date) => movie(query, date).await,
            }
        })
        .await
        .ok()
        .flatten()
        .ok_or("Não encontrei evidência suficiente nas fontes disponíveis.")?;
        Ok(ToolOutput {
            text: result,
            screenshot: None,
        })
    }
}

async fn release(product: &str, repo: &str) -> Option<String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let data = public_page(Url::parse(&url).ok()?).await.ok()?;
    let doc: serde_json::Value = serde_json::from_str(&data).ok()?;
    if doc["prerelease"] != false || doc["draft"] != false {
        return None;
    }
    let v = doc["tag_name"].as_str()?.trim_start_matches('v');
    if v.split('.').count() != 3 || !v.split('.').all(|n| n.parse::<u32>().is_ok()) {
        return None;
    }
    let mut links = url;
    if product == "Rust" {
        let blog = "https://blog.rust-lang.org/releases/";
        let body = public_page(Url::parse(blog).ok()?).await.ok()?;
        let page = scraper::Html::parse_document(&body);
        let selector = scraper::Selector::parse("a").ok()?;
        let latest = page.select(&selector).find_map(|a| {
            a.text()
                .collect::<String>()
                .trim()
                .strip_prefix("Announcing Rust ")
                .map(str::to_owned)
        })?;
        if latest != v {
            return None;
        }
        links = format!("{blog}\n{links}");
    }
    Some(format!("A versão estável mais recente de {product} indicada pelo projeto é {v}.\n\nFontes consultadas\n{links}"))
}

fn cinema_url(raw: &str, prefix: &str) -> Option<Url> {
    let base = Url::parse("https://www.ingresso.com/").ok()?;
    let url = base.join(raw).ok()?;
    let slug = url.path().strip_prefix(prefix)?;
    (url.origin() == base.origin()
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && !slug.is_empty()
        && slug.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
    .then_some(url)
}

fn article_info(body: &str) -> Option<(Url, Vec<String>)> {
    let page = scraper::Html::parse_document(body);
    let links = scraper::Selector::parse("a[href]").ok()?;
    let paragraphs = scraper::Selector::parse("p").ok()?;
    let mut films = page
        .select(&links)
        .filter_map(|a| cinema_url(a.value().attr("href")?, "/filme/"));
    let film = films.next()?;
    if films.any(|other| other != film) {
        return None;
    }
    let lines = page
        .select(&paragraphs)
        .map(|p| {
            p.text()
                .collect::<Vec<_>>()
                .join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    Some((film, lines))
}
fn movie_record(body: &str) -> Option<serde_json::Value> {
    let page = scraper::Html::parse_document(body);
    let selector = scraper::Selector::parse("script[type='application/ld+json']").ok()?;
    for node in page.select(&selector) {
        let Ok(doc) = serde_json::from_str::<serde_json::Value>(&node.inner_html()) else {
            continue;
        };
        if let Some(movie) = doc["@graph"]
            .as_array()
            .and_then(|g| g.iter().find(|m| m["@type"] == "Movie"))
        {
            return Some(movie.clone());
        }
    }
    None
}
fn announcement(title: &str, lines: &[String]) -> Option<String> {
    let prefix = format!("“{title}” tem estreia marcada para ");
    let raw = lines.iter().find_map(|line| line.strip_prefix(&prefix))?;
    let parts = raw.split_whitespace().take(5).collect::<Vec<_>>();
    if parts.len() != 5
        || parts[1] != "de"
        || parts[3] != "de"
        || !(1..=31).contains(&parts[0].parse::<u8>().ok()?)
        || ![
            "janeiro",
            "fevereiro",
            "março",
            "abril",
            "maio",
            "junho",
            "julho",
            "agosto",
            "setembro",
            "outubro",
            "novembro",
            "dezembro",
        ]
        .contains(&parts[2])
    {
        return None;
    }
    let year = parts[4].trim_end_matches(['.', ',']).parse::<u16>().ok()?;
    (1900..=2200)
        .contains(&year)
        .then(|| format!("{} de {} de {year}", parts[0], parts[2]))
}
async fn movie(query: &str, date: bool) -> Option<String> {
    let items = bing(query).await?;
    let terms = query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| s.len() > 3 && !["filme", "sobre", "spoilers", "descreva"].contains(s))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    if terms.is_empty() {
        return None;
    }
    let article = items
        .iter()
        .filter(|item| {
            let headline = item.title.to_lowercase();
            terms.iter().all(|word| headline.contains(word))
        })
        .find_map(|item| cinema_url(&item.url, "/noticias/"))?;
    let body = public_page(article.clone()).await.ok()?;
    let (film, lines) = article_info(&body)?;
    let record = movie_record(&public_page(film.clone()).await.ok()?)?;
    let title = record["name"].as_str()?;
    if title.len() > 110 || !terms.iter().any(|word| title.to_lowercase().contains(word)) {
        return None;
    }
    let answer = if date {
        let day = announcement(title, &lines)?;
        format!("A Ingresso.com anunciou a estreia de {title} no Brasil para {day}.")
    } else {
        let genre = record["genre"]
            .as_array()?
            .iter()
            .filter_map(|v| v.as_str())
            .take(3)
            .collect::<Vec<_>>()
            .join(" e ")
            .to_lowercase();
        let director = record["director"]["name"].as_str()?;
        let premise = record["description"]
            .as_str()?
            .split_terminator('.')
            .next()?
            .trim();
        if premise.is_empty() || premise.len() > 320 || genre.is_empty() || director.len() > 100 {
            return None;
        }
        format!("{title} é um filme de {genre} com direção de {director}. {premise}.")
    };
    if answer.contains(['<', '>', '\n']) || answer.contains("://") {
        return None;
    }
    Some(format!("{answer}\n\nFontes consultadas\n{film}\n{article}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_explicit_search() {
        assert_eq!(
            requested_query("Pesquise a versão atual do Rust"),
            Some("a versão atual do Rust")
        );
        assert_eq!(
            requested_query("Descreva Vingadores: Doomsday sem spoilers"),
            Some("Vingadores: Doomsday")
        );
        assert_eq!(requested_query("Resuma meu arquivo"), None);
    }

    #[test]
    fn unsupported_dates_are_rejected() {
        assert_eq!(
            requested_query("Quando estreia Vingadores Doomsday?"),
            Some("Vingadores Doomsday")
        );
        assert!(!supported(
            "17 de dezembro de 2012",
            "[1] Filme (2026)\nhttps://example.org/2012"
        ));
        assert!(supported("Em 2026", "[1] Filme (2026)"));
    }
    #[test]
    fn date_requires_named_movie_and_explicit_release() {
        let lines = vec!["“Exemplo” tem estreia marcada para 16 de abril de 2028.".to_owned()];
        assert_eq!(
            announcement("Exemplo", &lines).as_deref(),
            Some("16 de abril de 2028")
        );
        assert!(announcement("Outro", &lines).is_none());
        assert!(announcement("Exemplo", &["Artigo publicado em 2028".into()]).is_none());
        assert!(cinema_url("https://127.0.0.1/filme/foo", "/filme/").is_none());
        assert!(cinema_url("//example.org/filme/foo", "/filme/").is_none());
    }
    #[test]
    fn natural_questions_and_private_context() {
        for q in [
            "Qual é a versão atual do Rust?",
            "Quando estreia o filme?",
            "Quem ganhou o jogo ontem?",
            "Como está o clima em BH?",
        ] {
            assert!(requested_query(q).is_some());
        }
        for q in [
            "Qual meu saldo hoje?",
            "Resuma o anexo agora",
            "Quanto é dois mais dois?",
            "Qual é a senha atual?",
            "Não pesquise notícias",
            "Abra a calculadora",
            "Quais agentes estão online agora?",
        ] {
            assert!(requested_query(q).is_none());
        }
        assert!(unavailable("Como assistente, não tenho acesso à internet."));
    }
    #[test]
    fn reads_xml_results_as_text() {
        let xml = "<rss><channel><title>Busca</title><item><title>Atlas &amp; Rust</title><link>https://www.rust-lang.org</link><description>Texto público</description></item></channel></rss>";
        let feed: Feed = quick_xml::de::from_str(xml).unwrap();
        let results = sources(feed.channel.items);
        assert!(results[0].contains("Atlas & Rust"));
        assert!(results[0].contains("https://www.rust-lang.org"));
    }
}
