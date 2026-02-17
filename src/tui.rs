use crate::cache::save_cache;
use crate::git::{build_histories, process_commit};
use crate::models::{HistoryCache, PLUGIN_COLORS, PluginHistory, TOTAL_COLOR};
use chrono::DateTime;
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
use reqwest::blocking::Client;
use std::collections::HashSet;
use std::io;

pub fn run_tui(
    client: &Client,
    commits: Vec<(String, f64)>,
    start_index: usize,
    mut cache: HistoryCache,
    current_names: &HashSet<String>,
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
                    client,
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

    // Build histories from the completed cache (filtered to current plugins)
    let histories = build_histories(cache.plugins, cache.total, current_names);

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
                .style(Style::default().fg(color_for(i, h.name.as_str())))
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

    // Build legend entries: "● Name" with width for wrapping calculation
    let entries: Vec<(String, Color)> = histories
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let color = color_for(i, h.name.as_str());
            (format!("● {}", h.name), color)
        })
        .collect();

    // Calculate legend rows by wrapping entries to fit available width
    let available_width = frame.area().width.saturating_sub(4) as usize; // 2 border + 2 padding
    let legend_lines = build_legend_lines(&entries, available_width);
    let legend_height = (legend_lines.len() as u16).max(1) + 2; // +2 for borders

    // Layout: chart, custom legend, help bar
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(legend_height),
            Constraint::Length(1),
        ])
        .split(frame.area());

    frame.render_widget(chart, chunks[0]);

    let legend = Paragraph::new(legend_lines).block(
        Block::default()
            .borders(Borders::ALL)
            .title(" Legend ")
            .title_alignment(Alignment::Left),
    );
    frame.render_widget(legend, chunks[1]);

    let help = Line::from(" Press 'q' or Esc to quit ").style(Style::default().fg(Color::DarkGray));
    frame.render_widget(help, chunks[2]);
}

fn color_for(index: usize, name: &str) -> Color {
    if name == "TOTAL" {
        TOTAL_COLOR
    } else {
        PLUGIN_COLORS[index % PLUGIN_COLORS.len()]
    }
}

fn build_legend_lines<'a>(entries: &'a [(String, Color)], available_width: usize) -> Vec<Line<'a>> {
    let gap = 3; // "  " separator between items
    let mut lines: Vec<Line> = Vec::new();
    let mut current_spans: Vec<Span> = Vec::new();
    let mut current_width: usize = 0;

    for (i, (label, color)) in entries.iter().enumerate() {
        let entry_width = label.len(); // "● Name" already includes the bullet
        let needed = if i == 0 || current_spans.is_empty() {
            1 + entry_width // leading space
        } else {
            gap + entry_width
        };

        if !current_spans.is_empty() && current_width + needed > available_width {
            lines.push(Line::from(std::mem::take(&mut current_spans)));
            current_width = 0;
        }

        let sep = if current_spans.is_empty() { " " } else { "   " };
        current_spans.push(Span::raw(sep));
        current_spans.push(Span::styled(label.as_str(), Style::default().fg(*color)));
        current_width += if current_spans.len() == 2 {
            1 + entry_width
        } else {
            gap + entry_width
        };
    }

    if !current_spans.is_empty() {
        lines.push(Line::from(current_spans));
    }

    lines
}

fn format_timestamp(ts: f64) -> String {
    DateTime::from_timestamp(ts as i64, 0)
        .unwrap_or_default()
        .format("%Y-%m-%d")
        .to_string()
}
