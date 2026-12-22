// SPDX-License-Identifier: MIT OR Apache-2.0
//! CPU rendering for tpt-window windows. [`tpt-raster`](tpt_raster) draws into an RGBA8 buffer,
//! and [`Window::present_rgba`] shows it.
//!
//! ```ignore
//! let mut frame = tpt_window_raster::CpuFrame::new(window.size())?;
//! // on Resized: frame.resize(size)?;
//! frame.render(&window, Rgba8 { r: 20, g: 24, b: 32, a: 255 }, |canvas| {
//!     rasterize_path(canvas, &path, &Affine2::IDENTITY, FillRule::NonZero, &paint)?;
//! })?;
//! ```
//!
//! The CPU path has no vertical sync. The caller paces the loop, for example with a sleep.

#![warn(missing_docs)]

use std::fmt;

pub use tpt_canvas;
pub use tpt_color;
pub use tpt_raster;

use tpt_color::ColorSpaceId;
use tpt_raster::Surface;
use tpt_raster::SurfaceError;
use tpt_raster::pixel::Rgba8;
use tpt_window::{PhysicalSize, Window, WindowError};

/// What went wrong creating a frame or showing it.
#[derive(Debug)]
pub enum RasterError {
    /// The rasterizer could not create or use its surface.
    Surface(SurfaceError),
    /// The window could not show the frame.
    Window(WindowError),
}

impl fmt::Display for RasterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RasterError::Surface(e) => write!(f, "rasterizer surface: {e}"),
            RasterError::Window(e) => write!(f, "cannot show the frame: {e}"),
        }
    }
}

impl std::error::Error for RasterError {}

impl From<SurfaceError> for RasterError {
    fn from(e: SurfaceError) -> Self {
        RasterError::Surface(e)
    }
}

impl From<WindowError> for RasterError {
    fn from(e: WindowError) -> Self {
        RasterError::Window(e)
    }
}

/// An RGBA8 surface the size of a window's client area, drawn with tpt-raster.
pub struct CpuFrame {
    canvas: Surface<'static, Rgba8>,
}

impl CpuFrame {
    /// Creates a frame of `size` pixels. A zero dimension is raised to one.
    pub fn new(size: PhysicalSize<u32>) -> Result<Self, RasterError> {
        Ok(Self {
            canvas: Surface::new(size.width.max(1), size.height.max(1), ColorSpaceId::Srgb)?,
        })
    }

    /// The frame's size in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.canvas.width(), self.canvas.height())
    }

    /// Follows a window resize. A zero size (a minimized window) is ignored, and the frame is
    /// reallocated only when the size changes.
    pub fn resize(&mut self, size: PhysicalSize<u32>) -> Result<(), RasterError> {
        if size.width == 0 || size.height == 0 || self.size() == (size.width, size.height) {
            return Ok(());
        }
        self.canvas = Surface::new(size.width, size.height, ColorSpaceId::Srgb)?;
        Ok(())
    }

    /// Clears the frame to `clear`, then runs `draw` on it. Nothing is shown yet.
    pub fn draw(&mut self, clear: Rgba8, draw: impl FnOnce(&mut Surface<'static, Rgba8>)) {
        self.canvas.clear(clear);
        draw(&mut self.canvas);
    }

    /// The frame's pixels: RGBA8, top-down, not premultiplied, as [`Window::present_rgba`] expects.
    pub fn pixels(&self) -> &[u8] {
        self.canvas.as_slice().as_flattened()
    }

    /// Shows the frame in `window`. The frame must match the window's client size.
    pub fn present(&self, window: &Window) -> Result<(), RasterError> {
        let (w, h) = self.size();
        window.present_rgba(self.pixels(), w, h)?;
        Ok(())
    }

    /// [`draw`](Self::draw) and then [`present`](Self::present).
    pub fn render(
        &mut self,
        window: &Window,
        clear: Rgba8,
        draw: impl FnOnce(&mut Surface<'static, Rgba8>),
    ) -> Result<(), RasterError> {
        self.draw(clear, draw);
        self.present(window)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_canvas::{Affine2, FillRule, FlattenedPath, Paint};
    use tpt_raster::rasterize::rasterize_path;

    const CLEAR: Rgba8 = Rgba8 {
        r: 20,
        g: 24,
        b: 32,
        a: 255,
    };

    #[test]
    fn triangle_covers_the_centre_and_not_the_corners() {
        let mut frame = CpuFrame::new(PhysicalSize::new(64, 48)).unwrap();
        frame.draw(CLEAR, |canvas| {
            let mut path = FlattenedPath::new();
            path.push_contour(vec![[32.0, 4.0], [4.0, 44.0], [60.0, 44.0]]);
            rasterize_path(
                canvas,
                &path,
                &Affine2::IDENTITY,
                FillRule::NonZero,
                &Paint::Solid([1.0, 0.0, 0.0, 1.0]),
            )
            .unwrap();
        });
        let centre = canvas_pixel(&frame, 32, 30);
        assert_eq!(
            (centre.r, centre.g, centre.b),
            (255, 0, 0),
            "centre is painted"
        );
        assert_eq!(
            canvas_pixel(&frame, 0, 0),
            CLEAR,
            "top-left corner keeps the clear colour"
        );
        assert_eq!(
            canvas_pixel(&frame, 63, 47),
            CLEAR,
            "bottom-right corner keeps the clear colour"
        );
    }

    #[test]
    fn pixels_are_rgba_rows_top_down() {
        let mut frame = CpuFrame::new(PhysicalSize::new(3, 2)).unwrap();
        frame.draw(
            Rgba8 {
                r: 1,
                g: 2,
                b: 3,
                a: 4,
            },
            |_| {},
        );
        let pixels = frame.pixels();
        assert_eq!(pixels.len(), 3 * 2 * 4);
        assert_eq!(&pixels[..4], &[1, 2, 3, 4]);
    }

    #[test]
    fn resize_ignores_zero_and_reallocates_on_change() {
        let mut frame = CpuFrame::new(PhysicalSize::new(8, 8)).unwrap();
        frame.resize(PhysicalSize::new(0, 0)).unwrap();
        assert_eq!(frame.size(), (8, 8));
        frame.resize(PhysicalSize::new(16, 4)).unwrap();
        assert_eq!(frame.size(), (16, 4));
        assert_eq!(frame.pixels().len(), 16 * 4 * 4);
    }

    fn canvas_pixel(frame: &CpuFrame, x: u32, y: u32) -> Rgba8 {
        frame.canvas.get_pixel(x, y)
    }
}
