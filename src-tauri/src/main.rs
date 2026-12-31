#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod audio_sampler;
mod input_handler;
mod effects;
mod installer;
mod led_driver;
mod lighting;
mod presets;
mod settings;

use crate::effects::Effect;
use crate::led_driver::{Color, LedController};
use crate::presets::{
    aurora::AuroraEffect,
    breathing::ColorBreathEffect,
    // chromaticBreath::ChromaticBreathEffect,
    // edgeGlow::LiquidEdgeEffect,
    // energyPulse::EnergyPulseEffect,
    // fireFlow::FireFlowEffect,
    heatwave::HeatWaveEffect,
    horse::HorseEffect,
    horseCycle::SmoothHorseCycleEffect,
    // nebula::NebulaEffect,
    // ocean::OceanWaveEffect,
    off::OffEffect,
    pulse::PulseCenterEffect,
    rainbowBreath::RainbowBreathEffect,
    rainbowCycle::RainbowCycleEffect,
    rainbowWave::RainbowWaveEffect,
    rpm::FerrariRpmEffect,
    scan::ColorScanEffect,
    // silk::SilkAmbientEffect,
    sparkle::SparkleEffect,
    // staticColor::StaticEffect,
    // stillGradient::StillGradientEffect,
    sweep::RgbSweepEffect,
    wheel::ColorWheelEffect,
    thermalStatus::ThermalStatusEffect,
    ambient::AmbientEffect,
    horizon::EventHorizon,
    audio_sparkle::AudioSparkleEffect,
    audio_sparkle_rainbow::AudioSparkleRainbowEffect,
    audio_sparkle_media::AudioSparkleMediaEffect,
    rainbow_ripple::RainbowRippleEffect,
    ParameterValue,
    PresetConfig,
};
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tauri::{CustomMenuItem, Manager, State, SystemTray, SystemTrayEvent, SystemTrayMenu};

const NUM_ZONES: usize = 24;

pub struct AppState {
    pub controller: Mutex<LedController>,
    pub ui_frame: Arc<Mutex<Vec<Color>>>,
    pub should_run_effect: Arc<AtomicBool>,
    pub current_effect: Mutex<Option<Box<dyn Effect>>>,
    pub current_preset_params: Mutex<HashMap<String, ParameterValue>>,
}

