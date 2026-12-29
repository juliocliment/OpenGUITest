//! What draws the window. OpenGL is not everywhere: in some virtual machines and remote sessions there is only DirectX, that Windows can do
//! without a graphics card.

use crate::ui::Studio;
use eframe::egui_wgpu::{SurfaceConfig, WgpuSetup, WgpuSetupCreateNew};
use eframe::{CreationContext, NativeOptions, Renderer};
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::process::Command;
use std::rc::Rc;
use wgpu::{Adapter, Backends, DeviceType};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    /// And, when it cannot be, the editor is opened again with DirectX.
    Auto,
    OpenGl,
    DirectX,
    /// DirectX without the graphics card.
    Software,
}

fn way(graphics: &str) -> Result<Way, String> {
    Ok(match graphics {
        "" => Way::Auto,
        "opengl" => Way::OpenGl,
        "directx" => Way::DirectX,
        "software" => Way::Software,
        other => return Err(tf!("graphics: '{other}' is not auto, opengl, directx or software"; other = other)),
    })
}

/// Opens the window, and returns when it is closed.
pub fn run(graphics: &str, mut options: NativeOptions, start: impl FnOnce(&CreationContext) -> Studio + 'static) -> Result<(), String> {
    let way = way(graphics)?;
    if matches!(way, Way::Auto | Way::OpenGl) {
        options.renderer = Renderer::Glow;
    } else {
        options.renderer = Renderer::Wgpu;
        options.wgpu_options.wgpu_setup = WgpuSetup::CreateNew(directx(way));
        // Without a frame waiting behind another one, what is done is seen before.
        options.wgpu_options.surface = SurfaceConfig::LOW_LATENCY;
    }
    let opened = Rc::new(Cell::new(false));
    let begun = opened.clone();
    let begin = move |cc: &CreationContext| -> Result<Box<dyn eframe::App>, Box<dyn std::error::Error + Send + Sync>> {
        begun.set(true);
        if let Some(state) = cc.wgpu_render_state.as_ref().filter(|s| s.adapter.get_info().device_type == DeviceType::Cpu) {
            crate::plain::paint_with(&cc.egui_ctx, state.target_format);
        }
        Ok(Box::new(start(cc)))
    };
    // Without a suitable OpenGL, the library sometimes says it and sometimes breaks.
    let done = catch_unwind(AssertUnwindSafe(|| eframe::run_native("OpenGUITest Studio", options, Box::new(begin))));
    let wrong = match done {
        Ok(Ok(())) => return Ok(()),
        Ok(Err(e)) => e.to_string(),
        Err(broken) if opened.get() => resume_unwind(broken),
        Err(broken) => broken.downcast_ref::<String>().cloned().or_else(|| broken.downcast_ref::<&str>().map(|t| t.to_string())).unwrap_or_default(),
    };
    if way != Way::Auto || opened.get() {
        return Err(wrong);
    }
    // In a process of its own: in this one, what has failed may be half done.
    let again = std::env::current_exe().and_then(|exe| Command::new(exe).args(std::env::args_os().skip(1)).arg("--graphics=directx").spawn());
    again.map(|_| ()).map_err(|e| format!("{wrong}\n{e}"))
}

fn directx(way: Way) -> WgpuSetupCreateNew {
    let mut out = WgpuSetupCreateNew::without_display_handle();
    out.instance_descriptor.backends = Backends::DX12;
    out.native_adapter_selector = Some(std::sync::Arc::new(move |all: &[Adapter], surface: Option<&wgpu::Surface<'_>>| {
        let slow = |a: &&Adapter| a.get_info().device_type == DeviceType::Cpu;
        // Of the cards, the one that spends less: there is little to draw.
        let rank = |a: &&Adapter| match a.get_info().device_type {
            DeviceType::IntegratedGpu => 0,
            DeviceType::Cpu => 2,
            _ => 1,
        };
        all.iter().filter(|a| surface.is_none_or(|s| a.is_surface_supported(s))).filter(|a| way != Way::Software || slow(a)).min_by_key(rank).cloned()
            .ok_or_else(|| t!("there is no DirectX 12").to_string())
    }));
    out
}

/// There is no window to say it in.
pub fn say(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    let wide = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide("OpenGUITest Studio").as_ptr(), MB_OK | MB_ICONERROR) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_draws_is_chosen() {
        assert_eq!((way("").unwrap(), way("software").unwrap()), (Way::Auto, Way::Software));
        assert!(way("vulkan").unwrap_err().contains("vulkan"));
    }
}
