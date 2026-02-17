use crate::models::{GitHubCommit, Plugin, PluginHistory};
use reqwest::blocking::Client;
use std::collections::{HashMap, HashSet};

const COMMITS_API: &str =
    "https://api.github.com/repos/Valiice/DalamudPluginRepo/commits?path=repo.json&per_page=100";
const RAW_BASE: &str = "https://raw.githubusercontent.com/Valiice/DalamudPluginRepo";

pub fn get_commit_list(client: &Client) -> Result<Vec<(String, f64)>, Box<dyn std::error::Error>> {
    let mut commits: Vec<(String, f64)> = Vec::new();
    let mut url = COMMITS_API.to_string();

    loop {
        let response = client.get(&url).send()?;

        if !response.status().is_success() {
            return Err(format!("GitHub API returned {}", response.status()).into());
        }

        let next_url = extract_next_url(response.headers());
        let page: Vec<GitHubCommit> = response.json()?;

        for gc in page {
            let ts = parse_github_date(&gc.commit.committer.date)?;
            commits.push((gc.sha, ts));
        }

        match next_url {
            Some(u) => url = u,
            None => break,
        }
    }

    // API returns newest-first; we need chronological order
    commits.reverse();
    Ok(commits)
}

pub fn process_commit(
    client: &Client,
    hash: &str,
    timestamp: f64,
    plugin_data: &mut HashMap<String, Vec<(f64, f64)>>,
    total_data: &mut Vec<(f64, f64)>,
) {
    let url = format!("{RAW_BASE}/{hash}/repo.json");
    let Ok(resp) = client.get(&url).send() else {
        return;
    };
    if !resp.status().is_success() {
        return;
    }
    let Ok(plugins) = resp.json::<Vec<Plugin>>() else {
        return;
    };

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

fn extract_next_url(headers: &reqwest::header::HeaderMap) -> Option<String> {
    let link = headers.get("link")?.to_str().ok()?;
    for part in link.split(',') {
        let part = part.trim();
        if part.ends_with("rel=\"next\"") {
            let url = part.split('>').next()?.trim_start_matches('<');
            return Some(url.to_string());
        }
    }
    None
}

fn parse_github_date(date: &str) -> Result<f64, Box<dyn std::error::Error>> {
    let dt = chrono::DateTime::parse_from_rfc3339(date)?;
    Ok(dt.timestamp() as f64)
}
