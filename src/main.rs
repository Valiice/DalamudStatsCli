use chrono::DateTime;
use comfy_table::presets::UTF8_FULL;
use comfy_table::{Attribute, Cell, Color as ComfyColor, ContentArrangement, Table};
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Frame, Terminal,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    symbols,
    text::{Line, Span},
    widgets::{Axis, Block, Borders, Chart, Dataset, Gauge, GraphType, Paragraph},
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io;
use std::process::Command;

#[derive(Deserialize, Debug)]
#[serde(rename_all = "PascalCase")]
struct Plugin {
    name: String,
    internal_name: String,
    download_count: u64,
    last_update: i64,
}

struct PluginHistory {
    name: String,
    data: Vec<(f64, f64)>,
}

#[derive(Serialize, Deserialize, Default)]
struct HistoryCache {
    last_commit_hash: String,
    plugins: HashMap<String, Vec<(f64, f64)>>,
    total: Vec<(f64, f64)>,
}

const COLORS: &[Color] = &[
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
    Color::White,
];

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
    print_stats_table(&plugins);

    // Phase 2: Get repo path and commit list
    let repo_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| r"B:\Downloads\Coding\CSharp\DalamudPluginRepo".to_string());

    println!("\nCollecting git history from {repo_path}...");

    let commits = get_commit_list(&repo_path)?;
    if commits.is_empty() {
        println!("No history data found. Skipping chart.");
        return Ok(());
    }

    let cache = load_cache();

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

    // Phase 3: Enter TUI with loading + chart
    run_tui(&repo_path, commits, start_index, cache)?;
    Ok(())
}

fn print_stats_table(plugins: &[Plugin]) {
    let mut table = Table::new();
    table
        .load_preset(UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_header(vec![
            Cell::new("Plugin Name")
                .add_attribute(Attribute::Bold)
                .fg(ComfyColor::Green),
            Cell::new("Internal Name").add_attribute(Attribute::Bold),
            Cell::new("Downloads")
                .add_attribute(Attribute::Bold)
                .fg(ComfyColor::Cyan),
            Cell::new("Last Update")
                .add_attribute(Attribute::Bold)
                .fg(ComfyColor::Yellow),
        ]);

    let mut total_downloads = 0;

    for plugin in plugins {
        total_downloads += plugin.download_count;
        let dt = DateTime::from_timestamp(plugin.last_update, 0).unwrap_or_default();
        let formatted_date = dt.format("%Y-%m-%d %H:%M:%S").to_string();

        table.add_row(vec![
            Cell::new(&plugin.name),
            Cell::new(&plugin.internal_name),
            Cell::new(plugin.download_count),
            Cell::new(formatted_date),
        ]);
    }

    table.add_row(vec![
        Cell::new("TOTAL").add_attribute(Attribute::Bold),
        Cell::new(""),
        Cell::new(total_downloads)
            .add_attribute(Attribute::Bold)
            .fg(ComfyColor::Cyan),
        Cell::new(""),
    ]);

    println!("\n📊 Dalamud Plugin Repository Statistics");
    println!("{table}");
}

fn cache_path() -> Option<std::path::PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()
        .map(|p| p.join("history_cache.json"))
}

fn load_cache() -> HistoryCache {
    cache_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|data| serde_json::from_str(&data).ok())
        .unwrap_or_default()
}

fn save_cache(cache: &HistoryCache) {
    if let Some(path) = cache_path()
        && let Ok(data) = serde_json::to_string(cache)
    {
        let _ = std::fs::write(path, data);
    }
}

