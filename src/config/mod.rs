//! Configuration management

use crate::AppConfig;
use anyhow::Result;
use std::path::PathBuf;
use tokio::fs;

/// Default config file name
const CONFIG_FILE: &str = "metadata-tui.toml";

/// Load configuration from file
pub async fn load_config() -> Result<AppConfig> {
    let config_path = get_config_path()?;

    if config_path.exists() {
        let content = fs::read_to_string(&config_path).await?;
        let config: AppConfig = toml::from_str(&content)?;
        Ok(config)
    } else {
        Ok(AppConfig::default())
    }
}

/// Save configuration to file
pub async fn save_config(config: &AppConfig) -> Result<()> {
    let config_path = get_config_path()?;

    // Create config directory if it doesn't exist
    if let Some(parent) = config_path.parent() {
        fs::create_dir_all(parent).await?;
    }

    let content = toml::to_string_pretty(config)?;
    fs::write(&config_path, content).await?;
    Ok(())
}

/// Get configuration file path
fn get_config_path() -> Result<PathBuf> {
    let config_dir = dirs::config_dir()
        .ok_or_else(|| anyhow::anyhow!("Could not determine config directory"))?;

    Ok(config_dir.join(CONFIG_FILE))
}

/// Reset configuration to defaults
pub async fn reset_config() -> Result<()> {
    let config_path = get_config_path()?;
    if config_path.exists() {
        fs::remove_file(config_path).await?;
    }
    Ok(())
}

/// Get or create default configuration
pub async fn get_or_create_config() -> Result<AppConfig> {
    let config = load_config().await?;
    save_config(&config).await?;
    Ok(config)
}
