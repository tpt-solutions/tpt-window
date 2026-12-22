// SPDX-License-Identifier: MIT OR Apache-2.0
//! Vulkan swapchain and frame presentation for tpt-window windows, on Windows and Linux.
//!
//! This crate is the Vulkan half of the in-house replacement for the wgpu helper crate that has been removed. It uses
//! Vulkan 1.3 dynamic rendering, so there are no render passes or framebuffers. A frame is:
//!
//! ```ignore
//! let (mut gpu, mut swapchain) = tpt_window_vulkan::create(&window)?;
//! let pipeline = gpu.create_pipeline(swapchain.format(), VS_SPV, FS_SPV)?;
//! // on Resized: swapchain.resize(&mut gpu, size)?;
//! swapchain.render(&mut gpu, [0.1, 0.1, 0.2, 1.0], |frame| unsafe {
//!     pipeline.draw(frame, 3);
//! })?;
//! ```
//!
//! Teardown is explicit: call [`Swapchain::destroy`] and [`Pipeline::destroy`] before the
//! [`Gpu`] is dropped. The GPU is fenced once per frame. That is correct but not pipelined.

#![cfg(any(windows, target_os = "linux"))]
#![warn(missing_docs)]

use std::ffi::CStr;
use std::fmt;
use std::ptr;

use ash::{khr, vk};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use tpt_window::{PhysicalSize, SurfaceTarget, Window};

/// What went wrong creating or using the GPU.
#[derive(Debug)]
pub enum VulkanError {
    /// The Vulkan library could not be loaded.
    Load(String),
    /// The window's handles are not a kind this backend supports.
    UnsupportedWindow(&'static str),
    /// No physical device can present to the window.
    NoDevice,
    /// A Vulkan call failed.
    Call(&'static str, vk::Result),
    /// A shader could not be read.
    Shader(String),
}

impl fmt::Display for VulkanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VulkanError::Load(e) => write!(f, "cannot load the Vulkan library: {e}"),
            VulkanError::UnsupportedWindow(kind) => write!(f, "unsupported window system: {kind}"),
            VulkanError::NoDevice => f.write_str("no Vulkan 1.3 device can present to this window"),
            VulkanError::Call(what, e) => write!(f, "{what} failed: {e:?}"),
            VulkanError::Shader(e) => write!(f, "cannot read a shader: {e}"),
        }
    }
}

impl std::error::Error for VulkanError {}

type Result<T> = std::result::Result<T, VulkanError>;

fn call<T>(what: &'static str, r: std::result::Result<T, vk::Result>) -> Result<T> {
    r.map_err(|e| VulkanError::Call(what, e))
}

/// The Vulkan objects a renderer needs. Keep them for the life of the application.
pub struct Gpu {
    /// Keeps the loaded Vulkan library alive for the instance.
    _entry: ash::Entry,
    instance: ash::Instance,
    surface_loader: khr::surface::Instance,
    swapchain_loader: khr::swapchain::Device,
    physical: vk::PhysicalDevice,
    device: ash::Device,
    queue: vk::Queue,
    pool: vk::CommandPool,
    cmd: vk::CommandBuffer,
    fence: vk::Fence,
    image_available: vk::Semaphore,
    /// The adapter's name, as the driver reports it.
    pub adapter_name: String,
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();
            self.device.destroy_semaphore(self.image_available, None);
            self.device.destroy_fence(self.fence, None);
            self.device.destroy_command_pool(self.pool, None);
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

/// A swapchain on one window's surface, with its image views and per-image semaphores.
pub struct Swapchain {
    surface: vk::SurfaceKHR,
    handle: vk::SwapchainKHR,
    format: vk::Format,
    extent: vk::Extent2D,
    images: Vec<vk::Image>,
    views: Vec<vk::ImageView>,
    render_finished: Vec<vk::Semaphore>,
    /// The last window size the swapchain was asked for. A rebuild uses it.
    last_size: (u32, u32),
    /// Set when acquire or present reports the swapchain as out of date or suboptimal.
    needs_rebuild: bool,
}

/// What a frame's draw closure gets: the device, the frame's command buffer, and its extent.
/// Dynamic rendering is open on `cmd` while the closure runs.
pub struct Frame<'a> {
    /// The logical device.
    pub device: &'a ash::Device,
    /// The command buffer that records this frame.
    pub cmd: vk::CommandBuffer,
    /// The size of the frame in pixels.
    pub extent: vk::Extent2D,
}

