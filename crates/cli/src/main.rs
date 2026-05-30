mod commands;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "tsdb-cli")]
#[command(author, version, about = "High-performance time-series database CLI")]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    #[arg(long, default_value = "http://localhost:8080")]
    server: String,
}

#[derive(Subcommand)]
enum Commands {
    Query {
        query: String,

        #[arg(long)]
        start: Option<i64>,

        #[arg(long)]
        end: Option<i64>,

        #[arg(long, default_value_t = 15_000)]
        step: i64,

        #[arg(long)]
        time: Option<i64>,

        #[arg(long)]
        timeout: Option<u64>,
    },

    Import {
        #[arg(short, long)]
        file: String,

        #[arg(short, long, default_value = "otlp")]
        format: String,

        #[arg(long, default_value_t = 1000)]
        batch_size: usize,
    },

    Cluster {
        #[command(subcommand)]
        action: ClusterAction,
    },

    Status {},

    Benchmark {
        #[arg(long, default_value_t = 10000)]
        samples: usize,

        #[arg(long, default_value_t = 100)]
        series: usize,

        #[arg(long, default_value_t = 10)]
        duration_secs: u64,
    },
}

#[derive(Subcommand)]
enum ClusterAction {
    Info {},

    Nodes {},

    Shards {},

    AddNode {
        #[arg(long)]
        node_id: String,

        #[arg(long)]
        address: String,
    },

    RemoveNode {
        #[arg(long)]
        node_id: String,
    },
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Query {
            query,
            start,
            end,
            step,
            time,
            timeout,
        } => {
            commands::query::execute(
                &cli.server,
                query,
                start,
                end,
                step,
                time,
                timeout,
            )
            .await;
        }
        Commands::Import {
            file,
            format,
            batch_size,
        } => {
            commands::import::execute(&cli.server, &file, &format, batch_size).await;
        }
        Commands::Cluster { action } => match action {
            ClusterAction::Info {} => commands::cluster::info(&cli.server).await,
            ClusterAction::Nodes {} => commands::cluster::nodes(&cli.server).await,
            ClusterAction::Shards {} => commands::cluster::shards(&cli.server).await,
            ClusterAction::AddNode { node_id, address } => {
                commands::cluster::add_node(&cli.server, &node_id, &address).await
            }
            ClusterAction::RemoveNode { node_id } => {
                commands::cluster::remove_node(&cli.server, &node_id).await
            }
        },
        Commands::Status {} => {
            commands::status::execute(&cli.server).await;
        }
        Commands::Benchmark {
            samples,
            series,
            duration_secs,
        } => {
            commands::benchmark::execute(samples, series, duration_secs).await;
        }
    }
}
