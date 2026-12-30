//! The pixels of a SwapChainPanel, the place in a WinUI window where Voffice draws by itself.

// The names are those of Windows.
#![allow(non_snake_case)]

use crate::{Frame, Gpu};
use std::ffi::c_void;
use windows::core::{interface, IUnknown, IUnknown_Vtbl, Interface, Result, HRESULT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;

/// The way of WinUI 3 (not of older UWP) to give a panel its pixels.
#[interface("63aad0b8-7c24-40ff-85a8-640d944cc325")]
unsafe trait ISwapChainPanelNative: IUnknown {
    fn SetSwapChain(&self, chain: *mut c_void) -> HRESULT;
}

pub struct Panel {
    chain: IDXGISwapChain1,
    w: u32,
    h: u32,
    scale: f64,
}

impl Panel {
    /// # Safety
    /// `panel` is the COM pointer of a live SwapChainPanel of WinUI 3, and the call comes from its thread.
    pub unsafe fn new(gpu: &Gpu, panel: *mut c_void) -> Result<Panel> {
        let (w, h) = (16, 16);
        let d = DXGI_SWAP_CHAIN_DESC1 {
            Width: w,
            Height: h,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            Stereo: false.into(),
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            Flags: 0,
        };
        let adapter = gpu.dxgi.GetAdapter()?;
        let factory: IDXGIFactory2 = adapter.GetParent()?;
        let chain = factory.CreateSwapChainForComposition(&gpu.dxgi, &d, None)?;
        let Some(p) = IUnknown::from_raw_borrowed(&panel) else { return Err(windows::core::Error::empty()) };
        let native: ISwapChainPanelNative = p.cast()?;
        native.SetSwapChain(chain.as_raw()).ok()?;
        Ok(Panel { chain, w, h, scale: 1.0 })
    }

    /// Draws a frame and shows it. `scale`: pixels for each unit of the frame.
    pub fn show(&mut self, gpu: &mut Gpu, f: &Frame, scale: f64) -> Result<()> {
        let (w, h) = (((f.w * scale).round() as u32).clamp(1, 16384), ((f.h * scale).round() as u32).clamp(1, 16384));
        // SAFETY: the target is taken away before the buffers change size.
        unsafe {
            gpu.dc.SetTarget(None);
            if (w, h) != (self.w, self.h) {
                self.chain.ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
                (self.w, self.h) = (w, h);
                self.scale = 0.0;
            }
            if scale != self.scale {
                // The panel counts in units, so the pixels shrink by the scale of the screen.
                let m = DXGI_MATRIX_3X2_F { _11: (1.0 / scale) as f32, _22: (1.0 / scale) as f32, ..Default::default() };
                self.chain.cast::<IDXGISwapChain2>()?.SetMatrixTransform(&m)?;
                self.scale = scale;
            }
            let back: IDXGISurface = self.chain.GetBuffer(0)?;
            let p = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                colorContext: std::mem::ManuallyDrop::new(None),
            };
            let target = gpu.dc.CreateBitmapFromDxgiSurface(&back, Some(&p))?;
            gpu.dc.SetTarget(&target);
            let r = gpu.frame(f, scale);
            gpu.dc.SetTarget(None);
            r?;
            let mut slow = crate::Slow::new();
            let r = self.chain.Present(1, DXGI_PRESENT(0)).ok();
            slow.say(|| "the present".into());
            r
        }
    }
}