/// A graphics pipeline with one colour target and no vertex input.
pub struct Pipeline {
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
}

/// Creates the Vulkan objects and a swapchain for `window`, sized to its current size.
pub fn create(window: &Window) -> Result<(Gpu, Swapchain)> {
    let target = SurfaceTarget::new(window);
    let window_handle = target
        .window_handle()
        .map_err(|_| VulkanError::UnsupportedWindow("no window handle"))?
        .as_raw();
    let display_handle = target
        .display_handle()
        .map_err(|_| VulkanError::UnsupportedWindow("no display handle"))?
        .as_raw();

    let entry = unsafe { ash::Entry::load() }.map_err(|e| VulkanError::Load(e.to_string()))?;
    let surface_ext = platform_surface_extension(&window_handle)?;
    let instance_exts = [khr::surface::NAME.as_ptr(), surface_ext.as_ptr()];
    let app = vk::ApplicationInfo::default()
        .application_name(c"tpt-window")
        .api_version(vk::API_VERSION_1_3);
    let instance_info = vk::InstanceCreateInfo::default()
        .application_info(&app)
        .enabled_extension_names(&instance_exts);
    let instance = call("creating the instance", unsafe {
        entry.create_instance(&instance_info, None)
    })?;

    let surface = create_surface(&entry, &instance, window_handle, display_handle)?;
    let surface_loader = khr::surface::Instance::new(&entry, &instance);
    let (physical, queue_family) = pick_device(&instance, &surface_loader, surface)?;
    let props = unsafe { instance.get_physical_device_properties(physical) };
    let adapter_name = unsafe { CStr::from_ptr(props.device_name.as_ptr()) }
        .to_string_lossy()
        .into_owned();

    let priorities = [1.0f32];
    let queue_info = vk::DeviceQueueCreateInfo::default()
        .queue_family_index(queue_family)
        .queue_priorities(&priorities);
    let device_exts = [khr::swapchain::NAME.as_ptr()];
    let mut features13 = vk::PhysicalDeviceVulkan13Features::default().dynamic_rendering(true);
    let device_info = vk::DeviceCreateInfo::default()
        .queue_create_infos(std::slice::from_ref(&queue_info))
        .enabled_extension_names(&device_exts)
        .push_next(&mut features13);
    let device = call("creating the device", unsafe {
        instance.create_device(physical, &device_info, None)
    })?;
    let queue = unsafe { device.get_device_queue(queue_family, 0) };
    let swapchain_loader = khr::swapchain::Device::new(&instance, &device);

    let pool_info = vk::CommandPoolCreateInfo::default()
        .queue_family_index(queue_family)
        .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER);
    let pool = call("creating the command pool", unsafe {
        device.create_command_pool(&pool_info, None)
    })?;
    let alloc = vk::CommandBufferAllocateInfo::default()
        .command_pool(pool)
        .level(vk::CommandBufferLevel::PRIMARY)
        .command_buffer_count(1);
    let cmd = call("allocating a command buffer", unsafe {
        device.allocate_command_buffers(&alloc)
    })?[0];
    let fence_info = vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED);
    let fence = call("creating the fence", unsafe {
        device.create_fence(&fence_info, None)
    })?;
    let image_available = call("creating a semaphore", unsafe {
        device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)
    })?;

    let gpu = Gpu {
        _entry: entry,
        instance,
        surface_loader,
        swapchain_loader,
        physical,
        device,
        queue,
        pool,
        cmd,
        fence,
        image_available,
        adapter_name,
    };
    let size = window.size();
    let swapchain = Swapchain::build(
        &gpu,
        surface,
        (size.width, size.height),
        vk::SwapchainKHR::null(),
    )?;
    Ok((gpu, swapchain))
}

