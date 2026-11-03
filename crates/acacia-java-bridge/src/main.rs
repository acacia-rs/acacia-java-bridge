use acacia_java_bridge::{Args, events, run};
use tracing_subscriber::EnvFilter;

// multi-thread: chunk translation blocks for seconds, and acacia's RakNet driver must keep running meanwhile
#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();
    let result = match Args::parse() {
        Ok(args) => run(args).await,
        Err(e) => Err(e),
    };
    if let Err(e) = result {
        events::error(&format!("{e:#}"));
        std::process::exit(1);
    }
}
