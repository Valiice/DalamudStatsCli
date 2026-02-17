use crate::models::HistoryCache;

fn cache_path() -> Option<std::path::PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()
        .map(|p| p.join("history_cache.json"))
}

pub fn load_cache() -> HistoryCache {
    cache_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|data| serde_json::from_str(&data).ok())
        .unwrap_or_default()
}

pub fn save_cache(cache: &HistoryCache) {
    if let Some(path) = cache_path()
        && let Ok(data) = serde_json::to_string(cache)
    {
        let _ = std::fs::write(path, data);
    }
}
