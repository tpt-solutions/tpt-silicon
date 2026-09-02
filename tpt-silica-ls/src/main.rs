use tower_lsp::{LspService, Server};
use tpt_silica_ls::Backend;

#[tokio::main]
async fn main() {
    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();

    let (service, messages) = LspService::new(Backend::new);
    Server::new(stdin, stdout, messages).serve(service).await;
}
