mod engine;
mod error;
mod models;

use engine::Engine;
use error::Result;
use std::env;
use std::io;

fn main() -> Result<()> {
    // Initialize logger to see warnings for ignored transactions
    env_logger::init();

    // Get the input file path from command-line arguments
    let file_path = env::args().nth(1).ok_or(error::Error::Usage)?;

    // Create a new transaction engine
    let mut engine = Engine::new();

    // Process the transactions from the specified file
    engine.process_transactions_from_file(&file_path)?;

    // Write the resulting account states to standard output
    let mut writer = csv::Writer::from_writer(io::stdout());
    engine.write_accounts(&mut writer)?;

    Ok(())
}
