// SPDX-License-Identifier: MIT OR Apache-2.0
//! Direct3D 12 swapchain and frame presentation for tpt-window windows.
//!
//! This crate is the Windows presentation path. It replaces the wgpu helper crate, which has been removed. It owns a DXGI flip-model swapchain on the
//! window's HWND, a direct command queue, and per-frame render-target views. The caller draws
//! into each frame through a closure.
//!
//! ```ignore
//! let (mut gpu, mut swapchain) = tpt_window_dx12::create(&window)?;
//! swapchain.render(&mut gpu, |list, rtv| unsafe {
//!     list.ClearRenderTargetView(rtv, &[0.1, 0.1, 0.2, 1.0], None);
//! })?;
//! ```
//!
//! This first slice does not wait on the GPU inside a frame: `Swapchain::render` fences the
//! previous frame before it reuses the command allocator, which is simple and correct but
//! not pipelined. `present(1, 0)` paces the loop to the display.

#![cfg(windows)]
#![warn(missing_docs)]

use std::fmt;

use std::mem::ManuallyDrop;
use tpt_window::{PhysicalSize, RawWindowHandle, Window};

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, RECT};
use windows::Win32::Graphics::Direct3D::{
    D3D_FEATURE_LEVEL_11_0, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob,
};
use windows::Win32::Graphics::Direct3D12::{
    D3D_ROOT_SIGNATURE_VERSION_1, D3D12_BLEND_ONE, D3D12_BLEND_OP_ADD, D3D12_BLEND_ZERO,
    D3D12_COLOR_WRITE_ENABLE_ALL, D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_QUEUE_DESC,
    D3D12_CPU_DESCRIPTOR_HANDLE, D3D12_CULL_MODE_NONE, D3D12_DESCRIPTOR_HEAP_DESC,
    D3D12_DESCRIPTOR_HEAP_TYPE_RTV, D3D12_FENCE_FLAG_NONE, D3D12_FILL_MODE_SOLID,
    D3D12_GRAPHICS_PIPELINE_STATE_DESC, D3D12_LOGIC_OP_NOOP,
    D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE, D3D12_RENDER_TARGET_BLEND_DESC, D3D12_RESOURCE_BARRIER,
    D3D12_RESOURCE_BARRIER_0, D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
    D3D12_RESOURCE_BARRIER_FLAG_NONE, D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
    D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATES,
    D3D12_RESOURCE_TRANSITION_BARRIER, D3D12_ROOT_SIGNATURE_DESC,
    D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT, D3D12_SHADER_BYTECODE,
    D3D12_VIEWPORT, D3D12CreateDevice, D3D12SerializeRootSignature, ID3D12CommandAllocator,
    ID3D12CommandList, ID3D12CommandQueue, ID3D12DescriptorHeap, ID3D12Device, ID3D12Fence,
    ID3D12GraphicsCommandList, ID3D12PipelineState, ID3D12Resource, ID3D12RootSignature,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_UNKNOWN,
    DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, DXGI_ADAPTER_DESC1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_CREATE_FACTORY_FLAGS,
    DXGI_ERROR_NOT_FOUND, DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1,
    DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT,
    IDXGIAdapter1, IDXGIFactory4, IDXGISwapChain3,
};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};
use windows::core::Interface;

/// Number of back buffers in the swapchain.
const BUFFER_COUNT: u32 = 2;

/// The format of the swapchain's back buffers, and of every pipeline's render target.
pub const SWAPCHAIN_FORMAT: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;

/// What went wrong creating or using the GPU.
#[derive(Debug)]
pub enum Dx12Error {
    /// The window has no Win32 HWND.
    NoWindowHandle,
    /// The DXGI factory could not be created.
    Factory(String),
    /// No hardware adapter can create a Direct3D 12 device.
    Adapter(String),
    /// A Direct3D 12 object could not be created.
    Create(&'static str, String),
    /// A swapchain or GPU call failed.
    Call(&'static str, String),
}

impl fmt::Display for Dx12Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Dx12Error::NoWindowHandle => f.write_str("the window has no Win32 handle"),
            Dx12Error::Factory(e) => write!(f, "cannot create a DXGI factory: {e}"),
            Dx12Error::Adapter(e) => write!(f, "no Direct3D 12 hardware adapter: {e}"),
            Dx12Error::Create(what, e) => write!(f, "cannot create {what}: {e}"),
            Dx12Error::Call(what, e) => write!(f, "{what} failed: {e}"),
        }
    }
}

