//! Bridge between a Java 26.3 client and a Bedrock server: a localhost Java server in front of an
//! acacia bot. See docs/DESIGN.md.

mod args;
mod bedrock;
pub mod events;
pub mod java;

pub use args::Args;

use anyhow::Context;
use tokio::net::TcpListener;

pub async fn run(args: Args) -> anyhow::Result<()> {
    let bot = bedrock::connect(&args).await?;
    let listener = TcpListener::bind(args.listen).await.context("binding the Java listener")?;
    events::listening(listener.local_addr()?.port());
    java::serve(&listener, bot).await
}
