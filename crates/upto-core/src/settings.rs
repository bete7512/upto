use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Minutes without input, and without a video, before time counts as away.
    pub away_after_min: u32,
    /// Minutes of video without input before the rest is marked "maybe away".
    pub video_limit_min: u32,
    /// Save page titles from browser windows.
    pub browser_titles: bool,
    /// Apps saved only as "Private", with no name or title.
    pub private_apps: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            away_after_min: 3,
            video_limit_min: 60,
            browser_titles: true,
            private_apps: Vec::new(),
        }
    }
}

impl Settings {
    /// Keeps values in a range the recorder can support. Idle time is recorded
    /// from 30 seconds up, so the away limit can't go below a minute.
    pub fn sanitized(mut self) -> Self {
        self.away_after_min = self.away_after_min.clamp(1, 60);
        self.video_limit_min = self.video_limit_min.clamp(5, 600);
        self.private_apps = self
            .private_apps
            .iter()
            .map(|a| a.trim().to_string())
            .filter(|a| !a.is_empty())
            .collect();
        self.private_apps.sort();
        self.private_apps.dedup();
        self
    }

    pub fn is_private(&self, app: &str) -> bool {
        self.private_apps.iter().any(|a| a.eq_ignore_ascii_case(app))
    }
}
