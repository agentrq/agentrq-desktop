// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Ask for an adapter the way the renderer does, before starting GPUI or
//! replacing an AppImage. GPUI draws with Vulkan or OpenGL, so either will do.

const HELP: &str = "AgentRQ needs a Vulkan or OpenGL graphics driver. Install or update your graphics driver (for example, mesa-vulkan-drivers on Debian or Ubuntu), then reopen AgentRQ.";

/// Probe the renderer’s supported graphics backends.
///
/// # Errors
/// Returns driver guidance if no adapter is available.
pub fn check() -> Result<(), &'static str> {
    let backends = wgpu::Backends::VULKAN | wgpu::Backends::GL;
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends,
        flags: wgpu::InstanceFlags::default(),
        backend_options: wgpu::BackendOptions::default(),
        memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
        display: None,
    });
    require_adapter(pollster::block_on(instance.enumerate_adapters(backends)).len())
}

fn require_adapter(found: usize) -> Result<(), &'static str> {
    if found == 0 { Err(HELP) } else { Ok(()) }
}

#[test]
fn requires_an_adapter() {
    assert_eq!(require_adapter(0), Err(HELP));
    assert_eq!(require_adapter(1), Ok(()));
}
