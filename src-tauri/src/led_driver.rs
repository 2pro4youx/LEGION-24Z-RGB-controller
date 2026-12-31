// led_driver.rs
// RGB Keyboard LED Driver
// Handles low-level communication with the RGB keyboard controller

use hidapi::{HidApi, HidDevice};

use std::sync::{Arc, Mutex};
#[cfg(target_os = "linux")]
use std::time::Duration;

 // Using this to only send the frame data to the frontend for the keyboard widget

pub const DEFAULT_VID: u16 = 0x048D;
pub const DEFAULT_PID: u16 = 0xC195;
pub const NUM_ZONES: usize = 24;
const PACKET_SIZE: usize = 65; // HID report size (64 + 1 for report ID)

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ConnectionStatus {
    pub connected: bool,
    pub vendor_id: u16,
    pub product_id: u16,
    pub backend: String,
    pub error: Option<String>,
    pub permission_error: bool,
    pub prefer_libusb: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HidDeviceSummary {
    pub vendor_id: u16,
    pub product_id: u16,
    pub vendor_hex: String,
    pub product_hex: String,
    pub manufacturer: String,
    pub product_name: String,
    pub interface_number: i32,
    pub is_recommended: bool,
}

/// Scan connected HID devices and return summaries sorted with likely RGB controllers first.
pub fn list_hid_devices() -> Result<Vec<HidDeviceSummary>, String> {
    let api = HidApi::new().map_err(|e| e.to_string())?;
    let mut seen = std::collections::HashSet::new();
    let mut devices = Vec::new();

    for info in api.device_list() {
        let vid = info.vendor_id();
        let pid = info.product_id();
        let iface = info.interface_number();
        if !seen.insert((vid, pid, iface)) {
            continue;
        }

        let manufacturer = info
            .manufacturer_string()
            .unwrap_or("")
            .trim()
            .to_string();
        let product_name = info
            .product_string()
            .unwrap_or("")
            .trim()
            .to_string();

        // ITE Tech (0x048D) or Lenovo (0x17EF) on interface 1 are typical Legion/LOQ 24-zone controllers
        let is_known_vendor = vid == 0x048D || vid == 0x17EF;
        let is_recommended = is_known_vendor && (iface == 1 || iface == -1);

        devices.push(HidDeviceSummary {
            vendor_id: vid,
            product_id: pid,
            vendor_hex: format!("{:04X}", vid),
            product_hex: format!("{:04X}", pid),
            manufacturer: if manufacturer.is_empty() {
                if vid == 0x048D {
                    "ITE Tech. Inc.".to_string()
                } else if vid == 0x17EF {
                    "Lenovo".to_string()
                } else {
                    "Unknown".to_string()
                }
            } else {
                manufacturer
            },
            product_name: if product_name.is_empty() {
                if is_known_vendor {
                    "ITE / Lenovo RGB Controller".to_string()
                } else {
                    "HID Device".to_string()
                }
            } else {
                product_name
            },
            interface_number: iface,
            is_recommended,
        });
    }

    // On Linux, also enumerate USB devices via rusb in case hidraw isn't bound or lacks metadata
    #[cfg(target_os = "linux")]
    if let Ok(usb_devices) = rusb::devices() {
        for dev in usb_devices.iter() {
            if let Ok(desc) = dev.device_descriptor() {
                let vid = desc.vendor_id();
                let pid = desc.product_id();
                let is_known_vendor = vid == 0x048D || vid == 0x17EF;
                let already_present = devices.iter().any(|d| d.vendor_id == vid && d.product_id == pid);
                if is_known_vendor && !already_present && seen.insert((vid, pid, 1)) {
                    let (manufacturer, product_name) = dev
                        .open()
                        .ok()
                        .map(|handle| {
                            let m = handle
                                .read_manufacturer_string_ascii(&desc)
                                .unwrap_or_default();
                            let p = handle.read_product_string_ascii(&desc).unwrap_or_default();
                            (m, p)
                        })
                        .unwrap_or_default();

                    devices.push(HidDeviceSummary {
                        vendor_id: vid,
                        product_id: pid,
                        vendor_hex: format!("{:04X}", vid),
                        product_hex: format!("{:04X}", pid),
                        manufacturer: if manufacturer.trim().is_empty() {
                            if vid == 0x048D {
                                "ITE Tech. Inc.".to_string()
                            } else {
                                "Lenovo".to_string()
                            }
                        } else {
                            manufacturer.trim().to_string()
                        },
                        product_name: if product_name.trim().is_empty() {
                            "USB RGB Controller".to_string()
                        } else {
                            product_name.trim().to_string()
                        },
                        interface_number: 1,
                        is_recommended: true,
                    });
                }
            }
        }
    }

    devices.sort_by(|a, b| {
        b.is_recommended
            .cmp(&a.is_recommended)
            .then_with(|| (b.interface_number == 1).cmp(&(a.interface_number == 1)))
            .then_with(|| a.vendor_id.cmp(&b.vendor_id))
            .then_with(|| a.product_id.cmp(&b.product_id))
    });

    Ok(devices)
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Color { 
    pub r: u8, 
    pub g: u8, 
    pub b: u8 
}

impl Color {
    pub fn new(r: u8, g: u8, b: u8) -> Self { 
        Color { r, g, b } 
    }
    
    pub fn black() -> Self { 
        Color::new(0, 0, 0) 
    }
    
    pub fn white() -> Self { 
        Color::new(255, 255, 255) 
    }
    
    pub fn red() -> Self { 
        Color::new(255, 0, 0) 
    }
    
    pub fn green() -> Self { 
        Color::new(0, 255, 0) 
    }
    
    pub fn blue() -> Self { 
        Color::new(0, 0, 255) 
    }
    
    pub fn from_hsv(h: f32, s: f32, v: f32) -> Self {
        let h = h / 60.0;
        let i = h.floor() as i32 % 6;
        let f = h - h.floor();
        let p = v * (1.0 - s);
        let q = v * (1.0 - f * s);
        let t = v * (1.0 - (1.0 - f) * s);
        let (r, g, b) = match i {
            0 => (v, t, p), 
            1 => (q, v, p), 
            2 => (p, v, t),
            3 => (p, q, v), 
            4 => (t, p, v), 
            _ => (v, p, q),
        };
        Color::new((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
    }

    /// Legacy linear scale (kept for unit tests / internal uses)
    pub fn scale(&self, brightness: f32) -> Self {
        Color::new(
            (self.r as f32 * brightness.clamp(0.0, 1.0)) as u8,
            (self.g as f32 * brightness.clamp(0.0, 1.0)) as u8,
            (self.b as f32 * brightness.clamp(0.0, 1.0)) as u8,
        )
    }

    /// Perceptual brightness scaling to apply as the FINAL pass before HID write.
    /// Uses a simple gamma approximation (gamma = 2.2): multiplier = b^(1/2.2).
    /// This keeps perceived brightness approximately linear to the slider.
    pub fn perceptual_scale(&self, brightness: f32) -> Self {
        let b = brightness.clamp(0.0, 1.0);
        let m = if b <= 0.0 { 0.0 } else { b.powf(1.0 / 2.2) };
        Color::new(
            (self.r as f32 * m).round().clamp(0.0, 255.0) as u8,
            (self.g as f32 * m).round().clamp(0.0, 255.0) as u8,
            (self.b as f32 * m).round().clamp(0.0, 255.0) as u8,
        )
    }
    
    pub fn lerp(&self, other: &Color, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Color::new(
            (self.r as f32 + (other.r as f32 - self.r as f32) * t) as u8,
            (self.g as f32 + (other.g as f32 - self.g as f32) * t) as u8,
            (self.b as f32 + (other.b as f32 - self.b as f32) * t) as u8,
        )
    }
}


enum Transport {
    Hid(HidDevice),
    #[cfg(target_os = "linux")]
    Usb {
        handle: rusb::DeviceHandle<rusb::GlobalContext>,
        interface: u8,
    },
}

fn is_permission_error_msg(msg: &str) -> bool {
    let lc = msg.to_lowercase();
    lc.contains("permission denied")
        || lc.contains("eacces")
        || lc.contains("operation not permitted")
        || lc.contains("access")
}

pub struct LedController {
    transport: Option<Transport>,
    frame_buffer: [Color; NUM_ZONES],
    ui_frame: Arc<Mutex<Vec<Color>>>, //frontend-visible frame
    brightness: f32, // global brightness (0.0 - 1.0), applied as final pass
    vendor_id: u16,
    product_id: u16,
    backend_name: String,
    last_error: Option<String>,
    permission_error: bool,
    prefer_libusb: bool,
}

impl LedController {
    pub fn new(ui_frame: Arc<Mutex<Vec<Color>>>) -> Self {
        LedController { 
            transport: None, 
            frame_buffer: [Color::black(); NUM_ZONES],
            ui_frame,
            brightness: 1.0,
            vendor_id: DEFAULT_VID,
            product_id: DEFAULT_PID,
            backend_name: "none".to_string(),
            last_error: None,
            permission_error: false,
            prefer_libusb: false,
        }
        
    }

    /// Configure target USB Vendor ID and Product ID
    pub fn set_device_ids(&mut self, vendor_id: u16, product_id: u16) {
        if self.vendor_id != vendor_id || self.product_id != product_id {
            self.vendor_id = vendor_id;
            self.product_id = product_id;
            self.transport = None;
            self.backend_name = "none".to_string();
            self.last_error = None;
            self.permission_error = false;
        }
    }

    pub fn get_device_ids(&self) -> (u16, u16) {
        (self.vendor_id, self.product_id)
    }

    pub fn set_prefer_libusb(&mut self, prefer: bool) {
        if self.prefer_libusb != prefer {
            self.prefer_libusb = prefer;
            self.transport = None;
            self.backend_name = "none".to_string();
        }
    }

    pub fn connection_status(&self) -> ConnectionStatus {
        ConnectionStatus {
            connected: self.transport.is_some(),
            vendor_id: self.vendor_id,
            product_id: self.product_id,
            backend: self.backend_name.clone(),
            error: self.last_error.clone(),
            permission_error: self.permission_error,
            prefer_libusb: self.prefer_libusb,
        }
    }

    fn connect_hid(&mut self) -> Result<(), String> {
        let api = HidApi::new().map_err(|e| e.to_string())?;
        let mut last_open_err: Option<String> = None;

        // Collect all matching HID device infos and rank them:
        // interface 1 + vendor usage page (>= 0xFF00) first, then interface 1, then -1, then others.
        let mut candidates: Vec<_> = api
            .device_list()
            .filter(|d| d.vendor_id() == self.vendor_id && d.product_id() == self.product_id)
            .collect();

        candidates.sort_by_key(|d| {
            let iface = d.interface_number();
            let vendor_page = d.usage_page() >= 0xFF00;
            match (iface, vendor_page) {
                (1, true) => 0,
                (1, false) => 1,
                (-1, true) => 2,
                (-1, false) => 3,
                (_, true) => 4,
                _ => 5,
            }
        });

        for device_info in candidates {
            match api.open_path(device_info.path()) {
                Ok(dev) => {
                    self.transport = Some(Transport::Hid(dev));
                    self.backend_name = if cfg!(target_os = "linux") {
                        "hidraw".to_string()
                    } else {
                        "hidapi".to_string()
                    };
                    self.last_error = None;
                    self.permission_error = false;
                    return Ok(());
                }
                Err(e) => {
                    last_open_err = Some(e.to_string());
                }
            }
        }

        if let Some(err) = last_open_err {
            Err(err)
        } else {
            Err(format!(
                "LED device {:04X}:{:04X} not found in HID list",
                self.vendor_id, self.product_id
            ))
        }
    }

    #[cfg(target_os = "linux")]
    fn connect_usb_linux(&mut self) -> Result<(), String> {
        let devices = rusb::devices().map_err(|e| format!("libusb init failed: {}", e))?;
        let mut last_err: Option<String> = None;

        for dev in devices.iter() {
            let desc = match dev.device_descriptor() {
                Ok(d) => d,
                Err(_) => continue,
            };
            if desc.vendor_id() != self.vendor_id || desc.product_id() != self.product_id {
                continue;
            }

            let mut target_iface: Option<u8> = None;
            if let Ok(config) = dev.active_config_descriptor() {
                // Prefer interface 1 (the Lenovo/ITE RGB lighting interface)
                for iface in config.interfaces() {
                    if iface.number() == 1 {
                        target_iface = Some(1);
                        break;
                    }
                }
                // Fallback: pick any HID interface (class 3) that is not boot keyboard (protocol 1)
                if target_iface.is_none() {
                    for iface in config.interfaces() {
                        for idesc in iface.descriptors() {
                            if idesc.class_code() == 3 && idesc.protocol_code() != 1 {
                                target_iface = Some(iface.number());
                                break;
                            }
                        }
                        if target_iface.is_some() {
                            break;
                        }
                    }
                }
            }
            let iface_num = target_iface.unwrap_or(1);

            match dev.open() {
                Ok(mut handle) => {
                    let _ = handle.set_auto_detach_kernel_driver(true);
                    match handle.claim_interface(iface_num) {
                        Ok(()) => {
                            self.transport = Some(Transport::Usb {
                                handle,
                                interface: iface_num,
                            });
                            self.backend_name = "libusb".to_string();
                            self.last_error = None;
                            self.permission_error = false;
                            return Ok(());
                        }
                        Err(e) => {
                            last_err = Some(format!(
                                "Failed to claim USB interface {}: {}",
                                iface_num, e
                            ));
                        }
                    }
                }
                Err(e) => {
                    last_err = Some(format!("Failed to open USB device: {}", e));
                }
            }
        }

        Err(last_err.unwrap_or_else(|| {
            format!(
                "USB device {:04X}:{:04X} not found via libusb",
                self.vendor_id, self.product_id
            )
        }))
    }

    /// Connect to the RGB keyboard controller
    pub fn connect(&mut self) -> Result<(), String> {
        self.transport = None;
        self.backend_name = "none".to_string();

        #[cfg(target_os = "linux")]
        if self.prefer_libusb {
            match self.connect_usb_linux() {
                Ok(()) => return Ok(()),
                Err(usb_err) => {
                    if let Ok(()) = self.connect_hid() {
                        return Ok(());
                    }
                    self.permission_error = is_permission_error_msg(&usb_err);
                    self.last_error = Some(usb_err.clone());
                    return Err(usb_err);
                }
            }
        }

        match self.connect_hid() {
            Ok(()) => Ok(()),
            Err(hid_err) => {
                #[cfg(target_os = "linux")]
                {
                    match self.connect_usb_linux() {
                        Ok(()) => return Ok(()),
                        Err(usb_err) => {
                            let combined = if is_permission_error_msg(&hid_err)
                                || is_permission_error_msg(&usb_err)
                            {
                                self.permission_error = true;
                                format!(
                                    "Permission denied for {:04X}:{:04X} (hidraw: {}; libusb: {}). Install udev rules to grant access.",
                                    self.vendor_id, self.product_id, hid_err, usb_err
                                )
                            } else {
                                self.permission_error = false;
                                format!("{} (libusb fallback: {})", hid_err, usb_err)
                            };
                            self.last_error = Some(combined.clone());
                            return Err(combined);
                        }
                    }
                }
                #[cfg(not(target_os = "linux"))]
                {
                    self.permission_error = is_permission_error_msg(&hid_err);
                    self.last_error = Some(hid_err.clone());
                    Err(hid_err)
                }
            }
        }
    }

    /// Send a raw HID Feature Report buffer (first byte = Report ID)
    fn send_feature_report_raw(&mut self, buf: &[u8]) -> Result<(), String> {
        let hid_err: Option<String> = match self.transport.as_ref() {
            None => return Err("Not connected".to_string()),
            Some(Transport::Hid(dev)) => {
                match dev.send_feature_report(buf) {
                    Ok(()) => {
                        self.last_error = None;
                        return Ok(());
                    }
                    Err(e) => Some(e.to_string()),
                }
            }
            #[cfg(target_os = "linux")]
            Some(Transport::Usb { handle, interface }) => {
                let report_id = buf[0] as u16;
                let request_type = rusb::request_type(
                    rusb::Direction::Out,
                    rusb::RequestType::Class,
                    rusb::Recipient::Interface,
                );
                let w_value = 0x0300 | report_id; // 0x03 = Feature Report
                match handle.write_control(
                    request_type,
                    0x09, // SET_REPORT
                    w_value,
                    *interface as u16,
                    buf,
                    Duration::from_millis(500),
                ) {
                    Ok(_) => {
                        self.last_error = None;
                        return Ok(());
                    }
                    Err(e) => {
                        let msg = format!("libusb SET_REPORT failed: {}", e);
                        self.transport = None;
                        self.backend_name = "none".to_string();
                        self.permission_error = is_permission_error_msg(&msg);
                        self.last_error = Some(msg.clone());
                        return Err(msg);
                    }
                }
            }
        };

        // If hidraw failed on Linux, automatically fall back to libusb and retry once
        if let Some(err) = hid_err {
            #[cfg(target_os = "linux")]
            {
                self.transport = None;
                self.backend_name = "none".to_string();
                if self.connect_usb_linux().is_ok() {
                    if let Some(Transport::Usb { handle, interface }) = self.transport.as_ref() {
                        let report_id = buf[0] as u16;
                        let request_type = rusb::request_type(
                            rusb::Direction::Out,
                            rusb::RequestType::Class,
                            rusb::Recipient::Interface,
                        );
                        if handle
                            .write_control(
                                request_type,
                                0x09,
                                0x0300 | report_id,
                                *interface as u16,
                                buf,
                                Duration::from_millis(500),
                            )
                            .is_ok()
                        {
                            self.prefer_libusb = true;
                            self.last_error = None;
                            return Ok(());
                        }
                    }
                }
            }

            self.transport = None;
            self.backend_name = "none".to_string();
            self.permission_error = is_permission_error_msg(&err);
            self.last_error = Some(err.clone());
            return Err(err);
        }

        Ok(())
    }

    /// Set global brightness (0.0 - 1.0). This is applied only when writing to the device/UI frame.
    pub fn set_brightness(&mut self, b: f32) {
        self.brightness = b.clamp(0.0, 1.0);
    }

    /// Read current global brightness
    pub fn brightness(&self) -> f32 {
        self.brightness
    }

    /// Check if the controller is connected
    pub fn is_connected(&self) -> bool { 
        self.transport.is_some() 
    }

    /// Disconnect from the device
    pub fn disconnect(&mut self) {
        self.transport = None;
        self.backend_name = "none".to_string();
    }

    // ===================================================================
    // BUFFER MANAGEMENT
    // ===================================================================

    /// Set a specific zone color in the frame buffer (does not send to device)
    pub fn set_zone(&mut self, zone: usize, color: Color) {
        if zone < NUM_ZONES { 
            self.frame_buffer[zone] = color; 
        }
    }

    /// Get the color of a specific zone from the frame buffer
    pub fn get_zone(&self, zone: usize) -> Color {
        self.frame_buffer.get(zone).cloned().unwrap_or(Color::black())
    }
    
    /// Get a reference to the entire frame buffer
    pub fn get_buffer(&self) -> &[Color; NUM_ZONES] {
        &self.frame_buffer
    }
    
    /// Get the frame buffer as a Vec (useful for cloning/sending to frontend)
    pub fn get_buffer_vec(&self) -> Vec<Color> {
        self.frame_buffer.to_vec()
    }
    
    /// Set the entire frame buffer
    pub fn set_buffer(&mut self, buffer: [Color; NUM_ZONES]) {
        self.frame_buffer = buffer;
    }

    /// Fill the entire frame buffer with a single color (does not send to device)
    pub fn fill(&mut self, color: Color) {
        self.frame_buffer = [color; NUM_ZONES];
    }

    // ===================================================================
    // COMMAND 0x05: ZONE RANGE (Efficient for solid colors/ranges)
    // ===================================================================

    /// Set a range of zones to a specific color using command 0x05
    /// This command applies immediately and is more efficient for solid colors
    /// 
    /// Format: [0x05, 0x01, start_zone, 0x00, end_zone, 0x00, R, G, B, 0x01]
    /// 
    /// # Arguments
    /// * `start` - Starting zone (0-23)
    /// * `end` - Ending zone (0-23)
    /// * `color` - RGB color to apply
    pub fn set_range(&mut self, start: u8, end: u8, color: Color) -> Result<(), String> {
        if start > 23 || end > 23 || start > end {
            return Err(format!("Invalid zone range: {}-{}", start, end));
        }
        
        if !self.is_connected() {
            return Err("Not connected".to_string());
        }

        // Compute perceptually-scaled color for the device/UI (do NOT replace logical buffer)
        let scaled = color.perceptual_scale(self.brightness);
        
        let mut buf = vec![
            0x05,     // Command: Vendor lighting
            0x01,     // Subcommand: Zone range RGB
            start,    // Start zone index
            0x00,     // Reserved (must be zero)
            end,      // End zone index
            0x00,     // Reserved (must be zero)
            scaled.r,  // Red (0-255)
            scaled.g,  // Green (0-255)
            scaled.b,  // Blue (0-255)
            0x01,     // Apply/Commit (1 = apply immediately)
        ];
        
        buf.resize(PACKET_SIZE, 0);
        self.send_feature_report_raw(&buf)?;
        
        // Update internal frame buffer (logical color) to keep state synchronized
        for i in start..=end {
            self.frame_buffer[i as usize] = color;
        }
        
        // Update frontend-visible frame with SCALED colors so the UI matches the device
        let mut frame = self.ui_frame.lock().unwrap();
        for i in start..=end{
            frame[i as usize] = scaled;
        }
        Ok(())
    }
    
    /// Set all zones to a single color instantly using command 0x05
    pub fn set_all_instant(&mut self, color: Color) -> Result<(), String> {
        self.set_range(0, 23, color)
    }

    // ===================================================================
    // COMMAND 0x04: INDIVIDUAL ZONES (For complex patterns)
    // ===================================================================

    /// Send a packet with 8 individual zone colors using command 0x04
    /// 
    /// Format: [0x04, 0x08, commit_flag, zone_indices (16 bytes), color_data (32 bytes)]
    /// - Byte 0: 0x04 (Command)
    /// - Byte 1: 0x08 (Number of zones, always 8)
    /// - Byte 2: 0x00 or 0x01 (Commit flag - set to 1 for last packet)
    /// - Bytes 3-18: Zone indices (8 zones × 2 bytes: zone_id, 0x00)
    /// - Bytes 19-50: Color data (8 zones × 4 bytes: R, G, B, 0x01)
    /// 
    /// # Arguments
    /// * `zone_start` - Starting zone index (0, 8, or 16)
    /// * `colors` - Array of exactly 8 colors
    /// * `commit` - Set to true for the last packet to apply changes
    fn send_zone_packet(&mut self, zone_start: u8, colors: &[Color; 8], commit: bool) -> Result<(), String> {
        if !self.is_connected() {
            return Err("Not connected".to_string());
        }
        
        let mut buf = vec![
            0x04,                             // Command
            0x08,                             // Number of zones (always 8)
            if commit { 0x01 } else { 0x00 }, // Commit flag
        ];
        
        // Add zone indices (8 zones, 2 bytes each)
        for i in 0..8 {
            buf.push(zone_start + i);  // Zone ID
            buf.push(0x00);            // Spacer
        }
        
        // Add color data (8 zones, 4 bytes each)
        for color in colors {
            buf.push(color.r);  // Red
            buf.push(color.g);  // Green
            buf.push(color.b);  // Blue
            buf.push(0x01);     // Color commit bit
        }
        
        buf.resize(PACKET_SIZE, 0);
        self.send_feature_report_raw(&buf)?;
        Ok(())
    }

    /// Flush the frame buffer to the device using command 0x04
    /// Sends all 24 zones in 3 packets (8 zones each)
    /// The last packet has the commit flag set to apply changes
    pub fn flush_buffered(&mut self) -> Result<(), String> {
        // Prepare color arrays for each packet (logical colors)
        let mut colors_0_7 = [Color::black(); 8];
        let mut colors_8_15 = [Color::black(); 8];
        let mut colors_16_23 = [Color::black(); 8];
        
        colors_0_7.copy_from_slice(&self.frame_buffer[0..8]);
        colors_8_15.copy_from_slice(&self.frame_buffer[8..16]);
        colors_16_23.copy_from_slice(&self.frame_buffer[16..24]);

        // Create SCALED copies for sending (perceptual scaling)
        let mut scaled_0_7 = [Color::black(); 8];
        let mut scaled_8_15 = [Color::black(); 8];
        let mut scaled_16_23 = [Color::black(); 8];

        for i in 0..8 {
            scaled_0_7[i] = colors_0_7[i].perceptual_scale(self.brightness);
            scaled_8_15[i] = colors_8_15[i].perceptual_scale(self.brightness);
            scaled_16_23[i] = colors_16_23[i].perceptual_scale(self.brightness);
        }

        // Send zones using SCALED data
        self.send_zone_packet(0, &scaled_0_7, false)?;
        self.send_zone_packet(8, &scaled_8_15, false)?;
        self.send_zone_packet(16, &scaled_16_23, true)?;

        // Update frontend-visible frame with SCALED colors (so UI matches device)
        let mut frame = self.ui_frame.lock().unwrap();
        frame.clear();
        frame.extend_from_slice(&[
            scaled_0_7[0], scaled_0_7[1], scaled_0_7[2], scaled_0_7[3], scaled_0_7[4], scaled_0_7[5], scaled_0_7[6], scaled_0_7[7],
            scaled_8_15[0], scaled_8_15[1], scaled_8_15[2], scaled_8_15[3], scaled_8_15[4], scaled_8_15[5], scaled_8_15[6], scaled_8_15[7],
            scaled_16_23[0], scaled_16_23[1], scaled_16_23[2], scaled_16_23[3], scaled_16_23[4], scaled_16_23[5], scaled_16_23[6], scaled_16_23[7],
        ]);
        
        Ok(())
    }

    /// Clear all zones (set to black) using command 0x05
    pub fn clear(&mut self) -> Result<(), String> {
        self.frame_buffer = [Color::black(); NUM_ZONES];
        self.set_all_instant(Color::black())
    }
}



// ===================================================================
// TESTS
// ===================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_color_creation() {
        let red = Color::red();
        assert_eq!(red.r, 255);
        assert_eq!(red.g, 0);
        assert_eq!(red.b, 0);
    }

    #[test]
    fn test_color_hsv() {
        let red = Color::from_hsv(0.0, 1.0, 1.0);
        assert_eq!(red.r, 255);
        
        let green = Color::from_hsv(120.0, 1.0, 1.0);
        assert_eq!(green.g, 255);
        
        let blue = Color::from_hsv(240.0, 1.0, 1.0);
        assert_eq!(blue.b, 255);
    }

    #[test]
    fn test_color_scale() {
        let white = Color::white();
        let half = white.scale(0.5);
        assert!(half.r > 120 && half.r < 130);
    }

    #[test]
    fn test_perceptual_scale() {
        // perceptual scaling at 0.5 should be noticeably brighter than linear 0.5
        let white = Color::white();
        let p = white.perceptual_scale(0.5);
        // Expect approx 186 (0.5^(1/2.2) * 255 ≈ 186)
        assert!(p.r > 180 && p.r < 195, "perceptual scale produced {}", p.r);
    }

    #[test]
    fn test_color_lerp() {
        let black = Color::black();
        let white = Color::white();
        let gray = black.lerp(&white, 0.5);
        assert!(gray.r > 120 && gray.r < 130);
    }

    #[test]
    fn test_buffer_operations() {
        let ui_frame = Arc::new(Mutex::new(vec![Color::black(); NUM_ZONES]));
        let mut controller = LedController::new(ui_frame);
        
        controller.set_zone(0, Color::red());
        assert_eq!(controller.get_zone(0), Color::red());
        
        controller.fill(Color::blue());
        assert_eq!(controller.get_zone(0), Color::blue());
        assert_eq!(controller.get_zone(23), Color::blue());
    }
}