fn get_commit_list(repo_path: &str) -> Result<Vec<(String, f64)>, Box<dyn std::error::Error>> {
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

fn process_commit(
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

fn build_histories(
    plugin_data: HashMap<String, Vec<(f64, f64)>>,
    total_data: Vec<(f64, f64)>,
) -> Vec<PluginHistory> {
    let mut histories: Vec<PluginHistory> = plugin_data
        .into_iter()
        .map(|(name, data)| PluginHistory { name, data })
        .collect();
    histories.sort_by(|a, b| a.name.cmp(&b.name));

    histories.push(PluginHistory {
        name: "TOTAL".to_string(),
        data: total_data,
    });

    histories
}

fn run_tui(
    repo_path: &str,
    commits: Vec<(String, f64)>,
    start_index: usize,
    mut cache: HistoryCache,
) -> Result<(), Box<dyn std::error::Error>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = ratatui::backend::CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let total_commits = commits.len();
    let mut current_index = start_index;
    let loading_needed = current_index < total_commits;

    // Loading phase: process commits with a progress bar
    if loading_needed {
        'loading: loop {
            // Process a batch of commits per frame
            let batch_end = (current_index + 5).min(total_commits);
            while current_index < batch_end {
                let (ref hash, timestamp) = commits[current_index];
                process_commit(
                    repo_path,
                    hash,
                    timestamp,
                    &mut cache.plugins,
                    &mut cache.total,
                );
                current_index += 1;
            }

            // Update cache hash to the last processed commit
            if current_index > 0 {
                cache.last_commit_hash = commits[current_index - 1].0.clone();
            }

            let done = current_index >= total_commits;

            // Draw the loading screen
            terminal.draw(|frame| {
                draw_loading(frame, current_index, total_commits);
            })?;

            if done {
                // Save cache and move to chart
                save_cache(&cache);
                break 'loading;
            }

            // Poll for quit during loading
            if event::poll(std::time::Duration::from_millis(10))?
                && let Event::Key(key) = event::read()?
                && key.kind == KeyEventKind::Press
                && matches!(key.code, KeyCode::Char('q') | KeyCode::Esc)
            {
                // Save partial progress before exiting
                save_cache(&cache);
                disable_raw_mode()?;
                execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
                return Ok(());
            }
        }
    }

    // Build histories from the completed cache
    let histories = build_histories(cache.plugins, cache.total);

    if histories.len() <= 1 && histories.first().is_some_and(|h| h.data.is_empty()) {
        disable_raw_mode()?;
        execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
        return Ok(());
    }

    // Chart phase
    loop {
        terminal.draw(|frame| draw_chart(frame, &histories))?;

        if event::poll(std::time::Duration::from_millis(100))?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
            && matches!(key.code, KeyCode::Char('q') | KeyCode::Esc)
        {
            break;
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    Ok(())
}

fn draw_loading(frame: &mut Frame, current: usize, total: usize) {
    let area = frame.area();

    // Center the gauge vertically and horizontally
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(40),
            Constraint::Length(3),
            Constraint::Percentage(40),
        ])
        .split(area);

    let horizontal = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(15),
            Constraint::Percentage(70),
            Constraint::Percentage(15),
        ])
        .split(vertical[1]);

    let percent = if total > 0 {
        ((current as f64 / total as f64) * 100.0) as u16
    } else {
        0
    };

    let gauge = Gauge::default()
        .block(Block::bordered().title(" Loading Git History "))
        .gauge_style(Style::default().fg(Color::Cyan))
        .percent(percent)
        .label(format!("{current}/{total} commits"));

    frame.render_widget(gauge, horizontal[1]);

    // Help text below
    let help =
        Line::from(" Press 'q' or Esc to cancel ").style(Style::default().fg(Color::DarkGray));
    let help_area = Rect {
        x: horizontal[1].x,
        y: horizontal[1].y + horizontal[1].height + 1,
        width: horizontal[1].width,
        height: 1,
    };
    if help_area.y < area.height {
        frame.render_widget(help, help_area);
    }
}

fn draw_chart(frame: &mut Frame, histories: &[PluginHistory]) {
    let (mut x_min, mut x_max, mut y_max) = (f64::MAX, f64::MIN, 0.0f64);
    for h in histories {
        for &(x, y) in &h.data {
            x_min = x_min.min(x);
            x_max = x_max.max(x);
            y_max = y_max.max(y);
        }
    }
    y_max *= 1.1;

    let datasets: Vec<Dataset> = histories
        .iter()
        .enumerate()
        .map(|(i, h)| {
            Dataset::default()
                .name(h.name.as_str())
                .marker(symbols::Marker::Braille)
                .graph_type(GraphType::Line)
                .style(Style::default().fg(COLORS[i % COLORS.len()]))
                .data(&h.data)
        })
        .collect();

    let x_labels: Vec<Span> = if x_min < x_max {
        let mid = (x_min + x_max) / 2.0;
        vec![
            format_timestamp(x_min).into(),
            format_timestamp(mid).into(),
            format_timestamp(x_max).into(),
        ]
    } else {
        vec![format_timestamp(x_min).into()]
    };

    let y_labels: Vec<Span> = vec![
        "0".into(),
        format!("{}", (y_max / 2.0) as u64).into(),
        format!("{}", y_max as u64).into(),
    ];

    let chart = Chart::new(datasets)
        .block(
            Block::default()
                .title(" Dalamud Plugin Download Trends ")
                .title_alignment(Alignment::Center)
                .borders(Borders::ALL),
        )
        .x_axis(
            Axis::default()
                .title("Date")
                .bounds([x_min, x_max])
                .labels(x_labels),
        )
        .y_axis(
            Axis::default()
                .title("Downloads")
                .bounds([0.0, y_max])
                .labels(y_labels),
        )
        .legend_position(None);

    // Layout: chart, custom legend, help bar
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(3),
            Constraint::Length(1),
        ])
        .split(frame.area());

    frame.render_widget(chart, chunks[0]);

    // Custom legend: colored bullets with plugin names
    let legend_spans: Vec<Span> = histories
        .iter()
        .enumerate()
        .flat_map(|(i, h)| {
            let color = COLORS[i % COLORS.len()];
            let separator = if i > 0 { "  " } else { " " };
            vec![
                Span::raw(separator),
                Span::styled("●", Style::default().fg(color)),
                Span::styled(format!(" {}", h.name), Style::default().fg(color)),
            ]
        })
        .collect();

    let legend = Paragraph::new(Line::from(legend_spans)).block(
        Block::default()
            .borders(Borders::ALL)
            .title(" Legend ")
            .title_alignment(Alignment::Left),
    );
    frame.render_widget(legend, chunks[1]);

    let help = Line::from(" Press 'q' or Esc to quit ").style(Style::default().fg(Color::DarkGray));
    frame.render_widget(help, chunks[2]);
}

fn format_timestamp(ts: f64) -> String {
    DateTime::from_timestamp(ts as i64, 0)
        .unwrap_or_default()
        .format("%Y-%m-%d")
        .to_string()
}
