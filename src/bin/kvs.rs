use clap::{Parser, Subcommand};
use kvs::{KvError, KvStore, Result};
use std::{env::current_dir, process::exit};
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

fn main() -> Result<()> {
    let cli = Cli::parse();
    let mut store = KvStore::open(current_dir()?)?;

    match cli.command {
        Commands::Set { key, value } => {
            store.set(key, value)?;
        }
        Commands::Get { key } => {
            if let Some(value) = store.get(key)? {
                println!("{}", value);
            } else {
                println!("Key not found");
            }
        }
        Commands::Rm { key } => match store.remove(key) {
            Ok(()) => {}
            Err(KvError::KeyNotFound) => {
                print!("Key not found");
                exit(1);
            }
            Err(e) => return Err(e),
        },
    }
    Ok(())
}
