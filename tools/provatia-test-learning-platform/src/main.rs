//! Runs the test learning platform in its own process, for tests that drive a
//! browser. It prints the values the tool registers the learning platform with,
//! then serves until interrupted.

use std::net::SocketAddr;
use std::process::ExitCode;

use clap::Parser;
use provatia_test_learning_platform::{TestLearningPlatform, Tool};
use reqwest::Url;

#[derive(Debug, Parser)]
#[command(about = "A learning platform for the tests of the Provatia LTI tool")]
struct Cli {
    /// The address to listen on.
    #[arg(long, default_value = "127.0.0.1:7300")]
    listen: SocketAddr,
    /// The client identifier the learning platform assigns to the tool.
    #[arg(long)]
    client_id: String,
    /// The deployment of the tool on the learning platform.
    #[arg(long)]
    deployment_id: String,
    /// The tool's login initiation endpoint.
    #[arg(long)]
    login_url: Url,
    /// The tool's launch endpoint, its target link URI and redirect URI.
    #[arg(long)]
    launch_url: Url,
    /// The URL of the tool's key set.
    #[arg(long)]
    key_set_url: Url,
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let tool = Tool {
        client_id: cli.client_id,
        deployment_id: cli.deployment_id,
        login_url: cli.login_url,
        launch_url: cli.launch_url,
        key_set_url: cli.key_set_url,
    };
    let started = match tokio::net::TcpListener::bind(cli.listen).await {
        Ok(listener) => TestLearningPlatform::start(listener, tool).await,
        Err(error) => Err(error),
    };
    let platform = match started {
        Ok(platform) => platform,
        Err(error) => {
            eprintln!("cannot listen on {}: {error}", cli.listen);
            return ExitCode::FAILURE;
        }
    };
    println!("issuer: {}", platform.issuer());
    println!("key set URL: {}", platform.key_set_url());
    println!("authorisation URL: {}", platform.authorization_url());
    println!("token URL: {}", platform.token_url());
    match tokio::signal::ctrl_c().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("cannot wait for an interrupt: {error}");
            ExitCode::FAILURE
        }
    }
}
