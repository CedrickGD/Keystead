//! `keystead-discord`: the Keystead Discord bot (runs in Docker on the NAS).

use std::sync::Arc;

use keystead_discord::bot::{Handler, State, POLL_INTERVAL};
use keystead_discord::config::Config;
use serenity::all::{Client, GatewayIntents};
use tracing::{error, info};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,serenity=warn")),
        )
        .init();

    let config = match Config::from_env() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Konfigurationsfehler / configuration error: {e}");
            std::process::exit(2);
        }
    };
    info!(
        bot_file = %config.bot_file.display(),
        owners = config.owner_ids.len(),
        guild = ?config.guild_id,
        share_ttl_hours = config.share_ttl_hours,
        "starting keystead-discord {}",
        env!("CARGO_PKG_VERSION")
    );
    let token = config.token.clone();
    let state = Arc::new(State::new(config));
    // First read right away so a wrong key or path shows up in the log.
    state.tick();

    let poller = state.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(POLL_INTERVAL);
        loop {
            interval.tick().await;
            poller.tick();
        }
    });

    // Interactions need no gateway intent.
    let mut client = match Client::builder(&token, GatewayIntents::empty())
        .event_handler(Handler { state })
        .await
    {
        Ok(c) => c,
        Err(e) => {
            error!(error = %e, "creating the Discord client failed");
            std::process::exit(1);
        }
    };
    drop(token);

    let shards = client.shard_manager.clone();
    tokio::spawn(async move {
        shutdown_signal().await;
        info!("shutting down");
        shards.shutdown_all().await;
    });

    if let Err(e) = client.start().await {
        error!(error = %e, "Discord connection ended with an error");
        std::process::exit(1);
    }
}

/// Ctrl+C, or SIGTERM (`docker stop`) on Unix.
async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        match signal(SignalKind::terminate()) {
            Ok(mut term) => {
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => {}
                    _ = term.recv() => {}
                }
            }
            Err(_) => {
                let _ = tokio::signal::ctrl_c().await;
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}
