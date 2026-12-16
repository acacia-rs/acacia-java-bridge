//! Headless Java 26.3 client for bridge smoke tests: logs in, confirms the spawn teleport and prints a
//! summary of the play packets received in the first seconds.
//! Usage: `cargo run -p acacia-java-probe --bin java_probe -- <host:port> [seconds] [walk|dig|die|blast|inv|chest|dim|fight|fx|form]`
//! plus the item and workstation scenarios `items|anvil|enchant|grind|smith|stonecut|loom|cartography`.
//! Entity scenarios: `boats|stand|painting|fall|skulls|hanging|chips` (scripts/ents.rs). `end` goes to the End and
//! back; `PRE_CONSOLE` on tools/smoke.sh moves the bot before the client joins. `form` answers tools/formtest-pack's
//! forms. `walk` holds forward 3 s, then reports the spawn position (the bridge should correct to acacia's).

use std::{net::SocketAddr, time::Duration};

use acacia_java_proto::ids::play::serverbound::MOVE_VEHICLE;
use anyhow::Context;
use tokio::time::{Instant, interval, sleep, sleep_until};

mod commands;
mod effects;
mod frames;
mod handle;
mod join;
mod loading;
mod login;
mod report;
mod ride;
mod scripts;
mod steps;
mod wire;
use handle::Probe;
use scripts::{Script, Step, script};
use steps::put;

enum Event {
    Packet(Option<Result<acacia_java_client::Received, acacia_java_client::Error>>),
    Echo,
    Step,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let addr: SocketAddr = args.next().context("bridge address")?.parse()?;
    let seconds: u64 = args.next().map_or(Ok(5), |s| s.parse())?;
    let scenario = args.next();
    let script: Script = script(scenario.as_deref());

    let mut link = join::join(&addr).await?;
    let mut probe = Probe::new(scripts::drives(scenario.as_deref()), scenario.as_deref() == Some("form"));
    let deadline = sleep(Duration::from_secs(seconds));
    tokio::pin!(deadline);
    let mut script = script.iter().peekable();
    let started = Instant::now();
    let mut echo = interval(Duration::from_millis(50));
    loop {
        let next_step = script.peek().map(|(at, _)| started + Duration::from_secs(*at));
        let event = tokio::select! {
            packet = link.recv() => Event::Packet(packet),
            _ = echo.tick(), if probe.ride.driving() => Event::Echo,
            _ = sleep_until(next_step.unwrap_or(started + Duration::from_secs(seconds))), if next_step.is_some() => Event::Step,
            _ = &mut deadline => break,
        };
        match event {
            Event::Packet(packet) => {
                match packet.context("the connection closed")?? {
                    acacia_java_client::Received::Play(packet) => probe.handle(&link, packet.id, &packet.body)?,
                    acacia_java_client::Received::Configuration(id, _) => println!("reconfiguration frame #{id}"),
                }
            }
            Event::Echo => {
                if let Some(body) = probe.ride.body() {
                    put(&link, MOVE_VEHICLE, &body)?;
                }
            }
            Event::Step => {
                let (at, step) = script.next().unwrap();
                println!("t={at}s {step:?}");
                match step {
                    Step::Report => {
                        report::report_traffic(&probe.play, &probe.sizes, &probe.reported);
                        probe.reported = (probe.play.clone(), probe.sizes.clone());
                        probe.loading.status();
                        probe.ride.status().iter().for_each(|line| println!("{line}"));
                    }
                    step => steps::send(&link, step, &mut probe.aim)?,
                }
            }
        }
    }
    probe.summary();
    Ok(())
}