#[tauri::command]
fn enable_dynamic_lighting() -> Result<(), String> {
    lighting::enable_windows_lighting()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn disable_dynamic_lighting() -> Result<(), String> {
    lighting::disable_windows_lighting()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn is_dynamic_lighting_enabled() -> bool {
    lighting::is_windows_lighting_enabled()
}

#[tauri::command]
fn set_lighting_priority() -> Result<String, String> {
    lighting::set_windows_lighting_on_top()
        .map(|_| "Windows Dynamic Lighting Controller set to top priority.".to_string())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn check_startup_installed() -> bool {
    installer::is_startup_task_installed()
}

#[tauri::command]
fn install_startup_task(delay_seconds: u32) -> Result<String, String> {
    installer::create_startup_task(delay_seconds)
        .map(|_| "Startup task installed successfully.".to_string())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn uninstall_startup_task() -> Result<String, String> {
    installer::remove_startup_task()
        .map(|_| "Startup task unistalled successfully.".to_string())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_settings() -> Result<settings::AppSettings, String> {
    settings::load_settings().map_err(|e| e.to_string())
}

#[tauri::command]
fn save_settings(settings: settings::AppSettings) -> Result<String, String> {
    settings::save_settings(&settings)
        .map(|_| "Settings saved successfully.".to_string())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_platform() -> String {
    std::env::consts::OS.to_string()
}

#[tauri::command]
fn is_app_autostart_enabled() -> bool {
    installer::is_app_autostart_enabled()
}

#[tauri::command]
fn set_app_autostart(enabled: bool) -> Result<String, String> {
    if enabled {
        installer::enable_app_autostart()
            .map(|_| "Startup launch enabled.".to_string())
            .map_err(|e| e.to_string())
    } else {
        installer::disable_app_autostart()
            .map(|_| "Startup launch disabled.".to_string())
            .map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn scan_hid_devices() -> Result<Vec<led_driver::HidDeviceSummary>, String> {
    led_driver::list_hid_devices()
}

#[tauri::command]
fn set_device_ids(
    vendor_id: u16,
    product_id: u16,
    state: State<AppState>,
) -> Result<String, String> {
    let mut s = settings::load_settings().map_err(|e| e.to_string())?;
    s.vendor_id = vendor_id;
    s.product_id = product_id;
    settings::save_settings(&s).map_err(|e| e.to_string())?;

    let mut controller = state.controller.lock().unwrap();
    controller.set_device_ids(vendor_id, product_id);
    match controller.connect() {
        Ok(()) => {
            let _ = controller.flush_buffered();
            Ok(format!(
                "Connected to device {:04X}:{:04X} ({})",
                vendor_id,
                product_id,
                controller.connection_status().backend
            ))
        }
        Err(e) => Err(format!(
            "Saved {:04X}:{:04X}, but connection failed: {}",
            vendor_id, product_id, e
        )),
    }
}

#[tauri::command]
fn connect_keyboard(
    vid_str: String,
    pid_str: String,
    state: State<AppState>,
) -> Result<String, String> {
    let clean_vid = vid_str.trim().trim_start_matches("0x").trim_start_matches("0X");
    let clean_pid = pid_str.trim().trim_start_matches("0x").trim_start_matches("0X");
    let vid = u16::from_str_radix(clean_vid, 16)
        .map_err(|_| format!("Invalid hex Vendor ID: '{}'", vid_str))?;
    let pid = u16::from_str_radix(clean_pid, 16)
        .map_err(|_| format!("Invalid hex Product ID: '{}'", pid_str))?;
    set_device_ids(vid, pid, state)
}

#[tauri::command]
fn get_connection_status(state: State<AppState>) -> led_driver::ConnectionStatus {
    state.controller.lock().unwrap().connection_status()
}

#[tauri::command]
fn reconnect_keyboard(state: State<AppState>) -> Result<led_driver::ConnectionStatus, String> {
    let mut controller = state.controller.lock().unwrap();
    let res = controller.connect();
    if res.is_ok() {
        let _ = controller.flush_buffered();
    }
    let status = controller.connection_status();
    match res {
        Ok(()) => Ok(status),
        Err(e) => Err(e),
    }
}

#[tauri::command]
fn set_usb_backend(
    prefer_libusb: bool,
    state: State<AppState>,
) -> Result<led_driver::ConnectionStatus, String> {
    let mut s = settings::load_settings().map_err(|e| e.to_string())?;
    s.prefer_libusb = prefer_libusb;
    settings::save_settings(&s).map_err(|e| e.to_string())?;

    let mut controller = state.controller.lock().unwrap();
    controller.set_prefer_libusb(prefer_libusb);
    let res = controller.connect();
    if res.is_ok() {
        let _ = controller.flush_buffered();
    }
    let status = controller.connection_status();
    match res {
        Ok(()) => Ok(status),
        Err(e) => Err(e),
    }
}

#[tauri::command]
fn install_linux_udev_rules(state: State<AppState>) -> Result<String, String> {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = state;
        return Err("udev rules are only applicable on Linux".to_string());
    }

    #[cfg(target_os = "linux")]
    {
        let (vid, pid) = state.controller.lock().unwrap().get_device_ids();
        let rules = format!(
            "# Lenovo Legion / LOQ 24-zone RGB keyboard access\n\
             SUBSYSTEM==\"hidraw\", ATTRS{{idVendor}}==\"048d\", MODE=\"0666\", TAG+=\"uaccess\"\n\
             SUBSYSTEM==\"usb\", ATTR{{idVendor}}==\"048d\", MODE=\"0666\", TAG+=\"uaccess\"\n\
             SUBSYSTEM==\"hidraw\", ATTRS{{idVendor}}==\"17ef\", MODE=\"0666\", TAG+=\"uaccess\"\n\
             SUBSYSTEM==\"usb\", ATTR{{idVendor}}==\"17ef\", MODE=\"0666\", TAG+=\"uaccess\"\n\
             SUBSYSTEM==\"hidraw\", ATTRS{{idVendor}}==\"{vid:04x}\", ATTRS{{idProduct}}==\"{pid:04x}\", MODE=\"0666\", TAG+=\"uaccess\"\n\
             SUBSYSTEM==\"usb\", ATTR{{idVendor}}==\"{vid:04x}\", ATTR{{idProduct}}==\"{pid:04x}\", MODE=\"0666\", TAG+=\"uaccess\"\n"
        );

        let tmp_path = std::env::temp_dir().join("99-lenovo-rgb-keyboard.rules");
        std::fs::write(&tmp_path, rules).map_err(|e| format!("Failed to write temp rules: {}", e))?;

        let cmd = format!(
            "cp '{}' /etc/udev/rules.d/99-lenovo-rgb-keyboard.rules && chmod 644 /etc/udev/rules.d/99-lenovo-rgb-keyboard.rules && udevadm control --reload-rules && udevadm trigger",
            tmp_path.display()
        );

        let output = std::process::Command::new("pkexec")
            .args(["sh", "-c", &cmd])
            .output()
            .map_err(|e| format!("Failed to launch pkexec (run the sudo command manually): {}", e))?;

        let _ = std::fs::remove_file(&tmp_path);

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("pkexec failed: {}", stderr.trim()));
        }

        // Give udev a moment to apply node permissions, then reconnect
        std::thread::sleep(std::time::Duration::from_millis(400));
        let mut controller = state.controller.lock().unwrap();
        match controller.connect() {
            Ok(()) => {
                let _ = controller.flush_buffered();
                Ok(format!(
                    "udev rules installed and connected ({})",
                    controller.connection_status().backend
                ))
            }
            Err(e) => Ok(format!(
                "udev rules installed. If connection still fails ({}), unplug/re-login or reboot.",
                e
            )),
        }
    }
}

#[tauri::command]
fn set_brightness(brightness: f32, state: State<AppState>) -> Result<String, String> {
    let b = brightness.clamp(0.0, 1.0);

    // persist
    let mut s = settings::load_settings().map_err(|e| e.to_string())?;
    s.brightness_level = b;
    settings::save_settings(&s).map_err(|e| e.to_string())?;

    // apply to controller state and update UI immediately (do NOT fail the command if device is disconnected)
    let mut applied_to_device = false;
    {
        let mut controller = state.controller.lock().unwrap();
        controller.set_brightness(b);

        // Update the frontend-visible frame from the logical buffer so UI reflects the change even if HID is absent
        let scaled_frame: Vec<led_driver::Color> = controller
            .get_buffer_vec()
            .iter()
            .map(|c| c.perceptual_scale(b))
            .collect();

        *state.ui_frame.lock().unwrap() = scaled_frame.clone();

        // best-effort: try to send to device; if not connected, attempt to connect once
        if !controller.is_connected() {
            let _ = controller.connect();
        }

        if controller.is_connected() {
            if controller.flush_buffered().is_ok() {
                applied_to_device = true;
            }
        }
    }

    // UI listeners will observe the updated `ui_frame` on the next universal-loop tick.
    if applied_to_device {
        Ok("Brightness updated and sent to device".to_string())
    } else {
        Ok("Brightness updated (device not connected; UI preview applied)".to_string())
    }
}

#[tauri::command]
fn get_frame(state: State<AppState>) -> Vec<Color> {
    state.ui_frame.lock().unwrap().clone()
}

#[tauri::command]
fn get_preset_metadata() -> Vec<crate::presets::PresetMetadata> {
    crate::presets::get_available_presets()
}

#[tauri::command]
fn set_preset(
    preset_name: String,
    parameters: std::collections::HashMap<String, ParameterValue>,
    state: State<AppState>,
) -> Result<String, String> {
    let preset_config = PresetConfig {
        name: preset_name,
        parameters,
    };
    // Stop current effect
    {
        let mut current_effect = state.current_effect.lock().unwrap();
        if let Some(mut effect) = current_effect.take() {
            let mut controller = state.controller.lock().unwrap();
            effect.stop(&mut controller);
        }
    }

    // Store parameters
    {
        let mut params = state.current_preset_params.lock().unwrap();
        params.clear();
        for (key, value) in &preset_config.parameters {
            params.insert(key.clone(), value.clone());
        }
    }
    // Create new effect based on preset name (case-insensitive match)
    let preset_name_lc = preset_config.name.to_lowercase();
    let new_effect: Box<dyn Effect> = match preset_name_lc.as_str() {
        "staticcolor" => {
            let color = preset_config
                .parameters
                .get("color")
                .and_then(|v| match v {
                    ParameterValue::Color { r, g, b } => Some(Color::new(*r, *g, *b)),
                    _ => None,
                })
                .unwrap_or(Color::new(255, 255, 200));
            Box::new(crate::presets::staticColor::StaticEffect::new(color))
        }
        "off" => Box::new(OffEffect::new()),
        "rainbowcycle" => {
            let speed = preset_config
                .parameters
                .get("speed")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(1.0);
            Box::new(RainbowCycleEffect::new(speed))
        }
        "rainbowwave" => {
            let speed = preset_config
                .parameters
                .get("speed")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(1.0);
            Box::new(RainbowWaveEffect::new(speed))
        }
        "ambient" => {
            #[cfg(not(target_os = "windows"))]
            return Err("Ambient effect is only supported on Windows".to_string());
            #[cfg(target_os = "windows")]
            {
                let smoothing: f32 = preset_config
                    .parameters
                    .get("smoothing")
                    .and_then(|v| match v {
                        ParameterValue::Float(f) => Some(*f),
                        _ => None,
                    })
                    .unwrap_or(1.0);

                // create sampler and apply parameters (preset overrides global settings)
                let mut sampler = crate::presets::ambient::DxgiScreenSampler::new()
                    .map_err(|e| e.to_string())?;

                // apply preset parameters if provided
                let preset_top = preset_config
                    .parameters
                    .get("sample_top")
                    .and_then(|v| match v { ParameterValue::Float(f) => Some(*f), _ => None });
                let preset_left = preset_config
                    .parameters
                    .get("sample_left")
                    .and_then(|v| match v { ParameterValue::Float(f) => Some(*f), _ => None });
                let preset_width = preset_config
                    .parameters
                    .get("sample_width")
                    .and_then(|v| match v { ParameterValue::Float(f) => Some(*f), _ => None });

                if let (Some(t), Some(l), Some(w)) = (preset_top, preset_left, preset_width) {
                    sampler.set_sample_top_fraction(t);
                    sampler.set_sample_horizontal_region(l, w);
                } else if let Ok(s) = crate::settings::load_settings() {
                    // fallback to global settings
                    sampler.set_sample_top_fraction(s.ambient_sample_top_fraction);
                    sampler.set_sample_horizontal_region(
                        s.ambient_sample_left_fraction,
                        s.ambient_sample_width_fraction,
                    );
                }

                Box::new(AmbientEffect::new(sampler, smoothing))
            }
        },
        "sweep" => Box::new(RgbSweepEffect::new()),
        "rainbowbreath" => {
            let speed = preset_config
                .parameters
                .get("speed")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(1.0);
            Box::new(RainbowBreathEffect::new(speed))
        }
        "thermalstatus" => {
            Box::new(ThermalStatusEffect::new())
        }
        "breathing" => {
            let speed = preset_config
                .parameters
                .get("speed")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(1.0);
            let color = preset_config
                .parameters
                .get("color")
                .and_then(|v| match v {
                    ParameterValue::Color { r, g, b } => Some(Color::new(*r, *g, *b)),
                    _ => None,
                })
                .unwrap_or(Color::new(255, 0, 0));
            Box::new(ColorBreathEffect::new(color, speed))
        }
        "horse" => {
            let speed = preset_config
                .parameters
                .get("speed")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(1.0);
            let length = preset_config
                .parameters
                .get("length")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(3.0);
            let base_color = preset_config
                .parameters
                .get("base_color")
                .and_then(|v| match v {
                    ParameterValue::Color { r, g, b } => Some(Color::new(*r, *g, *b)),
                    _ => None,
                })
                .unwrap_or(Color::new(20, 20, 25));

            let horse_color = preset_config
                .parameters
                .get("horse_color")
                .and_then(|v| match v {
                    ParameterValue::Color { r, g, b } => Some(Color::new(*r, *g, *b)),
                    _ => None,
                })
                .unwrap_or(Color::new(120, 140, 180));

            Box::new(HorseEffect::new(speed, length, base_color, horse_color))
        }
        "horsecycle" => {
            let speed = preset_config
                .parameters
                .get("speed")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(1.0);
            let length = preset_config
                .parameters
                .get("length")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(3.0);

            Box::new(SmoothHorseCycleEffect::new(speed, length))
        }
        "rpm" => {
            Box::new(FerrariRpmEffect::new())
        }
        "pulse" => {
            let speed = preset_config
                .parameters
                .get("speed")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(1.0);
            let color = preset_config
                .parameters
                .get("color")
                .and_then(|v| match v {
                    ParameterValue::Color { r, g, b } => Some(Color::new(*r, *g, *b)),
                    _ => None,
                })
                .unwrap_or(Color::new(255, 0, 0));
            Box::new(PulseCenterEffect::new(color, speed))
        }
        "wheel" => {
            let speed = preset_config
                .parameters
                .get("speed")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(0.5);
            Box::new(ColorWheelEffect::new(speed))
        }
        "aurora" => {
            let speed = preset_config
                .parameters
                .get("speed")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(0.5);
            Box::new(AuroraEffect::new(speed))
        }
        "heatwave" => {
            let speed = preset_config
                .parameters
                .get("speed")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(1.0);
            Box::new(HeatWaveEffect::new(speed))
        }
        "scan" => {
            let speed = preset_config
                .parameters
                .get("speed")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(1.0);
            Box::new(ColorScanEffect::new(speed))
        }
        "sparkle" => {
            let density = preset_config
                .parameters
                .get("density")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(0.1);
            Box::new(SparkleEffect::new(density))
        }
        "audio_sparkle" => {
            let sensitivity: f32 = preset_config
                .parameters
                .get("sensitivity")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(1.0);
            
            let base_density: f32 = preset_config
                .parameters
                .get("base_density")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(0.05);

            let sampler = crate::audio_sampler::AudioSampler::new()
                .map_err(|e| e.to_string())?;

            Box::new(AudioSparkleEffect::new(sampler, sensitivity, base_density))
        }
        "audio_sparkle_rainbow" => {
            let sensitivity: f32 = preset_config
                .parameters
                .get("sensitivity")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(1.0);
            
            let base_density: f32 = preset_config
                .parameters
                .get("base_density")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(0.0);

            let rainbow_speed: f32 = preset_config
                .parameters
                .get("rainbow_speed")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(1.0);

            let sampler = crate::audio_sampler::AudioSampler::new()
                .map_err(|e| e.to_string())?;

            Box::new(AudioSparkleRainbowEffect::new(sampler, sensitivity, base_density, rainbow_speed))
        }
        "audio_sparkle_media" => {
            #[cfg(not(target_os = "windows"))]
            return Err("Audio Sparkle Media is only supported on Windows".to_string());
            #[cfg(target_os = "windows")]
            {
                let sensitivity: f32 = preset_config
                    .parameters
                    .get("sensitivity")
                    .and_then(|v| match v {
                        ParameterValue::Float(f) => Some(*f),
                        _ => None,
                    })
                    .unwrap_or(1.0);
                
                let base_density: f32 = preset_config
                    .parameters
                    .get("base_density")
                    .and_then(|v| match v {
                        ParameterValue::Float(f) => Some(*f),
                        _ => None,
                    })
                    .unwrap_or(0.0);

                let sampler_audio = crate::audio_sampler::AudioSampler::new()
                    .map_err(|e| e.to_string())?;
                
                let mut sampler_media = crate::presets::ambient::DxgiScreenSampler::new()
                    .map_err(|e| e.to_string())?;
                
                // For sparkles, sample a broader middle region of the screen for better "media" context
                sampler_media.set_sample_top_fraction(0.15); // Start from top 15%
                sampler_media.set_sample_horizontal_region(0.0, 1.0); // Full width

                Box::new(AudioSparkleMediaEffect::new(sampler_audio, sampler_media, sensitivity, base_density))
            }
        }
        "rainbow_ripple" => {
            let speed: f32 = preset_config
                .parameters
                .get("speed")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(40.0);
            
            let width: f32 = preset_config
                .parameters
                .get("width")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(3.0);

            let lifetime: f32 = preset_config
                .parameters
                .get("lifetime")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(0.8);

            Box::new(RainbowRippleEffect::new(speed, width, lifetime))
        }
        "ocean" => {
            let speed = preset_config
                .parameters
                .get("speed")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(1.0);
            Box::new(crate::presets::ocean::OceanWaveEffect::new(speed))
        }
        
        "nebula" => {
            let speed = preset_config
                .parameters
                .get("speed")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(1.0);
            Box::new(crate::presets::nebula::NebulaEffect::new(speed))
        }
        "chromaticbreath" => {
            let speed = preset_config
                .parameters
                .get("speed")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(1.0);
            Box::new(crate::presets::chromaticBreath::ChromaticBreathEffect::new(
                speed,
            ))
        }
        
        "silk" => {
            let speed = preset_config
                .parameters
                .get("speed")
                .and_then(|v| match v {
                    ParameterValue::Float(f) => Some(*f),
                    _ => None,
                })
                .unwrap_or(1.0);
            Box::new(crate::presets::silk::SilkAmbientEffect::new(speed))
        }
        "horizon" => {
            Box::new(EventHorizon::new())
        }
        
        "stillgradient" => {
            let color_a = preset_config
                .parameters
                .get("color_a")
                .and_then(|v| match v {
                    ParameterValue::Color { r, g, b } => Some(Color::new(*r, *g, *b)),
                    _ => None,
                })
                .unwrap_or(Color::new(89, 108, 128));
            let color_b = preset_config
                .parameters
                .get("color_b")
                .and_then(|v| match v {
                    ParameterValue::Color { r, g, b } => Some(Color::new(*r, *g, *b)),
                    _ => None,
                })
                .unwrap_or(Color::new(88, 75, 118));
            let middle = preset_config
                .parameters
                .get("middle")
                .and_then(|v| match v {
                    ParameterValue::Float(i) => Some(*i),
                    _ => None,
                })
                .unwrap_or(12.0);
            Box::new(crate::presets::stillGradient::StillGradientEffect::new(
                color_a, color_b, middle,
            ))
        }
        
        _ => return Err(format!("Unknown preset: {}", preset_config.name)),
    };

    // Start the new effect
    {
        let mut current_effect = state.current_effect.lock().unwrap();
        *current_effect = Some(new_effect);
    }

    Ok(format!(
        "Preset '{}' loaded successfully",
        preset_config.name
    ))
}

#[tauri::command]
fn adjust_preset_parameter(
    preset_name: String,
    param_name: String,
    value: ParameterValue,
    state: State<AppState>,
) -> Result<(), String> {
    // Update stored parameters
    {
        let mut params = state.current_preset_params.lock().unwrap();
        params.insert(param_name.clone(), value.clone());
    }

    // Recreate the effect with updated parameters
    let preset_config = PresetConfig {
        name: preset_name.clone(),
        parameters: state.current_preset_params.lock().unwrap().clone(),
    };

    // Call set_preset but ignore the result since we want to return ()
    let _ = set_preset(preset_name, preset_config.parameters, state);
    Ok(())
}

use std::time::Duration;

/// Universal effect loop - emits all effect updates to the frontend
fn run_universal_effect_loop(app_handle: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let start_time = std::time::Instant::now();
        let mut last_update = std::time::Instant::now();
        let mut reconnect_ticks: u32 = 0;
        let mut last_emitted_status: Option<(bool, String, Option<String>)> = None;

        loop {
            let state = app_handle.state::<AppState>();

            if !state.should_run_effect.load(Ordering::Relaxed) {
                tokio::time::sleep(Duration::from_millis(16)).await;
                continue;
            }

            // Periodically retry connecting if device is disconnected (~every 2 seconds)
            reconnect_ticks = reconnect_ticks.wrapping_add(1);
            if reconnect_ticks % 50 == 0 {
                let mut controller = state.controller.lock().unwrap();
                if !controller.is_connected() {
                    if controller.connect().is_ok() {
                        let _ = controller.flush_buffered();
                    }
                }
            }

            // Update current effect if one exists
            {
                let mut current_effect = state.current_effect.lock().unwrap();
                if let Some(ref mut effect) = *current_effect {
                    let now = std::time::Instant::now();
                    let time = (now - start_time).as_secs_f32();
                    let delta = (now - last_update).as_secs_f32();
                    last_update = now;

                    let mut controller = state.controller.lock().unwrap();
                    effect.update(&mut controller, time, delta);
                }
            }

            // Copy current frame buffer from controller to the frontend UI frame & check connection status
            let status_snapshot = {
                let controller = state.controller.lock().unwrap();
                let current_frame = controller.get_buffer_vec();
                *state.ui_frame.lock().unwrap() = current_frame;
                controller.connection_status()
            };

            let status_key = (
                status_snapshot.connected,
                status_snapshot.backend.clone(),
                status_snapshot.error.clone(),
            );
            if last_emitted_status.as_ref() != Some(&status_key) {
                last_emitted_status = Some(status_key);
                let _ = app_handle.emit_all("connection-status", &status_snapshot);
            }

            // Emit the frame data to the frontend
            {
                let frame = state.ui_frame.lock().unwrap().clone();
                let _ = app_handle.emit_all("new-colors", frame);
            }

            // Yield to OS at target FPS (60 FPS = 16.67ms per frame)
            // 32ms set for better performance
            tokio::time::sleep(Duration::from_millis(40)).await;
        }
    });
}

const SINGLE_INSTANCE_ADDR: &str = "127.0.0.1:47291";

fn acquire_single_instance() -> Option<std::net::TcpListener> {
    match std::net::TcpListener::bind(SINGLE_INSTANCE_ADDR) {
        Ok(listener) => Some(listener),
        Err(_) => {
            // Another instance is already running: signal it to show its window and exit.
            if let Ok(mut stream) = std::net::TcpStream::connect(SINGLE_INSTANCE_ADDR) {
                use std::io::Write;
                let _ = stream.write_all(b"SHOW\n");
            }
            None
        }
    }
}

fn main() {
    let instance_listener = match acquire_single_instance() {
        Some(listener) => listener,
        None => {
            eprintln!("Another instance is already active. Focusing existing window and exiting.");
            std::process::exit(0);
        }
    };

    let ui_frame = Arc::new(Mutex::new(vec![Color::black(); NUM_ZONES]));
    let controller = LedController::new(ui_frame.clone());

    let app_state = AppState {
        controller: Mutex::new(controller),
        ui_frame: ui_frame.clone(),
        should_run_effect: Arc::new(AtomicBool::new(true)),
        current_effect: Mutex::new(None),
        current_preset_params: Mutex::new(HashMap::new()),
    };

    let show_item = CustomMenuItem::new("show", "Show");
    let quit_item = CustomMenuItem::new("quit", "Exit");
    let tray_menu = SystemTrayMenu::new()
        .add_item(show_item)
        .add_native_item(tauri::SystemTrayMenuItem::Separator)
        .add_item(quit_item);

    // Start global keyboard listener for reactive effects
    crate::input_handler::start_key_listener();

    let _app = tauri::Builder::default()
        .manage(app_state)
        // CRITICAL FIX: Only one invoke_handler call with all commands
        .invoke_handler(tauri::generate_handler![
            enable_dynamic_lighting,
            disable_dynamic_lighting,
            is_dynamic_lighting_enabled,
            set_lighting_priority,
            check_startup_installed,
            install_startup_task,
            uninstall_startup_task,
            get_settings,
            save_settings,
            get_platform,
            is_app_autostart_enabled,
            set_app_autostart,
            scan_hid_devices,
            set_device_ids,
            connect_keyboard,
            get_connection_status,
            reconnect_keyboard,
            set_usb_backend,
            install_linux_udev_rules,
            set_brightness,
            get_frame,
            //test_set_red,
            get_preset_metadata,
            set_preset,
            adjust_preset_parameter
        ])
        .system_tray(SystemTray::new().with_menu(tray_menu))
        .on_system_tray_event(|app, event| match event {
            SystemTrayEvent::MenuItemClick { id, .. } => match id.as_str() {
                "show" => {
                    if let Some(w) = app.get_window("main") {
                        let _ = w.show();
                        let _ = w.set_focus();
                    }
                }
                "quit" => {
                    std::process::exit(0);
                }
                _ => {}
            },
            SystemTrayEvent::DoubleClick { .. } | SystemTrayEvent::LeftClick { .. } => {
                if let Some(w) = app.get_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            _ => {}
        })
        .on_window_event(|event| match event.event() {
            tauri::WindowEvent::CloseRequested { api, .. } => {
                // Hide the window instead of allowing the app to exit. Tray + background tasks keep running.
                let _ = event.window().hide();
                api.prevent_close();
            }
            _ => {}
        })
        .setup(move |app| {
            let settings = settings::load_settings().unwrap_or_default();

            // Listen for second-instance wakeups and focus main window
            let app_for_instance = app.handle();
            std::thread::spawn(move || {
                use std::io::Read;
                for stream in instance_listener.incoming().flatten() {
                    let mut buf = [0u8; 16];
                    let mut s = stream;
                    let _ = s.read(&mut buf);
                    if let Some(w) = app_for_instance.get_window("main") {
                        let _ = w.unminimize();
                        let _ = w.show();
                        let _ = w.set_focus();
                    }
                }
            });

            // Sync launch-at-startup registration with saved preference
            if settings.launch_at_startup && !installer::is_app_autostart_enabled() {
                if let Err(e) = installer::enable_app_autostart() {
                    eprintln!("Failed to enable app autostart: {}", e);
                }
            }

            if settings.auto_fix_on_startup {
                if !installer::is_startup_task_installed() {
                    println!(
                        "Installing startup task with delay of {} seconds",
                        settings.startup_delay_seconds
                    );
                    if let Err(e) = installer::create_startup_task(settings.startup_delay_seconds) {
                        eprintln!("Failed to install startup task: {}", e);
                    } else {
                        println!("Startup task installed successfully");
                    }
                }
                if settings.fix_on_app_launch {
                    if let Err(e) = lighting::set_windows_lighting_on_top() {
                        eprintln!("Failed to set Windows Dynamic Lighting on top: {}", e);
                    } else {
                        println!("Windows Dynamic Lighting Set to top priority on app launch");
                    }
                }
            }

            let handle = app.handle();
            let state = handle.state::<AppState>();

            // Try to connect the HID device first using configured VID/PID
            {
                let mut controller = state.controller.lock().unwrap();
                controller.set_device_ids(settings.vendor_id, settings.product_id);
                controller.set_prefer_libusb(settings.prefer_libusb);
                let _ = controller.connect();

                // apply persisted brightness immediately so UI/device match on launch
                controller.set_brightness(settings.brightness_level);
                let _ = controller.flush_buffered();
            }

            // START THE UNIVERSAL EFFECT LOOP (works with any effect)
            run_universal_effect_loop(handle.clone());

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error");
}
