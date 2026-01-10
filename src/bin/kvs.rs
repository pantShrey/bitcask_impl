use clap::{Parser, Subcommand};
use std::process::exit;
#[derive(Parser)]
#[command(version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Set { key: String, value: String },

    Get { key: String },

    Rm { key: String },
}

fn main() {
    let cli = Cli::parse();

    match &cli.command {
        Commands::Get { key: _ } => {
            eprintln!("unimplemented");
            exit(1);
        }
        Commands::Set { key: _, value: _ } => {
            eprintln!("unimplemented");
            exit(1);
        }
        Commands::Rm { key: _ } => {
            eprintln!("unimplemented");
            exit(1);
        }
    }
}