/// The platform surface extension for a window handle.
fn platform_surface_extension(handle: &RawWindowHandle) -> Result<&'static CStr> {
    match handle {
        RawWindowHandle::Win32(_) => Ok(khr::win32_surface::NAME),
        RawWindowHandle::Xlib(_) => Ok(khr::xlib_surface::NAME),
        RawWindowHandle::Xcb(_) => Ok(khr::xcb_surface::NAME),
        RawWindowHandle::Wayland(_) => Ok(khr::wayland_surface::NAME),
        _ => Err(VulkanError::UnsupportedWindow(
            "this window system has no Vulkan surface",
        )),
    }
}

/// Creates the surface for the window's handles.
fn create_surface(
    entry: &ash::Entry,
    instance: &ash::Instance,
    window: RawWindowHandle,
    display: RawDisplayHandle,
) -> Result<vk::SurfaceKHR> {
    unsafe {
        match (window, display) {
            (RawWindowHandle::Win32(w), RawDisplayHandle::Windows(_)) => {
                let info = vk::Win32SurfaceCreateInfoKHR::default()
                    .hinstance(w.hinstance.map_or(0, |h| h.get()))
                    .hwnd(w.hwnd.get());
                let loader = khr::win32_surface::Instance::new(entry, instance);
                call(
                    "creating the Win32 surface",
                    loader.create_win32_surface(&info, None),
                )
            }
            (RawWindowHandle::Xlib(w), RawDisplayHandle::Xlib(d)) => {
                let info = vk::XlibSurfaceCreateInfoKHR::default()
                    .dpy(d.display.map_or(ptr::null_mut(), |p| p.as_ptr().cast()))
                    .window(w.window);
                let loader = khr::xlib_surface::Instance::new(entry, instance);
                call(
                    "creating the Xlib surface",
                    loader.create_xlib_surface(&info, None),
                )
            }
            (RawWindowHandle::Xcb(w), RawDisplayHandle::Xcb(d)) => {
                let info = vk::XcbSurfaceCreateInfoKHR::default()
                    .connection(d.connection.map_or(ptr::null_mut(), |p| p.as_ptr().cast()))
                    .window(w.window.get());
                let loader = khr::xcb_surface::Instance::new(entry, instance);
                call(
                    "creating the XCB surface",
                    loader.create_xcb_surface(&info, None),
                )
            }
            (RawWindowHandle::Wayland(w), RawDisplayHandle::Wayland(d)) => {
                let info = vk::WaylandSurfaceCreateInfoKHR::default()
                    .display(d.display.as_ptr().cast())
                    .surface(w.surface.as_ptr().cast());
                let loader = khr::wayland_surface::Instance::new(entry, instance);
                call(
                    "creating the Wayland surface",
                    loader.create_wayland_surface(&info, None),
                )
            }
            _ => Err(VulkanError::UnsupportedWindow(
                "window and display handles do not match",
            )),
        }
    }
}

