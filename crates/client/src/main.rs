//! `client`: drives the booking dialogue, and the scenes built on it.
//!
//! Scenes are subcommands here rather than shell scripts, so Windows and Linux
//! CI run one code path.

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};
use client::{Answering, Traveller, booking_of, connect, key_from_env, run, scene};
use tracing_subscriber::EnvFilter;

mod figures;

#[derive(Parser)]
#[command(
    name = "client",
    about = "Drives a typed booking dialogue over MCP MRTR",
    long_about = "One dialogue, whose phase is a type on both ends of every round.\n\
                  `demo` runs it start to finish; `scene reattach` runs it across two processes."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// One full dialogue, server and client, in this process.
    Demo {
        /// Departure airport.
        #[arg(long, env = "TC_ORIGIN", default_value = "TLL")]
        origin: String,
        /// Decline the quote once, to exercise the contract's back edge.
        #[arg(long, conflicts_with = "refuse")]
        amend: bool,
        /// Refuse the first form once, to exercise the spec's re-ask path.
        #[arg(long)]
        refuse: bool,
    },
    /// The scenes.
    #[command(subcommand)]
    Scene(Scene),
    /// Render the article's figures from the committed compiler output.
    Figures {
        /// Where to write the SVGs.
        #[arg(long, default_value = "docs/figures")]
        out: PathBuf,
    },
}

#[derive(Subcommand)]
enum Scene {
    /// A dialogue continued by a process that did not start it.
    Reattach {
        /// Which half to run. Omit to run the whole scene.
        ///
        /// Hidden because the scene passes it to itself: running one half by
        /// hand is possible but is not the interface.
        #[arg(long, hide = true, requires = "state")]
        role: Option<Half>,
        /// The handover file the two halves share.
        #[arg(long, hide = true)]
        state: Option<PathBuf>,
    },
    /// The official conformance suite against this server, over HTTP.
    Conformance,
    /// The reattach scene, recorded: two app windows, one QR, one booking.
    Video {
        /// Where to write the recording.
        #[arg(long, default_value = "docs/media/reattach.mp4")]
        out: PathBuf,
    },
}

/// One half of the reattach scene.
///
/// A `ValueEnum` rather than a string, in a repository whose whole argument is
/// that a string standing in for a phase is a bug waiting to happen. clap
/// rejects anything else before `main` sees it.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Half {
    /// Opens the dialogue, saves the state, exits.
    First,
    /// Starts a fresh server and finishes a dialogue it never began.
    Second,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn")),
        )
        .compact()
        .init();

    match Cli::parse().command {
        Command::Demo {
            origin,
            amend,
            refuse,
        } => demo(&origin, behaviour(amend, refuse)).await,
        // `role` requires `state`, so clap has already rejected the one
        // combination this match cannot serve.
        Command::Scene(Scene::Reattach { role, state }) => match (role, state) {
            (None, state) => scene::run(state),
            (Some(Half::First), Some(state)) => scene::first(&state).await,
            (Some(Half::Second), Some(state)) => scene::second(&state).await,
            (Some(_), None) => unreachable!("clap enforces --role requires --state"),
        },
        Command::Scene(Scene::Conformance) => scene::conformance(),
        Command::Scene(Scene::Video { out }) => scene::video(&out),
        Command::Figures { out } => figures::render(&out),
    }
}

fn behaviour(amend: bool, refuse: bool) -> Answering {
    match (amend, refuse) {
        (true, _) => Answering::Amends,
        (_, true) => Answering::RefusesOnce,
        _ => Answering::Books,
    }
}

async fn demo(origin: &str, behaviour: Answering) -> Result<()> {
    let traveller = Traveller::new(behaviour);
    let client = connect(traveller.clone(), &key_from_env()).await?;

    println!("── book_trip ────────────────────────────────────────────────────");
    let result = run(&client, origin).await?;
    client.cancel().await.ok();

    for line in traveller.transcript() {
        println!("  {line}");
    }

    let booking = booking_of(&result)?;
    println!();
    println!(
        "  booked        {} for {}.{:02}",
        booking.booking_ref,
        booking.quote_cents / 100,
        booking.quote_cents % 100
    );
    println!();
    println!("  Every round crossed the wire and came back. The phase never did:");
    println!("  it travelled as a tag inside requestState, and became a type again");
    println!("  in exactly one function.");
    Ok(())
}