impl std::error::Error for Dx12Error {}

type Result<T> = std::result::Result<T, Dx12Error>;

fn win_err(what: &'static str, e: windows::core::Error) -> Dx12Error {
    Dx12Error::Call(what, e.to_string())
}

fn create_err(what: &'static str, e: windows::core::Error) -> Dx12Error {
    Dx12Error::Create(what, e.to_string())
}

/// The Direct3D 12 objects a renderer needs. Keep them for the life of the application.
pub struct Gpu {
    /// The adapter's name, as DXGI reports it.
    pub adapter_name: String,
    /// The logical device.
    pub device: ID3D12Device,
    /// The direct (graphics) queue the swapchain presents from.
    pub queue: ID3D12CommandQueue,
    allocator: ID3D12CommandAllocator,
    /// The command list recorded each frame. Reset by [`Swapchain::render`].
    pub list: ID3D12GraphicsCommandList,
    fence: ID3D12Fence,
    fence_event: HANDLE,
    fence_value: u64,
}

impl Drop for Gpu {
    fn drop(&mut self) {
        // Never free GPU resources while the GPU may still use them.
        let _ = self.wait_for_gpu();
        unsafe {
            let _ = CloseHandle(self.fence_event);
        }
    }
}

/// A flip-model swapchain on one window, with its render-target views.
pub struct Swapchain {
    swapchain: IDXGISwapChain3,
    rtv_heap: ID3D12DescriptorHeap,
    rtv_size: u32,
    buffers: Vec<ID3D12Resource>,
    width: u32,
    height: u32,
    hwnd: HWND,
}

impl Gpu {
    /// Makes the CPU wait until every command submitted so far has finished on the GPU.
    fn wait_for_gpu(&mut self) -> Result<()> {
        self.fence_value += 1;
        let value = self.fence_value;
        unsafe {
            self.queue
                .Signal(&self.fence, value)
                .map_err(|e| win_err("signalling the fence", e))?;
            if self.fence.GetCompletedValue() < value {
                self.fence
                    .SetEventOnCompletion(value, self.fence_event)
                    .map_err(|e| win_err("waiting on the fence", e))?;
                WaitForSingleObject(self.fence_event, INFINITE);
            }
        }
        Ok(())
    }
}

