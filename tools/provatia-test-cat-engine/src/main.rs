//! Runs the test CAT engine in its own process, for the documentation
//! check and the tests against a running kernel. It prints its base URL and
//! its token endpoint, then serves until interrupted.

use std::net::SocketAddr;
use std::process::ExitCode;

use clap::Parser;
use provatia_test_cat_engine::{CLIENT_ID, serve};

#[derive(Debug, Parser)]
#[command(about = "A CAT engine for the tests of the Provatia kernel")]
struct Cli {
    /// The address to listen on.
    #[arg(long, default_value = "127.0.0.1:7310")]
    listen: SocketAddr,
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let listener = match tokio::net::TcpListener::bind(cli.listen).await {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("cannot listen on {}: {error}", cli.listen);
            return ExitCode::FAILURE;
        }
    };
    let address = match listener.local_addr() {
        Ok(address) => address,
        Err(error) => {
            eprintln!("cannot read the address listened on: {error}");
            return ExitCode::FAILURE;
        }
    };
    println!("engine URL: http://{address}/");
    println!("token URL: http://{address}/token");
    println!("client: {CLIENT_ID}");
    tokio::select! {
        served = serve(listener) => {
            if let Err(error) = served {
                eprintln!("the engine stopped: {error}");
            }
            ExitCode::FAILURE
        }
        interrupted = tokio::signal::ctrl_c() => match interrupted {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("cannot wait for an interrupt: {error}");
                ExitCode::FAILURE
            }
        },
    }
}
