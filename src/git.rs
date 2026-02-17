use crate::models::{Plugin, PluginHistory};
use std::collections::{HashMap, HashSet};
use std::process::Command;

pub fn get_commit_list(repo_path: &str) -> Result<Vec<(String, f64)>, Box<dyn std::error::Error>> {
    let output = Command::new("git")
        .args(["log", "--format=%H %at", "--reverse", "--", "repo.json"])
        .current_dir(repo_path)
        .output()?;

    if !output.status.success() {
        return Err(format!(
            "git log failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }

    let log_output = String::from_utf8(output.stdout)?;
    let commits: Vec<(String, f64)> = log_output
        .lines()
        .filter_map(|line| {
            let (hash, ts) = line.split_once(' ')?;
            Some((hash.to_string(), ts.parse().ok()?))
        })
        .collect();

    Ok(commits)
}

pub fn process_commit(
    repo_path: &str,
    hash: &str,
    timestamp: f64,
    plugin_data: &mut HashMap<String, Vec<(f64, f64)>>,
    total_data: &mut Vec<(f64, f64)>,
) {
    let show_output = Command::new("git")
        .args(["show", &format!("{hash}:repo.json")])
        .current_dir(repo_path)
        .output();

    let Ok(show_output) = show_output else {
        return;
    };

    if !show_output.status.success() {
        return;
    }

    if let Ok(plugins) = serde_json::from_slice::<Vec<Plugin>>(&show_output.stdout) {
        let mut total = 0u64;
        for plugin in &plugins {
            plugin_data
                .entry(plugin.name.clone())
                .or_default()
                .push((timestamp, plugin.download_count as f64));
            total += plugin.download_count;
        }
        total_data.push((timestamp, total as f64));
    }
}

pub fn build_histories(
    plugin_data: HashMap<String, Vec<(f64, f64)>>,
    total_data: Vec<(f64, f64)>,
    current_names: &HashSet<String>,
) -> Vec<PluginHistory> {
    let mut histories: Vec<PluginHistory> = plugin_data
        .into_iter()
        .filter(|(name, _)| current_names.contains(name))
        .map(|(name, data)| PluginHistory { name, data })
        .collect();

    // Sort by latest download count descending
    histories.sort_by(|a, b| {
        let a_last = a.data.last().map(|d| d.1).unwrap_or(0.0);
        let b_last = b.data.last().map(|d| d.1).unwrap_or(0.0);
        b_last
            .partial_cmp(&a_last)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    histories.push(PluginHistory {
        name: "TOTAL".to_string(),
        data: total_data,
    });

    histories
}