/// Picks the best device: a Vulkan 1.3 device with a graphics queue that can present to the
/// surface. Discrete GPUs come first.
fn pick_device(
    instance: &ash::Instance,
    surface_loader: &khr::surface::Instance,
    surface: vk::SurfaceKHR,
) -> Result<(vk::PhysicalDevice, u32)> {
    let devices = call("enumerating devices", unsafe {
        instance.enumerate_physical_devices()
    })?;
    let mut best: Option<(i32, vk::PhysicalDevice, u32)> = None;
    for pd in devices {
        let props = unsafe { instance.get_physical_device_properties(pd) };
        if vk::api_version_minor(props.api_version) < 3
            && vk::api_version_major(props.api_version) < 2
        {
            continue;
        }
        let families = unsafe { instance.get_physical_device_queue_family_properties(pd) };
        let found = families.iter().enumerate().find_map(|(i, f)| {
            let graphics = f.queue_flags.contains(vk::QueueFlags::GRAPHICS);
            let present = unsafe {
                surface_loader.get_physical_device_surface_support(pd, i as u32, surface)
            }
            .unwrap_or(false);
            (graphics && present).then_some(i as u32)
        });
        let Some(family) = found else { continue };
        let score = match props.device_type {
            vk::PhysicalDeviceType::DISCRETE_GPU => 3,
            vk::PhysicalDeviceType::INTEGRATED_GPU => 2,
            vk::PhysicalDeviceType::VIRTUAL_GPU => 1,
            _ => 0,
        };
        if best.is_none_or(|(s, _, _)| score > s) {
            best = Some((score, pd, family));
        }
    }
    best.map(|(_, pd, f)| (pd, f)).ok_or(VulkanError::NoDevice)
}

impl Swapchain {
    /// The format the swapchain's images use. Pipelines must render in this format.
    pub fn format(&self) -> vk::Format {
        self.format
    }

    /// The size of the swapchain images in pixels.
    pub fn extent(&self) -> vk::Extent2D {
        self.extent
    }

    /// Builds a swapchain for `surface`. `old` is the previous swapchain, if any; the driver can
    /// reuse its resources.
    fn build(
        gpu: &Gpu,
        surface: vk::SurfaceKHR,
        size: (u32, u32),
        old: vk::SwapchainKHR,
    ) -> Result<Swapchain> {
        let caps = call("reading the surface capabilities", unsafe {
            gpu.surface_loader
                .get_physical_device_surface_capabilities(gpu.physical, surface)
        })?;
        let formats = call("reading the surface formats", unsafe {
            gpu.surface_loader
                .get_physical_device_surface_formats(gpu.physical, surface)
        })?;
        let format = formats
            .iter()
            .find(|f| f.format == vk::Format::B8G8R8A8_UNORM)
            .or_else(|| {
                formats
                    .iter()
                    .find(|f| f.format == vk::Format::R8G8B8A8_UNORM)
            })
            .or(formats.first())
            .copied()
            .ok_or(VulkanError::NoDevice)?;

        let extent = if caps.current_extent.width != u32::MAX {
            caps.current_extent
        } else {
            vk::Extent2D {
                width: size
                    .0
                    .clamp(caps.min_image_extent.width, caps.max_image_extent.width),
                height: size
                    .1
                    .clamp(caps.min_image_extent.height, caps.max_image_extent.height),
            }
        };
        let mut image_count = caps.min_image_count + 1;
        if caps.max_image_count > 0 {
            image_count = image_count.min(caps.max_image_count);
        }
        // OPAQUE is the usual choice; fall back to whatever the surface supports.
        let composite = [
            vk::CompositeAlphaFlagsKHR::OPAQUE,
            vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::INHERIT,
        ]
        .into_iter()
        .find(|c| caps.supported_composite_alpha.contains(*c))
        .unwrap_or(vk::CompositeAlphaFlagsKHR::OPAQUE);

        // FIFO is required on every implementation, and it paces the loop to the display.
        let info = vk::SwapchainCreateInfoKHR::default()
            .surface(surface)
            .min_image_count(image_count)
            .image_format(format.format)
            .image_color_space(format.color_space)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(caps.current_transform)
            .composite_alpha(composite)
            .present_mode(vk::PresentModeKHR::FIFO)
            .clipped(true)
            .old_swapchain(old);
        let handle = call("creating the swapchain", unsafe {
            gpu.swapchain_loader.create_swapchain(&info, None)
        })?;
        let images = call("reading the swapchain images", unsafe {
            gpu.swapchain_loader.get_swapchain_images(handle)
        })?;

        let mut views = Vec::with_capacity(images.len());
        let mut render_finished = Vec::with_capacity(images.len());
        for image in &images {
            let view_info = vk::ImageViewCreateInfo::default()
                .image(*image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(format.format)
                .subresource_range(
                    vk::ImageSubresourceRange::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .level_count(1)
                        .layer_count(1),
                );
            views.push(call("creating an image view", unsafe {
                gpu.device.create_image_view(&view_info, None)
            })?);
            render_finished.push(call("creating a semaphore", unsafe {
                gpu.device
                    .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)
            })?);
        }

        Ok(Swapchain {
            surface,
            handle,
            format: format.format,
            extent,
            images,
            views,
            render_finished,
            last_size: size,
            needs_rebuild: false,
        })
    }