/// Creates the Direct3D 12 objects and a swapchain for `window`, sized to its current size.
pub fn create(window: &Window) -> Result<(Gpu, Swapchain)> {
    let hwnd = match window
        .raw_window_handle()
        .map_err(|e| Dx12Error::Call("reading the window handle", e.to_string()))?
    {
        RawWindowHandle::Win32(h) => HWND(h.hwnd.get() as *mut core::ffi::c_void),
        _ => return Err(Dx12Error::NoWindowHandle),
    };

    unsafe {
        let factory: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))
            .map_err(|e| Dx12Error::Factory(e.to_string()))?;
        let (adapter, adapter_name) = pick_adapter(&factory)?;
        let mut device: Option<ID3D12Device> = None;
        D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device)
            .map_err(|e| Dx12Error::Adapter(e.to_string()))?;
        let device = device.ok_or_else(|| Dx12Error::Adapter("no device returned".into()))?;

        let queue: ID3D12CommandQueue = device
            .CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
                Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
                ..Default::default()
            })
            .map_err(|e| create_err("the command queue", e))?;
        let allocator: ID3D12CommandAllocator = device
            .CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)
            .map_err(|e| create_err("the command allocator", e))?;
        let list: ID3D12GraphicsCommandList = device
            .CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)
            .map_err(|e| create_err("the command list", e))?;
        // A command list starts open. Close it so the first frame can reset it.
        list.Close()
            .map_err(|e| win_err("closing the command list", e))?;
        let fence: ID3D12Fence = device
            .CreateFence(0, D3D12_FENCE_FLAG_NONE)
            .map_err(|e| create_err("the fence", e))?;
        let fence_event =
            CreateEventW(None, false, false, None).map_err(|e| create_err("the fence event", e))?;

        let size = window.size();
        let width = size.width.max(1);
        let height = size.height.max(1);
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: width,
            Height: height,
            Format: SWAPCHAIN_FORMAT,
            Stereo: false.into(),
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: BUFFER_COUNT,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            Flags: 0,
        };
        let swap1 = factory
            .CreateSwapChainForHwnd(&queue, hwnd, &desc, None, None)
            .map_err(|e| create_err("the swapchain", e))?;
        let swapchain: IDXGISwapChain3 = swap1
            .cast()
            .map_err(|e| create_err("the swapchain interface", e))?;

        let rtv_heap: ID3D12DescriptorHeap = device
            .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
                NumDescriptors: BUFFER_COUNT,
                Flags: Default::default(),
                NodeMask: 0,
            })
            .map_err(|e| create_err("the render-target heap", e))?;
        let rtv_size = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);

        let gpu = Gpu {
            adapter_name,
            device,
            queue,
            allocator,
            list,
            fence,
            fence_event,
            fence_value: 0,
        };
        let mut sc = Swapchain {
            swapchain,
            rtv_heap,
            rtv_size,
            buffers: Vec::new(),
            width,
            height,
            hwnd,
        };
        sc.create_views(&gpu.device)?;
        Ok((gpu, sc))
    }
}

/// Picks the hardware adapter with the most dedicated video memory.
unsafe fn pick_adapter(factory: &IDXGIFactory4) -> Result<(IDXGIAdapter1, String)> {
    let mut best: Option<(IDXGIAdapter1, u64, String)> = None;
    let mut index = 0;
    loop {
        let adapter = match unsafe { factory.EnumAdapters1(index) } {
            Ok(a) => a,
            Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
            Err(e) => return Err(Dx12Error::Adapter(e.to_string())),
        };
        index += 1;
        let desc: DXGI_ADAPTER_DESC1 =
            unsafe { adapter.GetDesc1() }.map_err(|e| Dx12Error::Adapter(e.to_string()))?;
        if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
            continue;
        }
        let vram = desc.DedicatedVideoMemory as u64;
        let name = wide_to_string(&desc.Description);
        if best.as_ref().is_none_or(|(_, v, _)| vram > *v) {
            best = Some((adapter, vram, name));
        }
    }
    best.map(|(a, _, n)| (a, n))
        .ok_or_else(|| Dx12Error::Adapter("no hardware adapter found".into()))
}

/// A graphics pipeline: an empty root signature, a vertex shader and a pixel shader, and one
/// render target in the swapchain's format. The vertex shader takes `SV_VertexID` and needs no
/// vertex buffers.
pub struct Pipeline {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
}

