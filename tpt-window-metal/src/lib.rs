// SPDX-License-Identifier: MIT OR Apache-2.0
//! Metal presentation for tpt-window windows on macOS.
//!
//! This is the Metal half of the in-house replacement for the wgpu helper crate that has been removed. A `CAMetalLayer`
//! is attached to the window's `NSView`. Each frame takes a drawable from the layer, clears it,
//! runs the caller's draw closure, and presents it.
//!
//! The shaders are Metal Shading Language source, compiled at run time with
//! `newLibraryWithSource`, so the crate has no build step.
//!
//! ```ignore
//! let (gpu, mut surface) = tpt_window_metal::create(&window)?;
//! let pipeline = gpu.create_pipeline(MSL, "vs_main", "fs_main")?;
//! // on Resized: surface.resize(size);
//! surface.render(&gpu, [0.1, 0.1, 0.2, 1.0], |frame| unsafe {
//!     pipeline.draw(frame, 3);
//! })?;
//! ```
//!
//! This crate is written but not yet run on a Mac. It compiles for the Apple target.

#![cfg(target_os = "macos")]
#![warn(missing_docs)]

use std::fmt;
use std::ptr::NonNull;

use objc2::ClassType;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::NSView;
use objc2_core_foundation::CGSize;
use objc2_foundation::{NSError, NSString};
use objc2_metal::{
    MTLClearColor, MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue,
    MTLCreateSystemDefaultDevice, MTLDevice, MTLFunction, MTLLibrary, MTLLoadAction,
    MTLPixelFormat, MTLPrimitiveType, MTLRenderCommandEncoder, MTLRenderPassDescriptor,
    MTLRenderPipelineDescriptor, MTLRenderPipelineState, MTLStoreAction,
};
use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tpt_window::{PhysicalSize, SurfaceTarget, Window};

/// What went wrong creating or using Metal.
#[derive(Debug)]
pub enum MetalError {
    /// The window is not an AppKit window.
    UnsupportedWindow(&'static str),
    /// The system has no Metal device.
    NoDevice,
    /// The shader source did not compile, or a function was missing.
    Shader(String),
    /// The pipeline state could not be created.
    Pipeline(String),
}

impl fmt::Display for MetalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MetalError::UnsupportedWindow(kind) => write!(f, "unsupported window: {kind}"),
            MetalError::NoDevice => f.write_str("no Metal device"),
            MetalError::Shader(e) => write!(f, "shader error: {e}"),
            MetalError::Pipeline(e) => write!(f, "cannot create the pipeline: {e}"),
        }
    }
}

impl std::error::Error for MetalError {}

type Result<T> = std::result::Result<T, MetalError>;

/// The Metal device and command queue. Keep them for the life of the application.
pub struct Gpu {
    device: Retained<ProtocolObject<dyn MTLDevice>>,
    queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
    /// The device's name, as Metal reports it.
    pub adapter_name: String,
}

/// A `CAMetalLayer` on one window's view.
pub struct Surface {
    layer: Retained<CAMetalLayer>,
    view: Retained<NSView>,
    /// The last physical size, in pixels, given to the layer.
    size: (u32, u32),
}

/// A compiled render pipeline with one colour target.
pub struct Pipeline {
    state: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
}

/// What a frame's draw closure gets: the encoder for the frame's render pass.
pub struct Frame<'a> {
    /// The open render command encoder.
    pub encoder: &'a ProtocolObject<dyn MTLRenderCommandEncoder>,
}

/// Creates the Metal device and a layer for `window`.
pub fn create(window: &Window) -> Result<(Gpu, Surface)> {
    let target = SurfaceTarget::new(window);
    let handle = target
        .window_handle()
        .map_err(|_| MetalError::UnsupportedWindow("no window handle"))?
        .as_raw();
    let ns_view: NonNull<std::ffi::c_void> = match handle {
        RawWindowHandle::AppKit(h) => h.ns_view,
        _ => return Err(MetalError::UnsupportedWindow("not an AppKit window")),
    };
    // SAFETY: the raw handle is valid while the window exists, and `target` borrows the window.
    // The view is retained below, so it outlives this borrow.
    let view: Retained<NSView> = unsafe {
        Retained::retain(ns_view.as_ptr().cast::<NSView>())
            .ok_or(MetalError::UnsupportedWindow("null view"))?
    };

    let device = MTLCreateSystemDefaultDevice().ok_or(MetalError::NoDevice)?;
    let queue = device.newCommandQueue().ok_or(MetalError::NoDevice)?;
    let adapter_name = device.name().to_string();

    let layer = CAMetalLayer::new();
    layer.setDevice(Some(&device));
    layer.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
    layer.setFramebufferOnly(true);
    let scale = view.window().map_or(1.0, |w| w.backingScaleFactor());
    layer.setContentsScale(scale);

    view.setWantsLayer(true);
    view.setLayer(Some(layer.as_super()));

    let size = window.size();
    layer.setDrawableSize(CGSize {
        width: size.width.max(1) as f64,
        height: size.height.max(1) as f64,
    });

    Ok((
        Gpu {
            device,
            queue,
            adapter_name,
        },
        Surface {
            layer,
            view,
            size: (size.width.max(1), size.height.max(1)),
        },
    ))
}