    /// Follows a window resize. A zero size (a minimized window) is ignored.
    pub fn resize(&mut self, gpu: &mut Gpu, size: PhysicalSize<u32>) -> Result<()> {
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        if self.last_size == (size.width, size.height) && !self.needs_rebuild {
            return Ok(());
        }
        self.rebuild(gpu, (size.width, size.height))
    }

    /// Replaces the swapchain, keeping the surface. Waits for the GPU first.
    fn rebuild(&mut self, gpu: &mut Gpu, size: (u32, u32)) -> Result<()> {
        call("waiting for the GPU", unsafe {
            gpu.device.device_wait_idle()
        })?;
        let old_handle = self.handle;
        let old_views = std::mem::take(&mut self.views);
        let old_semaphores = std::mem::take(&mut self.render_finished);
        let new = Swapchain::build(gpu, self.surface, size, old_handle)?;
        unsafe {
            for view in old_views {
                gpu.device.destroy_image_view(view, None);
            }
            for s in old_semaphores {
                gpu.device.destroy_semaphore(s, None);
            }
            gpu.swapchain_loader.destroy_swapchain(old_handle, None);
        }
        *self = new;
        Ok(())
    }

    /// Records one frame, presents it, and waits for the display.
    ///
    /// The frame starts with a clear to `clear`, then `draw` runs inside the open rendering
    /// scope. A frame that cannot be acquired (the window is changing size) is skipped, and
    /// the swapchain is rebuilt on the next frame. Returns `Ok(false)` for a skipped frame.
    pub fn render(
        &mut self,
        gpu: &mut Gpu,
        clear: [f32; 4],
        draw: impl FnOnce(&Frame<'_>),
    ) -> Result<bool> {
        unsafe {
            call(
                "waiting for the previous frame",
                gpu.device.wait_for_fences(&[gpu.fence], true, u64::MAX),
            )?;
        }
        if self.needs_rebuild {
            self.rebuild(gpu, self.last_size)?;
        }
        // The fence is reset only once a frame is really submitted (below). A frame skipped
        // here must leave it signalled, or the next wait would block forever.

        let (index, suboptimal) = match unsafe {
            gpu.swapchain_loader.acquire_next_image(
                self.handle,
                u64::MAX,
                gpu.image_available,
                vk::Fence::null(),
            )
        } {
            Ok(r) => r,
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                self.needs_rebuild = true;
                return Ok(false);
            }
            Err(e) => return Err(VulkanError::Call("acquiring an image", e)),
        };
        if suboptimal {
            self.needs_rebuild = true;
        }
        let i = index as usize;
        let image = self.images[i];
        let view = self.views[i];

        unsafe {
            let d = &gpu.device;
            let cmd = gpu.cmd;
            call(
                "resetting the command buffer",
                d.reset_command_buffer(cmd, vk::CommandBufferResetFlags::empty()),
            )?;
            call(
                "beginning the command buffer",
                d.begin_command_buffer(
                    cmd,
                    &vk::CommandBufferBeginInfo::default()
                        .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
                ),
            )?;
            barrier(
                d,
                cmd,
                image,
                vk::ImageLayout::UNDEFINED,
                vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                vk::AccessFlags::empty(),
                vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
            );

            let clear_value = vk::ClearValue {
                color: vk::ClearColorValue { float32: clear },
            };
            let attachment = vk::RenderingAttachmentInfo::default()
                .image_view(view)
                .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::STORE)
                .clear_value(clear_value);
            let rendering = vk::RenderingInfo::default()
                .render_area(vk::Rect2D {
                    offset: vk::Offset2D { x: 0, y: 0 },
                    extent: self.extent,
                })
                .layer_count(1)
                .color_attachments(std::slice::from_ref(&attachment));
            d.cmd_begin_rendering(cmd, &rendering);
            draw(&Frame {
                device: d,
                cmd,
                extent: self.extent,
            });
            d.cmd_end_rendering(cmd);

            barrier(
                d,
                cmd,
                image,
                vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                vk::ImageLayout::PRESENT_SRC_KHR,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
                vk::AccessFlags::empty(),
            );
            call("ending the command buffer", d.end_command_buffer(cmd))?;

            let render_finished = self.render_finished[i];
            let wait = [gpu.image_available];
            let wait_stages = [vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT];
            let commands = [cmd];
            let signal = [render_finished];
            let submit = vk::SubmitInfo::default()
                .wait_semaphores(&wait)
                .wait_dst_stage_mask(&wait_stages)
                .command_buffers(&commands)
                .signal_semaphores(&signal);
            call("resetting the fence", d.reset_fences(&[gpu.fence]))?;
            call(
                "submitting the frame",
                d.queue_submit(gpu.queue, std::slice::from_ref(&submit), gpu.fence),
            )?;

            let swapchains = [self.handle];
            let indices = [index];
            let present = vk::PresentInfoKHR::default()
                .wait_semaphores(&signal)
                .swapchains(&swapchains)
                .image_indices(&indices);
            match gpu.swapchain_loader.queue_present(gpu.queue, &present) {
                Ok(sub) => {
                    if sub {
                        self.needs_rebuild = true;
                    }
                }
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => self.needs_rebuild = true,
                Err(e) => return Err(VulkanError::Call("presenting", e)),
            }
        }
        Ok(true)
    }

    /// Destroys the swapchain and its views. Call it before dropping the [`Gpu`].
    pub fn destroy(mut self, gpu: &mut Gpu) -> Result<()> {
        call("waiting for the GPU", unsafe {
            gpu.device.device_wait_idle()
        })?;
        unsafe {
            for view in self.views.drain(..) {
                gpu.device.destroy_image_view(view, None);
            }
            for s in self.render_finished.drain(..) {
                gpu.device.destroy_semaphore(s, None);
            }
            gpu.swapchain_loader.destroy_swapchain(self.handle, None);
            gpu.surface_loader.destroy_surface(self.surface, None);
        }
        Ok(())
    }
}

