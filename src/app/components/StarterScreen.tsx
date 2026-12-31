"use client";

import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/tauri";
import {
  Sparkles,
  Usb,
  RefreshCw,
  ArrowRight,
  CheckCircle2,
  Cpu,
  Power,
  AlertCircle,
} from "lucide-react";

interface AppSettings {
  auto_fix_on_startup: boolean;
  startup_delay_seconds: number;
  fix_on_app_launch: boolean;
  brightness_level?: number;
  ambient_sample_top_fraction?: number;
  ambient_sample_left_fraction?: number;
  ambient_sample_width_fraction?: number;
  vendor_id?: number;
  product_id?: number;
  has_completed_onboarding?: boolean;
  launch_at_startup?: boolean;
}

interface HidDeviceSummary {
  vendor_id: number;
  product_id: number;
  vendor_hex: string;
  product_hex: string;
  manufacturer: string;
  product_name: string;
  interface_number: number;
  is_recommended: boolean;
}

export default function StarterScreen() {
  const [visible, setVisible] = useState(false);
  const [step, setStep] = useState<1 | 2>(1);
  const [settings, setSettings] = useState<AppSettings | null>(null);

  const [devices, setDevices] = useState<HidDeviceSummary[]>([]);
  const [scanning, setScanning] = useState(false);
  const [vendorHex, setVendorHex] = useState("048D");
  const [productHex, setProductHex] = useState("C195");
  const [launchAtStartup, setLaunchAtStartup] = useState(true);
  const [platform, setPlatform] = useState("windows");
  const [needsUdevFix, setNeedsUdevFix] = useState(false);
  const [fixingUdev, setFixingUdev] = useState(false);
  const [statusMsg, setStatusMsg] = useState<{
    type: "info" | "success" | "error";
    text: string;
  } | null>(null);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    (async () => {
      try {
        invoke<string>("get_platform").then(setPlatform).catch(() => {});
        const s = await invoke<AppSettings>("get_settings");
        setSettings(s);
        if (typeof s.vendor_id === "number") {
          setVendorHex(s.vendor_id.toString(16).toUpperCase().padStart(4, "0"));
        }
        if (typeof s.product_id === "number") {
          setProductHex(s.product_id.toString(16).toUpperCase().padStart(4, "0"));
        }
        if (typeof s.launch_at_startup === "boolean") {
          setLaunchAtStartup(s.launch_at_startup);
        }
        if (!s.has_completed_onboarding) {
          setVisible(true);
        }
      } catch {
        // Not running in Tauri or settings unavailable
      }
    })();

    const openHandler = () => {
      setStep(1);
      setVisible(true);
    };
    window.addEventListener("open-starter-screen", openHandler);
    return () => window.removeEventListener("open-starter-screen", openHandler);
  }, []);

  useEffect(() => {
    if (visible && step === 2) {
      scanDevices();
    }
  }, [visible, step]);

  async function scanDevices() {
    setScanning(true);
    setStatusMsg({ type: "info", text: "Scanning USB HID controllers..." });
    try {
      const found = await invoke<HidDeviceSummary[]>("scan_hid_devices");
      setDevices(found);

      const recommended =
        found.find((d) => d.is_recommended) ||
        found.find((d) => d.interface_number === 1);

      if (recommended) {
        setVendorHex(recommended.vendor_hex);
        setProductHex(recommended.product_hex);
        setStatusMsg({
          type: "success",
          text: `Auto-detected ${recommended.manufacturer} (${recommended.vendor_hex}:${recommended.product_hex})`,
        });
      } else if (found.length > 0) {
        setStatusMsg({
          type: "info",
          text: `Found ${found.length} HID device(s). Select your keyboard controller or verify IDs below.`,
        });
      } else {
        setStatusMsg({
          type: "error",
          text: "No HID devices detected. You can still enter IDs manually.",
        });
      }
    } catch (err) {
      setStatusMsg({
        type: "error",
        text: `Device scan failed: ${err}`,
      });
    } finally {
      setScanning(false);
    }
  }

  async function handleFinish(skipDeviceCheck = false) {
    const cleanVid = vendorHex.replace(/^0x/i, "").trim();
    const cleanPid = productHex.replace(/^0x/i, "").trim();
    const vid = parseInt(cleanVid, 16);
    const pid = parseInt(cleanPid, 16);

    if (
      !skipDeviceCheck &&
      (Number.isNaN(vid) ||
        Number.isNaN(pid) ||
        cleanVid.length === 0 ||
        cleanPid.length === 0 ||
        vid > 0xffff ||
        pid > 0xffff)
    ) {
      setStatusMsg({
        type: "error",
        text: "Please enter valid 4-digit hexadecimal Vendor and Product IDs (e.g. 048D / C195).",
      });
      return;
    }

    setSaving(true);
    try {
      const updated: AppSettings = {
        ...(settings || {
          auto_fix_on_startup: false,
          startup_delay_seconds: 60,
          fix_on_app_launch: true,
        }),
        vendor_id: Number.isNaN(vid) ? 0x048d : vid,
        product_id: Number.isNaN(pid) ? 0xc195 : pid,
        has_completed_onboarding: true,
        launch_at_startup: launchAtStartup,
      };

      await invoke("save_settings", { settings: updated });
      await invoke("set_app_autostart", { enabled: launchAtStartup });

      if (!skipDeviceCheck) {
        try {
          const msg = await invoke<string>("set_device_ids", {
            vendorId: updated.vendor_id,
            productId: updated.product_id,
          });
          setNeedsUdevFix(false);
          setStatusMsg({ type: "success", text: msg });
        } catch (connErr) {
          const errText = String(connErr);
          const isPerm =
            platform === "linux" &&
            (errText.toLowerCase().includes("permission") ||
              errText.toLowerCase().includes("access") ||
              errText.toLowerCase().includes("udev"));
          setNeedsUdevFix(isPerm);
          setStatusMsg({
            type: "error",
            text: `${errText} — Fix the issue and click "Connect & Finish" again, or click "Skip" to continue offline.`,
          });
          setSettings(updated);
          return;
        }
      }

      setSettings(updated);
      setVisible(false);
    } catch (err) {
      setStatusMsg({ type: "error", text: `Failed to save setup: ${err}` });
    } finally {
      setSaving(false);
    }
  }

  async function handleFixUdev() {
    setFixingUdev(true);
    try {
      const res = await invoke<string>("install_linux_udev_rules");
      setNeedsUdevFix(false);
      setStatusMsg({ type: "success", text: res });
    } catch (err) {
      setStatusMsg({
        type: "error",
        text: `${err}. Run manually: sudo cp linux/99-lenovo-rgb-keyboard.rules /etc/udev/rules.d/ && sudo udevadm control --reload-rules && sudo udevadm trigger`,
      });
    } finally {
      setFixingUdev(false);
    }
  }

  if (!visible) return null;

  return (
    <div className="fixed inset-0 z-50 bg-[#050505]/95 backdrop-blur-md flex items-center justify-center p-6">
      <div className="w-full max-w-2xl border border-zinc-800 bg-[#0a0a0a] shadow-2xl overflow-hidden">
        {/* Progress Header */}
        <div className="px-8 py-5 border-b border-zinc-900 flex items-center justify-between">
          <div className="flex items-center gap-3">
            <div className="w-2 h-2 bg-white rounded-full" />
            <span className="text-[10px] font-bold uppercase tracking-[0.3em] text-zinc-400">
              Setup_Wizard // Step {step} of 2
            </span>
          </div>
          <div className="flex items-center gap-2">
            <span
              className={`h-1 w-8 transition-colors ${
                step >= 1 ? "bg-white" : "bg-zinc-800"
              }`}
            />
            <span
              className={`h-1 w-8 transition-colors ${
                step >= 2 ? "bg-white" : "bg-zinc-800"
              }`}
            />
          </div>
        </div>

        {step === 1 ? (
          <div className="p-8 md:p-10 space-y-8">
            <div className="space-y-3">
              <div className="inline-flex items-center gap-2 px-3 py-1 border border-zinc-800 bg-zinc-900/50 text-[10px] uppercase tracking-[0.25em] text-zinc-400">
                <Sparkles size={12} />
                <span>Legion 5 &amp; LOQ 24-Zone RGB</span>
              </div>
              <h1 className="text-3xl md:text-4xl font-extralight tracking-tight text-white">
                Welcome to <span className="italic font-light">24-Zone Controller</span>
              </h1>
              <p className="text-xs text-zinc-400 leading-relaxed max-w-xl">
                Direct low-level HID lighting control for your 24-zone RGB keyboard.
                Customize per-zone effects, audio-reactive sparkles, typing ripples,
                and system telemetry — running quietly in your system tray.
              </p>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-3 gap-4">
              <div className="p-4 border border-zinc-900 bg-zinc-950/60 space-y-2">
                <Cpu size={16} className="text-zinc-300" />
                <h3 className="text-[11px] font-semibold uppercase tracking-wider text-white">
                  24-Zone Engine
                </h3>
                <p className="text-[11px] text-zinc-500 leading-relaxed">
                  Horizon, Aurora, Typing Ripple, Audio Sparkle, and hardware telemetry.
                </p>
              </div>
              <div className="p-4 border border-zinc-900 bg-zinc-950/60 space-y-2">
                <Usb size={16} className="text-zinc-300" />
                <h3 className="text-[11px] font-semibold uppercase tracking-wider text-white">
                  Auto USB Detection
                </h3>
                <p className="text-[11px] text-zinc-500 leading-relaxed">
                  Automatically fetches your keyboard&apos;s Vendor &amp; Product IDs.
                </p>
              </div>
              <div className="p-4 border border-zinc-900 bg-zinc-950/60 space-y-2">
                <Power size={16} className="text-zinc-300" />
                <h3 className="text-[11px] font-semibold uppercase tracking-wider text-white">
                  Always Ready
                </h3>
                <p className="text-[11px] text-zinc-500 leading-relaxed">
                  Single-instance protection and automatic launch at system startup.
                </p>
              </div>
            </div>

            <div className="flex items-center justify-end pt-2">
              <button
                onClick={() => setStep(2)}
                className="inline-flex items-center gap-3 px-6 py-3.5 bg-white text-black text-[11px] font-black uppercase tracking-[0.25em] hover:bg-zinc-200 transition-colors cursor-pointer"
              >
                <span>Get Started</span>
                <ArrowRight size={14} />
              </button>
            </div>
          </div>
        ) : (
          <div className="p-8 md:p-10 space-y-6">
            <div className="flex items-start justify-between gap-4">
              <div className="space-y-1">
                <h2 className="text-2xl font-extralight tracking-tight text-white">
                  Keyboard Hardware IDs
                </h2>
                <p className="text-xs text-zinc-500">
                  Vendor ID (VID) and Product ID (PID) are fetched automatically from connected USB HID devices.
                </p>
              </div>
              <button
                onClick={scanDevices}
                disabled={scanning}
                className="shrink-0 inline-flex items-center gap-2 px-3 py-2 border border-zinc-800 text-[10px] uppercase tracking-widest text-zinc-300 hover:border-zinc-600 hover:text-white disabled:opacity-50 transition-colors cursor-pointer"
              >
                <RefreshCw size={12} className={scanning ? "animate-spin" : ""} />
                <span>{scanning ? "Scanning..." : "Re-scan"}</span>
              </button>
            </div>

            {statusMsg && (
              <div
                className={`px-4 py-2.5 border text-[11px] font-mono flex flex-col gap-2 ${
                  statusMsg.type === "success"
                    ? "border-emerald-900/70 bg-emerald-950/20 text-emerald-300"
                    : statusMsg.type === "error"
                    ? "border-red-900/70 bg-red-950/20 text-red-300"
                    : "border-zinc-800 bg-zinc-900/40 text-zinc-300"
                }`}
              >
                <div className="flex items-center gap-2">
                  {statusMsg.type === "success" ? (
                    <CheckCircle2 size={14} className="shrink-0" />
                  ) : statusMsg.type === "error" ? (
                    <AlertCircle size={14} className="shrink-0" />
                  ) : (
                    <Usb size={14} className="shrink-0" />
                  )}
                  <span className="break-words">{statusMsg.text}</span>
                </div>
                {needsUdevFix && (
                  <div className="flex items-center gap-3 pt-1">
                    <button
                      type="button"
                      onClick={handleFixUdev}
                      disabled={fixingUdev}
                      className="px-3 py-1.5 bg-white text-black text-[10px] font-bold uppercase tracking-widest hover:bg-zinc-200 disabled:opacity-50 cursor-pointer"
                    >
                      {fixingUdev ? "Installing udev rules..." : "Fix Linux Permissions (udev)"}
                    </button>
                  </div>
                )}
              </div>
            )}

            {/* VID / PID Inputs */}
            <div className="grid grid-cols-2 gap-4">
              <div className="space-y-1.5">
                <label className="text-[10px] uppercase tracking-[0.2em] text-zinc-500 font-bold">
                  Vendor ID (Hex)
                </label>
                <div className="flex items-center border border-zinc-800 bg-zinc-950 px-3">
                  <span className="text-xs font-mono text-zinc-600 mr-1">0x</span>
                  <input
                    type="text"
                    maxLength={4}
                    value={vendorHex}
                    onChange={(e) => setVendorHex(e.target.value.toUpperCase())}
                    placeholder="048D"
                    className="w-full py-2.5 bg-transparent text-sm font-mono text-white outline-none"
                  />
                </div>
              </div>
              <div className="space-y-1.5">
                <label className="text-[10px] uppercase tracking-[0.2em] text-zinc-500 font-bold">
                  Product ID (Hex)
                </label>
                <div className="flex items-center border border-zinc-800 bg-zinc-950 px-3">
                  <span className="text-xs font-mono text-zinc-600 mr-1">0x</span>
                  <input
                    type="text"
                    maxLength={4}
                    value={productHex}
                    onChange={(e) => setProductHex(e.target.value.toUpperCase())}
                    placeholder="C195"
                    className="w-full py-2.5 bg-transparent text-sm font-mono text-white outline-none"
                  />
                </div>
              </div>
            </div>

            {/* Detected HID Devices List */}
            <div className="space-y-2">
              <div className="text-[10px] uppercase tracking-[0.2em] text-zinc-500 font-bold">
                Detected HID Devices ({devices.length})
              </div>
              <div className="max-h-36 overflow-y-auto border border-zinc-900 divide-y divide-zinc-900 bg-zinc-950/50">
                {devices.length === 0 ? (
                  <div className="p-4 text-[11px] text-zinc-600 text-center">
                    {scanning ? "Scanning USB bus..." : "No HID devices listed."}
                  </div>
                ) : (
                  devices.map((d, idx) => {
                    const selected =
                      d.vendor_hex === vendorHex && d.product_hex === productHex;
                    return (
                      <button
                        key={`${d.vendor_hex}-${d.product_hex}-${d.interface_number}-${idx}`}
                        type="button"
                        onClick={() => {
                          setVendorHex(d.vendor_hex);
                          setProductHex(d.product_hex);
                        }}
                        className={`w-full px-3.5 py-2.5 flex items-center justify-between text-left transition-colors cursor-pointer ${
                          selected
                            ? "bg-zinc-900 text-white"
                            : "hover:bg-zinc-900/50 text-zinc-400"
                        }`}
                      >
                        <div className="min-w-0 pr-3">
                          <div className="text-xs font-medium truncate flex items-center gap-2">
                            <span>{d.product_name}</span>
                            {d.is_recommended && (
                              <span className="px-1.5 py-0.5 text-[9px] font-mono uppercase bg-white text-black font-bold">
                                Recommended
                              </span>
                            )}
                          </div>
                          <div className="text-[10px] text-zinc-600 truncate">
                            {d.manufacturer} · Interface {d.interface_number}
                          </div>
                        </div>
                        <span className="text-xs font-mono text-zinc-300 shrink-0">
                          {d.vendor_hex}:{d.product_hex}
                        </span>
                      </button>
                    );
                  })
                )}
              </div>
            </div>

            {/* Startup Launch Toggle */}
            <div className="flex items-center justify-between py-3 px-4 border border-zinc-900 bg-zinc-950/60">
              <div>
                <div className="text-xs font-medium text-zinc-200">
                  Launch at System Startup
                </div>
                <div className="text-[10px] text-zinc-500">
                  Automatically start in the background when you log in
                </div>
              </div>
              <button
                type="button"
                onClick={() => setLaunchAtStartup(!launchAtStartup)}
                className={`w-10 h-5 flex items-center px-1 transition-colors duration-200 cursor-pointer ${
                  launchAtStartup ? "bg-white" : "bg-zinc-800"
                }`}
              >
                <div
                  className={`w-3 h-3 transition-transform duration-200 ${
                    launchAtStartup
                      ? "translate-x-5 bg-black"
                      : "translate-x-0 bg-zinc-500"
                  }`}
                />
              </button>
            </div>

            <div className="flex items-center justify-between pt-2">
              <button
                type="button"
                onClick={() => setStep(1)}
                className="px-4 py-2.5 text-[10px] uppercase tracking-[0.2em] text-zinc-500 hover:text-white transition-colors cursor-pointer"
              >
                ← Back
              </button>
              <div className="flex items-center gap-3">
                <button
                  type="button"
                  onClick={() => handleFinish(true)}
                  disabled={saving}
                  className="px-4 py-2.5 text-[10px] uppercase tracking-[0.2em] text-zinc-500 hover:text-zinc-300 transition-colors cursor-pointer"
                >
                  Skip
                </button>
                <button
                  type="button"
                  onClick={() => handleFinish(false)}
                  disabled={saving}
                  className="inline-flex items-center gap-2 px-6 py-3 bg-white text-black text-[11px] font-black uppercase tracking-[0.25em] hover:bg-zinc-200 disabled:opacity-50 transition-colors cursor-pointer"
                >
                  <span>{saving ? "Connecting..." : "Connect & Finish"}</span>
                  <CheckCircle2 size={14} />
                </button>
              </div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
