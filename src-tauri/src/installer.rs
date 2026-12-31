use std::env;

#[cfg(target_os = "windows")]
mod win_task {
    use std::env;
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const TASK_NAME: &str = "SetWindowsLightingOnTop";
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    pub fn create_startup_task(delay_seconds: u32) -> Result<(), Box<dyn std::error::Error>> {
        let script_content = r#"
# Set Windows Dynamic Lighting as top controller
function Set-WindowsOnTop {
    param($path)
    
    if (Test-Path $path) {
        $props = Get-ItemProperty -Path $path -ErrorAction SilentlyContinue
        if ($props) {
            $provider1 = $props.'1'
            $provider2 = $props.'2'
            
            if ($provider1 -ne "WindowsLighting" -and $provider2 -eq "WindowsLighting") {
                Set-ItemProperty -Path $path -Name "1" -Value $provider2 -Force
                Set-ItemProperty -Path $path -Name "2" -Value $provider1 -Force
            }
        }
    }
}

$providersPath = "HKCU:\Software\Microsoft\Lighting\Providers"
$devicesPath = "HKCU:\Software\Microsoft\Lighting\Devices"

Set-WindowsOnTop -path $providersPath

if (Test-Path $devicesPath) {
    Get-ChildItem -Path $devicesPath -Recurse -ErrorAction SilentlyContinue | 
        Where-Object { $_.PSChildName -eq "Providers" } | 
        ForEach-Object {
            Set-WindowsOnTop -path $_.PSPath
        }
}
"#;

        let appdata = env::var("APPDATA")?;
        let script_path = format!("{}\\SetWindowsLightingOnTop.ps1", appdata);
        std::fs::write(&script_path, script_content)?;

        let task_script = format!(
            r#"
            $taskName = "{}"
            $scriptPath = "{}"
            $delaySeconds = {}
            
            Unregister-ScheduledTask -TaskName $taskName -Confirm:$false -ErrorAction SilentlyContinue
            $action = New-ScheduledTaskAction -Execute "powershell.exe" -Argument "-ExecutionPolicy Bypass -NoProfile -WindowStyle Hidden -File `"$scriptPath`""
            $trigger = New-ScheduledTaskTrigger -AtLogOn
            $trigger.Delay = "PT$($delaySeconds)S"
            $settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -Hidden
            Register-ScheduledTask -TaskName $taskName -Action $action -Trigger $trigger -Settings $settings -Force | Out-Null
            Write-Output "Success"
        "#,
            TASK_NAME,
            script_path.replace("\\", "\\\\"),
            delay_seconds
        );

        let output = Command::new("powershell")
            .args([
                "-ExecutionPolicy",
                "Bypass",
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &task_script,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;

        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            return Err(error.into());
        }

        Ok(())
    }

    pub fn remove_startup_task() -> Result<(), Box<dyn std::error::Error>> {
        let script = format!(
            r#"
            Unregister-ScheduledTask -TaskName "{}" -Confirm:$false -ErrorAction SilentlyContinue
            $scriptPath = "$env:APPDATA\SetWindowsLightingOnTop.ps1"
            if (Test-Path $scriptPath) {{
                Remove-Item $scriptPath -Force
            }}
            Write-Output "Success"
        "#,
            TASK_NAME
        );

        let output = Command::new("powershell")
            .args([
                "-ExecutionPolicy",
                "Bypass",
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &script,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;

        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            return Err(error.into());
        }

        Ok(())
    }

    pub fn is_startup_task_installed() -> bool {
        let script = format!(
            r#"
            $task = Get-ScheduledTask -TaskName "{}" -ErrorAction SilentlyContinue
            if ($task) {{
                Write-Output "exists"
            }}
        "#,
            TASK_NAME
        );

        let output = Command::new("powershell")
            .args([
                "-ExecutionPolicy",
                "Bypass",
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &script,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output();

        if let Ok(output) = output {
            let result = String::from_utf8_lossy(&output.stdout);
            return result.trim() == "exists";
        }

        false
    }
}

#[cfg(not(target_os = "windows"))]
mod win_task {
    pub fn create_startup_task(_delay_seconds: u32) -> Result<(), Box<dyn std::error::Error>> {
        Ok(())
    }
    pub fn remove_startup_task() -> Result<(), Box<dyn std::error::Error>> {
        Ok(())
    }
    pub fn is_startup_task_installed() -> bool {
        false
    }
}

pub use win_task::{create_startup_task, is_startup_task_installed, remove_startup_task};

// ===================================================================
// CROSS-PLATFORM APP AUTOSTART (Launch App at System Startup)
// ===================================================================

#[cfg(target_os = "windows")]
mod autostart {
    use std::env;
    use winreg::enums::*;
    use winreg::RegKey;

    const RUN_KEY_PATH: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const VALUE_NAME: &str = "LOQ24ZoneRGBController";

    pub fn enable_app_autostart() -> Result<(), Box<dyn std::error::Error>> {
        let exe_path = env::current_exe()?;
        let exe_str = format!("\"{}\"", exe_path.display());
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu.create_subkey(RUN_KEY_PATH)?;
        key.set_value(VALUE_NAME, &exe_str)?;
        Ok(())
    }

    pub fn disable_app_autostart() -> Result<(), Box<dyn std::error::Error>> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey_with_flags(RUN_KEY_PATH, KEY_WRITE) {
            let _ = key.delete_value(VALUE_NAME);
        }
        Ok(())
    }

    pub fn is_app_autostart_enabled() -> bool {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey(RUN_KEY_PATH) {
            return key.get_value::<String, _>(VALUE_NAME).is_ok();
        }
        false
    }
}

#[cfg(not(target_os = "windows"))]
mod autostart {
    use std::env;
    use std::fs;
    use std::path::PathBuf;

    const DESKTOP_FILENAME: &str = "loq-24-zone-rgb-controller.desktop";

    fn desktop_file_path() -> Result<PathBuf, Box<dyn std::error::Error>> {
        let config_dir = if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
            if !xdg.trim().is_empty() {
                PathBuf::from(xdg)
            } else {
                PathBuf::from(env::var("HOME")?).join(".config")
            }
        } else {
            PathBuf::from(env::var("HOME")?).join(".config")
        };
        Ok(config_dir.join("autostart").join(DESKTOP_FILENAME))
    }

    pub fn enable_app_autostart() -> Result<(), Box<dyn std::error::Error>> {
        // Prefer APPIMAGE path when running inside a Linux AppImage (current_exe points to temporary /tmp/.mount_*)
        let exe_path = env::var_os("APPIMAGE")
            .map(PathBuf::from)
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(env::current_exe()?);
        let path = desktop_file_path()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = format!(
            "[Desktop Entry]\nType=Application\nName=24-Zone RGB Controller\nExec=\"{}\"\nX-GNOME-Autostart-enabled=true\nTerminal=false\n",
            exe_path.display()
        );
        fs::write(path, content)?;
        Ok(())
    }

    pub fn disable_app_autostart() -> Result<(), Box<dyn std::error::Error>> {
        let path = desktop_file_path()?;
        if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    pub fn is_app_autostart_enabled() -> bool {
        desktop_file_path().map(|p| p.exists()).unwrap_or(false)
    }
}

pub use autostart::{disable_app_autostart, enable_app_autostart, is_app_autostart_enabled};