/// An image layout transition on colour aspect 0.
#[allow(clippy::too_many_arguments)]
unsafe fn barrier(
    d: &ash::Device,
    cmd: vk::CommandBuffer,
    image: vk::Image,
    old: vk::ImageLayout,
    new: vk::ImageLayout,
    src_stage: vk::PipelineStageFlags,
    dst_stage: vk::PipelineStageFlags,
    src_access: vk::AccessFlags,
    dst_access: vk::AccessFlags,
) {
    let barrier = vk::ImageMemoryBarrier::default()
        .old_layout(old)
        .new_layout(new)
        .src_access_mask(src_access)
        .dst_access_mask(dst_access)
        .image(image)
        .subresource_range(
            vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1),
        );
    unsafe {
        d.cmd_pipeline_barrier(
            cmd,
            src_stage,
            dst_stage,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            std::slice::from_ref(&barrier),
        );
    }
}

impl Gpu {
    /// Creates a pipeline that draws triangle lists into `format`. The shaders are SPIR-V bytes,
    /// for example from `glslc`. The vertex shader may read `gl_VertexIndex`, with no vertex
    /// buffers.
    pub fn create_pipeline(&self, format: vk::Format, vs: &[u8], fs: &[u8]) -> Result<Pipeline> {
        let d = &self.device;
        let vs_module = shader_module(d, vs)?;
        let fs_module = shader_module(d, fs)?;
        let result = unsafe { self.build_pipeline(format, vs_module, fs_module) };
        unsafe {
            d.destroy_shader_module(vs_module, None);
            d.destroy_shader_module(fs_module, None);
        }
        result
    }