impl Gpu {
    /// Creates a pipeline from compiled shader bytecode (SM 5.x DXBC, from `fxc`).
    pub fn create_pipeline(&self, vs: &[u8], ps: &[u8]) -> Result<Pipeline> {
        unsafe {
            let desc = D3D12_ROOT_SIGNATURE_DESC {
                NumParameters: 0,
                pParameters: std::ptr::null(),
                NumStaticSamplers: 0,
                pStaticSamplers: std::ptr::null(),
                Flags: D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT,
            };
            let mut blob: Option<ID3DBlob> = None;
            D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None)
                .map_err(|e| create_err("the root signature", e))?;
            let blob =
                blob.ok_or_else(|| Dx12Error::Create("the root signature", "no blob".into()))?;
            let bytes = std::slice::from_raw_parts(
                blob.GetBufferPointer() as *const u8,
                blob.GetBufferSize(),
            );
            let root: ID3D12RootSignature = self
                .device
                .CreateRootSignature(0, bytes)
                .map_err(|e| create_err("the root signature object", e))?;

            // A bitwise copy, not a new reference: `pso_desc` is never dropped with a release of it,
            // and `root` outlives the call.
            let mut pso_desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
                pRootSignature: ManuallyDrop::new(Some(std::ptr::read(&root))),
                ..Default::default()
            };
            pso_desc.VS = D3D12_SHADER_BYTECODE {
                pShaderBytecode: vs.as_ptr().cast(),
                BytecodeLength: vs.len(),
            };
            pso_desc.PS = D3D12_SHADER_BYTECODE {
                pShaderBytecode: ps.as_ptr().cast(),
                BytecodeLength: ps.len(),
            };
            // The zeroed default blend state has a write mask of 0, which writes no pixels. Blending
            // is off, and all four colour channels are written.
            pso_desc.BlendState.RenderTarget[0] = D3D12_RENDER_TARGET_BLEND_DESC {
                BlendEnable: false.into(),
                LogicOpEnable: false.into(),
                SrcBlend: D3D12_BLEND_ONE,
                DestBlend: D3D12_BLEND_ZERO,
                BlendOp: D3D12_BLEND_OP_ADD,
                SrcBlendAlpha: D3D12_BLEND_ONE,
                DestBlendAlpha: D3D12_BLEND_ZERO,
                BlendOpAlpha: D3D12_BLEND_OP_ADD,
                LogicOp: D3D12_LOGIC_OP_NOOP,
                RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            pso_desc.RasterizerState.FillMode = D3D12_FILL_MODE_SOLID;
            pso_desc.RasterizerState.CullMode = D3D12_CULL_MODE_NONE;
            pso_desc.RasterizerState.DepthClipEnable = true.into();
            pso_desc.SampleMask = u32::MAX;
            pso_desc.PrimitiveTopologyType = D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE;
            pso_desc.NumRenderTargets = 1;
            pso_desc.RTVFormats[0] = SWAPCHAIN_FORMAT;
            pso_desc.SampleDesc.Count = 1;

            let pso: ID3D12PipelineState = self
                .device
                .CreateGraphicsPipelineState(&pso_desc)
                .map_err(|e| create_err("the pipeline state", e))?;
            Ok(Pipeline { root, pso })
        }
    }
}

impl Pipeline {
    /// Binds the pipeline and draws `vertex_count` vertices as a triangle list into the frame's
    /// render target. Call it inside the closure given to [`Swapchain::render`].
    ///
    /// # Safety
    /// `list` must be open for recording, and `rtv` must be a render-target view of the
    /// swapchain buffer the frame is drawing into.
    pub unsafe fn draw(
        &self,
        list: &ID3D12GraphicsCommandList,
        rtv: D3D12_CPU_DESCRIPTOR_HANDLE,
        (width, height): (u32, u32),
        vertex_count: u32,
    ) {
        unsafe {
            list.SetGraphicsRootSignature(&self.root);
            list.SetPipelineState(&self.pso);
            let viewport = D3D12_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: width as f32,
                Height: height as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            let scissor = RECT {
                left: 0,
                top: 0,
                right: width as i32,
                bottom: height as i32,
            };
            list.RSSetViewports(&[viewport]);
            list.RSSetScissorRects(&[scissor]);
            list.OMSetRenderTargets(1, Some(&rtv), false, None);
            list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            list.DrawInstanced(vertex_count, 1, 0, 0);
        }
    }
}

fn wide_to_string(wide: &[u16]) -> String {
    let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}

impl Swapchain {
    /// The width and height the swapchain buffers currently have.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Creates a render-target view for each back buffer.
    fn create_views(&mut self, device: &ID3D12Device) -> Result<()> {
        self.buffers.clear();
        let start = unsafe { self.rtv_heap.GetCPUDescriptorHandleForHeapStart() };
        for i in 0..BUFFER_COUNT {
            let buffer: ID3D12Resource = unsafe { self.swapchain.GetBuffer(i) }
                .map_err(|e| create_err("a back buffer", e))?;
            let handle = rtv_handle(start, i, self.rtv_size);
            unsafe { device.CreateRenderTargetView(&buffer, None, handle) };
            self.buffers.push(buffer);
        }
        Ok(())
    }