impl Gpu {
    /// Compiles `source` (Metal Shading Language) and builds a pipeline from its two functions.
    pub fn create_pipeline(&self, source: &str, vertex: &str, fragment: &str) -> Result<Pipeline> {
        let source = NSString::from_str(source);
        let library = self
            .device
            .newLibraryWithSource_options_error(&source, None)
            .map_err(|e| MetalError::Shader(e.localizedDescription().to_string()))?;
        let vs = function(&library, vertex)?;
        let fs = function(&library, fragment)?;

        let desc = MTLRenderPipelineDescriptor::new();
        desc.setVertexFunction(Some(&vs));
        desc.setFragmentFunction(Some(&fs));
        let attachment = unsafe { desc.colorAttachments().objectAtIndexedSubscript(0) };
        attachment.setPixelFormat(MTLPixelFormat::BGRA8Unorm);

        let state = self
            .device
            .newRenderPipelineStateWithDescriptor_error(&desc)
            .map_err(|e: Retained<NSError>| {
                MetalError::Pipeline(e.localizedDescription().to_string())
            })?;
        Ok(Pipeline { state })
    }
}

fn function(
    library: &ProtocolObject<dyn MTLLibrary>,
    name: &str,
) -> Result<Retained<ProtocolObject<dyn MTLFunction>>> {
    library
        .newFunctionWithName(&NSString::from_str(name))
        .ok_or_else(|| MetalError::Shader(format!("no function named {name}")))
}

impl Surface {
    /// Follows a window resize, in physical pixels. A zero size is ignored.
    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0 || self.size == (size.width, size.height) {
            return;
        }
        self.size = (size.width, size.height);
        self.layer.setDrawableSize(CGSize {
            width: size.width as f64,
            height: size.height as f64,
        });
    }

    /// Records one frame, presents it, and returns. Returns `Ok(false)` when no drawable is free,
    /// which skips the frame. The frame clears to `clear`, then `draw` runs.
    pub fn render(
        &mut self,
        gpu: &Gpu,
        clear: [f64; 4],
        draw: impl FnOnce(&Frame<'_>),
    ) -> Result<bool> {
        let Some(drawable) = self.layer.nextDrawable() else {
            return Ok(false);
        };
        let pass = MTLRenderPassDescriptor::renderPassDescriptor();
        unsafe {
            let attachment = pass.colorAttachments().objectAtIndexedSubscript(0);
            attachment.setTexture(Some(&drawable.texture()));
            attachment.setLoadAction(MTLLoadAction::Clear);
            attachment.setStoreAction(MTLStoreAction::Store);
            attachment.setClearColor(MTLClearColor {
                red: clear[0],
                green: clear[1],
                blue: clear[2],
                alpha: clear[3],
            });
        }
        let Some(command) = gpu.queue.commandBuffer() else {
            return Ok(false);
        };
        let Some(encoder) = command.renderCommandEncoderWithDescriptor(&pass) else {
            return Ok(false);
        };
        draw(&Frame { encoder: &encoder });
        encoder.endEncoding();
        command.presentDrawable(ProtocolObject::from_ref(&*drawable));
        command.commit();
        Ok(true)
    }

    /// The view this surface draws into.
    pub fn view(&self) -> &NSView {
        &self.view
    }
}

impl Pipeline {
    /// Binds the pipeline and draws `vertex_count` vertices as a triangle list. Call it inside
    /// the closure given to [`Surface::render`].
    ///
    /// # Safety
    /// `frame` must be the frame the closure was given, so its encoder is open.
    pub unsafe fn draw(&self, frame: &Frame<'_>, vertex_count: usize) {
        frame.encoder.setRenderPipelineState(&self.state);
        unsafe {
            frame.encoder.drawPrimitives_vertexStart_vertexCount(
                MTLPrimitiveType::Triangle,
                0,
                vertex_count,
            );
        }
    }
}
