//! Spout output (Windows): publishes the composition as a named Spout sender — the
//! counterpart of `syphon_out` on macOS. In this fork the consumer is openDJ's output
//! window, which composites the sender texture under its lyrics/cover overlays.
//!
//! This is the staging path: the shared BGRA8 target is read back to the CPU
//! ([`Engine::read_target`], blocking) and handed to Spout as a pixel image. It works
//! regardless of the wgpu backend (DX12/Vulkan/GL) at the cost of one GPU->CPU copy
//! per frame (~3.7 MB at 720p). The zero-copy path (`Sender::send_texture` on the
//! sender's own D3D11 device) is measured separately in the fork spike; see FORK_PLAN.md.

use openvj_render::Engine;

/// Whether Spout output exists on this platform.
pub const AVAILABLE: bool = cfg!(target_os = "windows");

/// The Spout sender name other apps connect to.
pub const SENDER_NAME: &str = "openVJ";

/// Owns the Spout DX sender; mirrors [`crate::syphon_out::SyphonOutput`]'s shape so the
/// render loop can drive both with the same before/after calls.
pub struct SpoutOutput {
    #[cfg(windows)]
    sender: Option<spout2::dx::Sender>,
    enabled: bool,
    error: Option<String>,
}

impl SpoutOutput {
    pub fn new() -> Self {
        Self {
            #[cfg(windows)]
            sender: None,
            // On by default on Windows (like Syphon on macOS); OPENVJ_NO_SPOUT=1 kills it.
            enabled: AVAILABLE && std::env::var_os("OPENVJ_NO_SPOUT").is_none(),
            error: None,
        }
    }

    /// Turns output on or off. Turning it off drops the sender, which unregisters the
    /// Spout name so receivers disconnect cleanly.
    pub fn set_enabled(&mut self, on: bool) {
        self.enabled = on && AVAILABLE;
        #[cfg(windows)]
        if !self.enabled {
            self.sender = None;
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Whether frames are actually flowing. The DX sender exposes no receiver count,
    /// so this reports "sender created and has published at least one frame".
    pub fn is_receiving(&self) -> bool {
        #[cfg(windows)]
        return self.sender.as_ref().is_some_and(|s| s.is_initialized());
        #[cfg(not(windows))]
        false
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Creates the sender on first use and asks the engine to render the shared-output
    /// target. Must run *after* `SyphonOutput::before_render` on Windows (Syphon's
    /// Windows stub clears the shared-output flag), and is a no-op off Windows so the
    /// macOS Syphon path is untouched.
    #[allow(unused_variables)]
    pub fn before_render(&mut self, engine: &mut Engine) {
        if !AVAILABLE {
            return;
        }
        #[cfg(windows)]
        {
            if self.enabled && self.sender.is_none() && self.error.is_none() {
                match spout2::dx::Sender::new(SENDER_NAME) {
                    Ok(mut sender) => {
                        sender.set_format(87); // DXGI_FORMAT_B8G8R8A8_UNORM
                        self.sender = Some(sender);
                    }
                    Err(e) => {
                        let msg = format!("Spout sender: {e}");
                        eprintln!("[openvj] {msg}");
                        self.error = Some(msg);
                    }
                }
            }
            engine.set_shared_output(self.sender.is_some());
        }
    }

    /// Publishes the frame rendered into the shared-output target.
    #[allow(unused_variables)]
    pub fn after_render(&mut self, engine: &Engine) {
        if !AVAILABLE {
            return;
        }
        #[cfg(windows)]
        {
            if self.sender.is_none() {
                return;
            }
            let Some(target) = engine.shared_output() else {
                return;
            };
            let (width, height) = engine.size();
            // Blocking readback (staging path): one GPU->CPU copy per frame.
            let pixels = engine.read_target(target);
            if let Some(sender) = self.sender.as_mut()
                && let Err(e) = sender.send_image(&pixels, width, height)
                && self.error.is_none()
            {
                let msg = format!("Spout send: {e}");
                eprintln!("[openvj] {msg}");
                self.error = Some(msg);
            }
        }
    }
}

impl Default for SpoutOutput {
    fn default() -> Self {
        Self::new()
    }
}
