use std::io::Write as _;

#[tokio::main]
async fn main() {
    let code = docforge::cli::run().await;
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    std::process::exit(code);
}
