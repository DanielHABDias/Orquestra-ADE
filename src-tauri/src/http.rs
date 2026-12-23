// Um cliente HTTP por destino. Ele mantém a conexão aberta, então as etapas seguintes de uma
// tarefa não repetem a negociação de rede nem a leitura dos certificados.
use reqwest::Client;
use std::sync::OnceLock;

pub(crate) type Shared = OnceLock<Client>;

pub(crate) fn shared(slot: &'static Shared, make: impl FnOnce() -> Client) -> Client {
    // Each test has its own runtime, and a connection cannot outlive the one that opened it.
    if cfg!(test) {
        return make();
    }
    slot.get_or_init(make).clone()
}