    /// Follows a window resize. A zero size (a minimized window) is ignored.
    pub fn resize(&mut self, gpu: &mut Gpu, size: PhysicalSize<u32>) -> Result<()> {
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        if self.width == size.width && self.height == size.height {
            return Ok(());
        }
        gpu.wait_for_gpu()?;
        // The buffers must be released before the swapchain can resize them.
        self.buffers.clear();
        unsafe {
            self.swapchain
                .ResizeBuffers(
                    BUFFER_COUNT,
                    size.width,
                    size.height,
                    DXGI_FORMAT_UNKNOWN,
                    DXGI_SWAP_CHAIN_FLAG(0),
                )
                .map_err(|e| win_err("resizing the swapchain", e))?;
        }
        self.width = size.width;
        self.height = size.height;
        self.create_views(&gpu.device)
    }

    /// Records one frame, presents it, and waits for the display.
    ///
    /// `draw` receives the open command list and the render-target view of the frame's back
    /// buffer, already in the render-target state. It must not close the list.
    pub fn render(
        &mut self,
        gpu: &mut Gpu,
        draw: impl FnOnce(&ID3D12GraphicsCommandList, D3D12_CPU_DESCRIPTOR_HANDLE),
    ) -> Result<()> {
        // Fence the previous frame before its allocator and back buffer are reused.
        gpu.wait_for_gpu()?;

        unsafe {
            let index = self.swapchain.GetCurrentBackBufferIndex();
            let buffer = &self.buffers[index as usize];
            gpu.allocator
                .Reset()
                .map_err(|e| win_err("resetting the command allocator", e))?;
            gpu.list
                .Reset(&gpu.allocator, None)
                .map_err(|e| win_err("resetting the command list", e))?;

            transition(
                &gpu.list,
                buffer,
                D3D12_RESOURCE_STATE_PRESENT,
                D3D12_RESOURCE_STATE_RENDER_TARGET,
            );
            let rtv = rtv_handle(
                self.rtv_heap.GetCPUDescriptorHandleForHeapStart(),
                index,
                self.rtv_size,
            );
            draw(&gpu.list, rtv);
            transition(
                &gpu.list,
                buffer,
                D3D12_RESOURCE_STATE_RENDER_TARGET,
                D3D12_RESOURCE_STATE_PRESENT,
            );

            gpu.list
                .Close()
                .map_err(|e| win_err("closing the command list", e))?;
            let list: ID3D12CommandList = gpu
                .list
                .cast()
                .map_err(|e| win_err("casting the command list", e))?;
            gpu.queue.ExecuteCommandLists(&[Some(list)]);

            // Sync interval 1 waits for vblank, which paces the loop.
            self.swapchain
                .Present(1, DXGI_PRESENT(0))
                .ok()
                .map_err(|e| win_err("presenting", e))?;
        }
        Ok(())
    }

    /// The window this swapchain presents to.
    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }
}

fn rtv_handle(
    start: D3D12_CPU_DESCRIPTOR_HANDLE,
    index: u32,
    size: u32,
) -> D3D12_CPU_DESCRIPTOR_HANDLE {
    D3D12_CPU_DESCRIPTOR_HANDLE {
        ptr: start.ptr + (index as usize) * (size as usize),
    }
}

/// Records a transition barrier on `buffer`.
///
/// The barrier holds a bitwise copy of the COM pointer, wrapped in `ManuallyDrop`, so no
/// reference count changes. The copy lives only for the `ResourceBarrier` call, and `buffer`
/// outlives it because the caller borrows it.
unsafe fn transition(
    list: &ID3D12GraphicsCommandList,
    buffer: &ID3D12Resource,
    before: D3D12_RESOURCE_STATES,
    after: D3D12_RESOURCE_STATES,
) {
    let transition = D3D12_RESOURCE_TRANSITION_BARRIER {
        pResource: std::mem::ManuallyDrop::new(Some(unsafe { std::ptr::read(buffer) })),
        Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
        StateBefore: before,
        StateAfter: after,
    };
    let barrier = D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: std::mem::ManuallyDrop::new(transition),
        },
    };
    unsafe { list.ResourceBarrier(&[barrier]) };
}