    unsafe fn build_pipeline(
        &self,
        format: vk::Format,
        vs_module: vk::ShaderModule,
        fs_module: vk::ShaderModule,
    ) -> Result<Pipeline> {
        let d = &self.device;
        let stages = [
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::VERTEX)
                .module(vs_module)
                .name(c"main"),
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::FRAGMENT)
                .module(fs_module)
                .name(c"main"),
        ];
        let vertex_input = vk::PipelineVertexInputStateCreateInfo::default();
        let input_assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::NONE)
            .front_face(vk::FrontFace::CLOCKWISE)
            .line_width(1.0);
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let blend_attachment = vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::RGBA);
        let blend = vk::PipelineColorBlendStateCreateInfo::default()
            .attachments(std::slice::from_ref(&blend_attachment));
        let dynamic_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic_states);
        let layout = call("creating the pipeline layout", unsafe {
            d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default(), None)
        })?;

        // Dynamic rendering: the colour format is given here instead of a render pass.
        let formats = [format];
        let mut rendering =
            vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&formats);
        let info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vertex_input)
            .input_assembly_state(&input_assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&multisample)
            .color_blend_state(&blend)
            .dynamic_state(&dynamic)
            .layout(layout)
            .push_next(&mut rendering);
        let created = unsafe {
            d.create_graphics_pipelines(
                vk::PipelineCache::null(),
                std::slice::from_ref(&info),
                None,
            )
        };
        let pipelines = match created {
            Ok(p) => p,
            Err((_, e)) => {
                unsafe { d.destroy_pipeline_layout(layout, None) };
                return Err(VulkanError::Call("creating the pipeline", e));
            }
        };
        Ok(Pipeline {
            layout,
            pipeline: pipelines[0],
        })
    }
}

fn shader_module(d: &ash::Device, spv: &[u8]) -> Result<vk::ShaderModule> {
    let words = ash::util::read_spv(&mut std::io::Cursor::new(spv))
        .map_err(|e| VulkanError::Shader(e.to_string()))?;
    let info = vk::ShaderModuleCreateInfo::default().code(&words);
    call("creating a shader module", unsafe {
        d.create_shader_module(&info, None)
    })
}

impl Pipeline {
    /// Binds the pipeline and draws `vertex_count` vertices as a triangle list. Call it inside
    /// the closure given to [`Swapchain::render`].
    ///
    /// # Safety
    /// `frame` must be the frame the closure was given, so its command buffer is recording
    /// inside an open rendering scope.
    pub unsafe fn draw(&self, frame: &Frame<'_>, vertex_count: u32) {
        let d = frame.device;
        let cmd = frame.cmd;
        let viewport = vk::Viewport {
            x: 0.0,
            y: 0.0,
            width: frame.extent.width as f32,
            height: frame.extent.height as f32,
            min_depth: 0.0,
            max_depth: 1.0,
        };
        let scissor = vk::Rect2D {
            offset: vk::Offset2D { x: 0, y: 0 },
            extent: frame.extent,
        };
        unsafe {
            d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipeline);
            d.cmd_set_viewport(cmd, 0, std::slice::from_ref(&viewport));
            d.cmd_set_scissor(cmd, 0, std::slice::from_ref(&scissor));
            d.cmd_draw(cmd, vertex_count, 1, 0, 0);
        }
    }

    /// Destroys the pipeline. Call it before dropping the [`Gpu`], and after the GPU is idle.
    pub fn destroy(self, gpu: &Gpu) {
        unsafe {
            gpu.device.destroy_pipeline(self.pipeline, None);
            gpu.device.destroy_pipeline_layout(self.layout, None);
        }
    }
}
