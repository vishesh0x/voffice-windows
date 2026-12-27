//! Pages on a printer, as lines and text and not as pictures.

use crate::Gpu;
use cairo::{Matrix, Scene};
use windows::core::{Result, HSTRING};
use windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_F;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Imaging::D2D::IWICImagingFactory2;
use windows::Win32::Graphics::Imaging::CLSID_WICImagingFactory;
use windows::Win32::Storage::Xps::Printing::{IPrintDocumentPackageTarget, IPrintDocumentPackageTargetFactory, PrintDocumentPackageTargetFactory};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER, STGM_CREATE, STGM_READWRITE};
use windows::Win32::UI::Shell::SHCreateStreamOnFileEx;

/// Prints pages, each with its size in points. `paper` is the size of the paper in points; a page of another size shrinks to fit.
/// `out`: a file instead of the printer, for a printer that
/// makes files.
pub fn print(gpu: &mut Gpu, printer: &str, job: &str, pages: &[(f64, f64, Scene)], paper: Option<(f64, f64)>, out: Option<&str>) -> Result<()> {
    // SAFETY: COM calls with live objects. The caller has started COM on this thread.
    unsafe {
        let factory: IPrintDocumentPackageTargetFactory = CoCreateInstance(&PrintDocumentPackageTargetFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = match out {
            Some(p) => Some(SHCreateStreamOnFileEx(&HSTRING::from(p), STGM_CREATE.0 | STGM_READWRITE.0, 0x80, true, None)?),
            None => None,
        };
        let target: IPrintDocumentPackageTarget = factory.CreateDocumentPackageTargetForPrintJob(&HSTRING::from(printer), &HSTRING::from(job), stream.as_ref(), None)?;
        let wic: IWICImagingFactory2 = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let control = gpu.device.CreatePrintControl(&wic, &target, None)?;
        let dc = gpu.device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        for (w, h, scene) in pages {
            // Direct2D counts paper in 1/96 inch.
            let k = 96.0 / 72.0;
            let (pw, ph) = paper.map_or((*w, *h), |p| if (p.0 > p.1) == (w > h) { p } else { (p.1, p.0) });
            let fit = (pw / w).min(ph / h).min(1.0);
            let list = dc.CreateCommandList()?;
            dc.SetTarget(&list);
            dc.BeginDraw();
            let m = Matrix::new(k * fit, 0.0, 0.0, k * fit, (pw - w * fit) / 2.0 * k, (ph - h * fit) / 2.0 * k);
            gpu.scene(&dc, scene, m, (pw * k, ph * k));
            dc.EndDraw(None, None)?;
            dc.SetTarget(None);
            list.Close()?;
            control.AddPage(&list, D2D_SIZE_F { width: (pw * k) as f32, height: (ph * k) as f32 }, None, None, None)?;
        }
        control.Close()?;
        Ok(())
    }
}
