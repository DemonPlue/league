use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub overlay: OverlayConfig,
    pub timers: TimerConfig,
    pub display: DisplayConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlayConfig {
    pub always_on_top: bool,
    pub transparent: bool,
    pub show_waiting_state: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimerConfig {
    pub dragon_respawn_seconds: u32,
    pub baron_respawn_seconds: u32,
    pub herald_respawn_seconds: u32,
    pub blue_buff_respawn_seconds: u32,
    pub red_buff_respawn_seconds: u32,
    pub urgent_threshold_seconds: u32,
    pub soon_threshold_seconds: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayConfig {
    pub font_size: f32,
    pub background_opacity: f32,
    pub text_color: String,
    pub urgent_color: String,
    pub ready_color: String,
    pub waiting_color: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            overlay: OverlayConfig {
                always_on_top: true,
                transparent: true,
                show_waiting_state: true,
            },
            timers: TimerConfig {
                dragon_respawn_seconds: 360,
                baron_respawn_seconds: 360,
                herald_respawn_seconds: 300,
                blue_buff_respawn_seconds: 300,
                red_buff_respawn_seconds: 300,
                urgent_threshold_seconds: 30,
                soon_threshold_seconds: 60,
            },
            display: DisplayConfig {
                font_size: 14.0,
                background_opacity: 0.8,
                text_color: "#FFFFFF".to_string(),
                urgent_color: "#FF0000".to_string(),
                ready_color: "#00FF00".to_string(),
                waiting_color: "#888888".to_string(),
            },
        }
    }
}

impl Config {
    pub fn load_or_default() -> Self {
        let config_path = Self::get_config_path();
        
        match config_path.exists() {
            true => {
                match Self::load_from_file(&config_path) {
                    Ok(config) => config,
                    Err(e) => {
                        log::warn!("Failed to load config from {:?}: {}", config_path, e);
                        Self::default()
                    }
                }
            }
            false => {
                let default_config = Self::default();
                if let Err(e) = default_config.save_to_file(&config_path) {
                    log::warn!("Failed to save default config to {:?}: {}", config_path, e);
                }
                default_config
            }
        }
    }

    pub fn load_from_file(path: &PathBuf) -> Result<Self> {
        let content = fs::read_to_string(path)?;
        let config: Config = toml::from_str(&content)?;
        Ok(config)
    }

    pub fn save_to_file(&self, path: &PathBuf) -> Result<()> {
        // Create directory if it doesn't exist
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        let content = toml::to_string_pretty(self)?;
        fs::write(path, content)?;
        Ok(())
    }

    fn get_config_path() -> PathBuf {
        let mut path = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        path.push("league-overlay");
        path.push("config.toml");
        path
    }

    pub fn save(&self) -> Result<()> {
        let config_path = Self::get_config_path();
        self.save_to_file(&config_path)
    }
}
