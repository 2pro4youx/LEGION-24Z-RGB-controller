// src-tauri/src/settings.rs
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    /// Enable automatic fix on system startup
    pub auto_fix_on_startup: bool,
    
    /// Delay in seconds before running the fix after login
    pub startup_delay_seconds: u32,
    
    /// Fix lighting priority when app launches
    pub fix_on_app_launch: bool,

    #[serde(default = "default_brightness_level")]
    pub brightness_level: f32,

    // Ambient sampler: vertical start (fraction 0.0-1.0), horizontal offset (0.0-1.0), and horizontal width (0.0-1.0)
    #[serde(default = "default_ambient_sample_top")]
    pub ambient_sample_top_fraction: f32,

    #[serde(default = "default_ambient_sample_left")]
    pub ambient_sample_left_fraction: f32,

    #[serde(default = "default_ambient_sample_width")]
    pub ambient_sample_width_fraction: f32,

    #[serde(default = "default_vendor_id")]
    pub vendor_id: u16,

    #[serde(default = "default_product_id")]
    pub product_id: u16,

    #[serde(default = "default_has_completed_onboarding")]
    pub has_completed_onboarding: bool,

    #[serde(default = "default_launch_at_startup")]
    pub launch_at_startup: bool,

    #[serde(default)]
    pub prefer_libusb: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            auto_fix_on_startup: false,  // Disabled by default - user must opt-in
            startup_delay_seconds: 60,
            fix_on_app_launch: true,
            brightness_level: 1.0,
            ambient_sample_top_fraction: 0.85,
            ambient_sample_left_fraction: 0.0,
            ambient_sample_width_fraction: 1.0,
            vendor_id: default_vendor_id(),
            product_id: default_product_id(),
            has_completed_onboarding: default_has_completed_onboarding(),
            launch_at_startup: default_launch_at_startup(),
            prefer_libusb: false,
        }
    }
}

/// Default value for `brightness_level` used by serde's `default` attribute
fn default_brightness_level() -> f32 { 1.0 }

fn default_ambient_sample_top() -> f32 { 0.85 }
fn default_ambient_sample_left() -> f32 { 0.0 }
fn default_ambient_sample_width() -> f32 { 1.0 }
fn default_vendor_id() -> u16 { 0x048D }
fn default_product_id() -> u16 { 0xC195 }
fn default_has_completed_onboarding() -> bool { false }
fn default_launch_at_startup() -> bool { true }

/// Get the path to the settings file (cross-platform)
fn get_settings_path() -> Result<PathBuf, Box<dyn std::error::Error>> {
    #[cfg(target_os = "windows")]
    let base_dir = {
        let appdata = std::env::var("APPDATA")?;
        PathBuf::from(appdata)
    };

    #[cfg(not(target_os = "windows"))]
    let base_dir = {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg.trim().is_empty() {
                PathBuf::from(xdg)
            } else {
                let home = std::env::var("HOME")?;
                PathBuf::from(home).join(".config")
            }
        } else {
            let home = std::env::var("HOME")?;
            PathBuf::from(home).join(".config")
        }
    };

    let app_dir = base_dir.join("LightingControl");
    
    // Create directory if it doesn't exist
    fs::create_dir_all(&app_dir)?;
    
    Ok(app_dir.join("settings.json"))
}

/// Load settings from file
pub fn load_settings() -> Result<AppSettings, Box<dyn std::error::Error>> {
    let settings_path = get_settings_path()?;
    
    if !settings_path.exists() {
        // Return default settings if file doesn't exist
        return Ok(AppSettings::default());
    }
    
    let contents = fs::read_to_string(settings_path)?;
    let settings: AppSettings = serde_json::from_str(&contents)?;
    
    Ok(settings)
}

/// Save settings to file
pub fn save_settings(settings: &AppSettings) -> Result<(), Box<dyn std::error::Error>> {
    let settings_path = get_settings_path()?;
    let json = serde_json::to_string_pretty(settings)?;
    
    fs::write(settings_path, json)?;
    
    Ok(())
}