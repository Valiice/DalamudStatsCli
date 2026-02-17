use ratatui::style::Color;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Deserialize, Debug)]
pub struct GitHubCommit {
    pub sha: String,
    pub commit: GitHubCommitDetail,
}

#[derive(Deserialize, Debug)]
pub struct GitHubCommitDetail {
    pub committer: GitHubCommitActor,
}

#[derive(Deserialize, Debug)]
pub struct GitHubCommitActor {
    pub date: String,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "PascalCase")]
pub struct Plugin {
    pub name: String,
    pub internal_name: String,
    pub download_count: u64,
    pub last_update: i64,
}

pub struct PluginHistory {
    pub name: String,
    pub data: Vec<(f64, f64)>,
}

#[derive(Serialize, Deserialize, Default)]
pub struct HistoryCache {
    pub last_commit_hash: String,
    pub plugins: HashMap<String, Vec<(f64, f64)>>,
    pub total: Vec<(f64, f64)>,
}

pub const PLUGIN_COLORS: &[Color] = &[
    Color::Red,
    Color::Green,
    Color::Yellow,
    Color::Blue,
    Color::Magenta,
    Color::Cyan,
    Color::LightRed,
    Color::LightGreen,
    Color::LightYellow,
    Color::LightBlue,
    Color::LightMagenta,
    Color::LightCyan,
];
pub const TOTAL_COLOR: Color = Color::White;
