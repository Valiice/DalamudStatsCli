mod cache;
mod git;
mod models;
mod table;
mod tui;

use models::{HistoryCache, Plugin};
use std::collections::HashSet;
use std::io;

fn main() {
    if let Err(e) = run() {
        eprintln!("Error: {e}");
    }
    println!("\nPress Enter to exit...");
    let _ = io::stdin().read_line(&mut String::new());
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    // Phase 1: Fetch and display current stats table
    let url = "https://raw.githubusercontent.com/Valiice/DalamudPluginRepo/master/repo.json";
    let plugins: Vec<Plugin> = reqwest::blocking::get(url)?.json::<Vec<Plugin>>()?;
    table::print_stats_table(&plugins);

    // Phase 2: Get repo path and commit list
    let repo_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| r"B:\Downloads\Coding\CSharp\DalamudPluginRepo".to_string());

    println!("\nCollecting git history from {repo_path}...");

    let commits = git::get_commit_list(&repo_path)?;
    if commits.is_empty() {
        println!("No history data found. Skipping chart.");
        return Ok(());
    }

    let cache = cache::load_cache();

    // Find where to resume from
    let start_index = if cache.last_commit_hash.is_empty() {
        0
    } else {
        commits
            .iter()
            .position(|(hash, _)| *hash == cache.last_commit_hash)
            .map(|pos| pos + 1)
            .unwrap_or(0) // hash not found — reprocess all
    };

    // If cache hash not found, start fresh; otherwise keep cached data
    let cache = if start_index == 0 && !cache.last_commit_hash.is_empty() {
        HistoryCache::default()
    } else {
        cache
    };

    let current_names: HashSet<String> = plugins.iter().map(|p| p.name.clone()).collect();

    // Phase 3: Enter TUI with loading + chart
    tui::run_tui(&repo_path, commits, start_index, cache, &current_names)?;
    Ok(())
}
