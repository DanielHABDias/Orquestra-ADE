// Esconde segredos do que sai do computador. Adaptado do OpenUltron 655b514d
// (server/ultron_safety.py, redact, Apache-2.0), com termos em português.
use regex::Regex;
use std::sync::LazyLock;

const HIDDEN: &str = "[oculto]";

static KEYS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?s)-----BEGIN [A-Z ]*PRIVATE KEY-----.*?(?:-----END [A-Z ]*PRIVATE KEY-----|$)|\b(?:sk|rk|pk)-[A-Za-z0-9_-]{16,}|\bnvapi-[A-Za-z0-9_-]{8,}|\b(?:gh[pous]|github_pat)_[A-Za-z0-9_]{16,}|\bAKIA[0-9A-Z]{16}\b|\bAIza[0-9A-Za-z_-]{35}|\bxox[abpr]-[A-Za-z0-9-]{10,}|\b\d{8,10}:AA[A-Za-z0-9_-]{30,}|\beyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}|(?i:\bbearer\s+)[A-Za-z0-9._~+/=-]{12,}",
    )
    .unwrap()
});
static LABELLED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(senha|password|passcode|passwd|pwd|pin|cvv|cvc|secret|token|api[ _-]?key|chave de api|access[ _-]?token|auth[ _-]?token)\s*(?:é|is|:|=)\s*\S+").unwrap()
});
static CODES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(c[óo]digo de (?:verifica[çc][ãa]o|seguran[çc]a|acesso|confirma[çc][ãa]o|login|uso [úu]nico)|verification code|security code|login code|one[- ]time (?:code|password)|otp)([^.\n\d]{0,40}?)\b\d{3}[ -]?\d{1,5}\b").unwrap()
});
static CARDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:\d[ -]?){12,18}\d\b").unwrap());

fn card(digits: &str) -> bool {
    let digits: Vec<u32> = digits.chars().filter_map(|c| c.to_digit(10)).collect();
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, d)| match (i % 2, d * 2) {
            (0, _) => *d,
            (_, n) if n > 9 => n - 9,
            (_, n) => n,
        })
        .sum();
    (13..=19).contains(&digits.len()) && digits.iter().any(|d| *d > 0) && sum % 10 == 0
}

/// By pattern, so an unusual format can still pass. Pictures are not covered.
pub fn redact(text: &str) -> String {
    let text = KEYS.replace_all(text, HIDDEN);
    let text = LABELLED.replace_all(&text, format!("$1 {HIDDEN}"));
    let text = CODES.replace_all(&text, format!("$1$2{HIDDEN}"));
    CARDS
        .replace_all(&text, |found: &regex::Captures| {
            if card(&found[0]) {
                HIDDEN.to_owned()
            } else {
                found[0].to_owned()
            }
        })
        .into_owned()
}

#[test]
fn hides_secrets_and_keeps_the_rest() {
    let text = redact("Wi-Fi da sala\nSenha: gato123\nSeu código de verificação é 482 913.\nCartão 4111 1111 1111 1111, pedido 4111 1111 1111 1112\nchave nvapi-abcdefghijk1234");
    for secret in ["gato123", "482 913", "1111 1111 1111 1111", "nvapi-"] {
        assert!(!text.contains(secret), "{text}");
    }
    assert!(text.contains("Wi-Fi da sala") && text.contains("1111 1112"));
    assert!(!crate::delegate::sensitive(&text));
    let plain = "Reunião às 10h na sala 4821. Código postal 30130-000. Token de presença.";
    assert_eq!(redact(plain), plain);
}
