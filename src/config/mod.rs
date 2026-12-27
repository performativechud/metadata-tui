//! Configuration management

use crate::AppConfig;
use anyhow::Result;
use std::path::PathBuf;
use tokio::fs;

/// Default config file name
const CONFIG_FILE: &str = "metadata-tui.toml";

/// Load configuration from the default file (defaults if it does not exist)
pub async fn load_config() -> Result<AppConfig> {
    let config_path = get_config_path()?;
    if config_path.exists() {
        load_config_from(&config_path).await
    } else {
        Ok(AppConfig::default())
    }
}

/// Load configuration from an explicit path; a missing file is an error
pub async fn load_config_from(config_path: &std::path::Path) -> Result<AppConfig> {
    let content = fs::read_to_string(config_path).await?;
    let config: AppConfig = toml::from_str(&content)?;
    Ok(config)
}

/// Save configuration to the default file
pub async fn save_config(config: &AppConfig) -> Result<()> {
    save_config_to(&get_config_path()?, config).await
}

/// Save configuration to an explicit path
pub async fn save_config_to(config_path: &std::path::Path, config: &AppConfig) -> Result<()> {
    // Create config directory if it doesn't exist
    if let Some(parent) = config_path.parent() {
        fs::create_dir_all(parent).await?;
    }

    let content = toml::to_string_pretty(config)?;
    fs::write(config_path, content).await?;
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
