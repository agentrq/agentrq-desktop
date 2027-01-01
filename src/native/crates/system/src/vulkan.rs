// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Probe the loader and an actual ICD before starting GPUI or replacing an AppImage.
use ash::{Entry, vk};

const HELP: &str = "AgentRQ needs a Vulkan graphics driver. Install or update your graphics driver (for example, mesa-vulkan-drivers on Debian or Ubuntu), then reopen AgentRQ.";

pub fn check() -> Result<(), &'static str> {
    // SAFETY: use the system loader, keep it alive for all calls and destroy
    // the private instance after enumeration. No device handles escape.
    unsafe {
        let entry = Entry::load().map_err(|_| HELP)?;
        let info = vk::InstanceCreateInfo::default();
        let instance = entry.create_instance(&info, None).map_err(|_| HELP)?;
        let devices = instance.enumerate_physical_devices();
        instance.destroy_instance(None);
        require_device(devices)
    }
}

fn require_device(
    devices: ash::prelude::VkResult<Vec<vk::PhysicalDevice>>,
) -> Result<(), &'static str> {
    match devices {
        Ok(list) if !list.is_empty() => Ok(()),
        _ => Err(HELP),
    }
}

#[test]
fn requires_an_enumerated_device() {
    assert_eq!(
        require_device(Err(vk::Result::ERROR_INITIALIZATION_FAILED)),
        Err(HELP)
    );
    assert_eq!(require_device(Ok(vec![])), Err(HELP));
    assert_eq!(require_device(Ok(vec![vk::PhysicalDevice::null()])), Ok(()));
}
