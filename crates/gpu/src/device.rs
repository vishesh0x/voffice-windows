//! The graphics card (or Windows' own software for it), and what is kept on it.

use crate::{Frame, Item, Sheet};
use std::collections::HashMap;
use windows::core::{Interface, Result};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows_numerics::Matrix3x2;

/// The side of a kept square of pixels.
const TILE: f64 = 512.0;
/// The memory that kept squares and pictures may use.
const KEEP: usize = 384 << 20;

pub struct Gpu {
    pub(crate) dxgi: IDXGIDevice,
    pub(crate) factory: ID2D1Factory1,
    pub(crate) device: ID2D1Device,
    pub(crate) dc: ID2D1DeviceContext,
    /// The one that draws the kept squares, while `dc` draws the frame.
    side: ID2D1DeviceContext,
    pub(crate) write: IDWriteFactory,
    pub(crate) fonts: crate::fonts::Fonts,
    pub(crate) images: HashMap<u64, Kept<ID2D1Bitmap1>>,
    tiles: HashMap<(u64, u64, i32, i32), Kept<ID2D1Bitmap1>>,
    pub(crate) turn: u64,
}

pub(crate) struct Kept<T> {
    pub what: T,
    pub used: u64,
    pub bytes: usize,
}

impl Gpu {
    /// `soft`: draw with the processor, as on a computer without a graphics card.
    pub fn new(soft: bool) -> Result<Gpu> {
        let make = |kind| -> Result<ID3D11Device> {
            let mut d = None;
            // SAFETY: the pointers are to live values, and the call fills `d` when it succeeds.
            unsafe {
                D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, None)?;
            }
            d.ok_or_else(windows::core::Error::empty)
        };
        let d3d = if soft { make(D3D_DRIVER_TYPE_WARP)? } else { make(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| make(D3D_DRIVER_TYPE_WARP))? };
        let dxgi: IDXGIDevice = d3d.cast()?;
        // SAFETY: plain COM calls with live objects.
        unsafe {
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let device = factory.CreateDevice(&dxgi)?;
            let dc = device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let side = device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            for c in [&dc, &side] {
                c.SetUnitMode(D2D1_UNIT_MODE_PIXELS);
                c.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            }
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            Ok(Gpu { dxgi, factory, device, dc, side, write, fonts: Default::default(), images: HashMap::new(), tiles: HashMap::new(), turn: 0 })
        }
    }

    /// An empty picture that can be drawn on.
    pub(crate) fn canvas(&self, w: u32, h: u32, options: D2D1_BITMAP_OPTIONS) -> Result<ID2D1Bitmap1> {
        let p = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: options,
            colorContext: std::mem::ManuallyDrop::new(None),
        };
        // SAFETY: no pixels are given, so the call reads nothing.
        unsafe { self.dc.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &p) }
    }

    /// Draws a frame on the target of the main context. `scale`: pixels for each unit of the frame.
    pub(crate) fn frame(&mut self, f: &Frame, scale: f64) -> Result<()> {
        self.turn += 1;
        // The kept squares are drawn first, because a context has one target at a time.
        let mut put: Vec<(ID2D1Bitmap1, f64, f64, (f64, f64, f64, f64))> = Vec::new();
        let mut order: Vec<std::ops::Range<usize>> = Vec::new();
        for i in &f.items {
            let from = put.len();
            if let Item::Sheet(s) = i {
                self.squares(s, scale, f, &mut put)?;
            }
            order.push(from..put.len());
        }
        let mut slow = crate::Slow::new();
        let dc = self.dc.clone();
        // SAFETY: the target is set by the caller; every begin has its end.
        unsafe {
            dc.BeginDraw();
            dc.SetTransform(&Matrix3x2::identity());
            dc.Clear(Some(&color(f.back)));
        }
        for (i, r) in f.items.iter().zip(order) {
            match i {
                Item::Sheet(_) => {
                    for (b, x, y, clip) in &put[r] {
                        // SAFETY: as above; the rectangles live through the calls.
                        unsafe {
                            let size = b.GetPixelSize();
                            let to = D2D_RECT_F { left: *x as f32, top: *y as f32, right: (*x + f64::from(size.width)) as f32, bottom: (*y + f64::from(size.height)) as f32 };
                            let c = D2D_RECT_F { left: clip.0 as f32, top: clip.1 as f32, right: clip.2 as f32, bottom: clip.3 as f32 };
                            dc.PushAxisAlignedClip(&c, D2D1_ANTIALIAS_MODE_ALIASED);
                            dc.DrawBitmap(b, Some(&to), 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None);
                            dc.PopAxisAlignedClip();
                        }
                    }
                }
                Item::Scene(s) => self.scene(&dc, s, cairo::Matrix::new(scale, 0.0, 0.0, scale, 0.0, 0.0), (f.w * scale, f.h * scale)),
            }
        }
        // SAFETY: as above.
        let r = unsafe { dc.EndDraw(None, None) };
        slow.say(|| format!("the frame of {} parts", f.items.len()));
        self.tidy();
        r
    }

    /// The kept squares of a page that the frame shows, each with its place in pixels and the part that shows.
    fn squares(&mut self, s: &Sheet, scale: f64, f: &Frame, put: &mut Vec<(ID2D1Bitmap1, f64, f64, (f64, f64, f64, f64))>) -> Result<()> {
        // A page starts on a whole pixel, so that its squares fit together and a scroll does not blur it.
        let (x0, y0) = ((s.x * scale).round(), (s.y * scale).round());
        let (w, h) = ((s.w * scale).round().max(1.0), (s.h * scale).round().max(1.0));
        let (fw, fh) = (f.w * scale, f.h * scale);
        let z = s.zoom * scale;
        let first = |a: f64| ((-a) / TILE).floor().max(0.0) as i32;
        let last = |a: f64, len: f64, room: f64| (((room - a).min(len)) / TILE).ceil() as i32;
        for ty in first(y0)..last(y0, h, fh) {
            for tx in first(x0)..last(x0, w, fw) {
                let key = (s.key, z.to_bits(), tx, ty);
                let (dx, dy) = (f64::from(tx) * TILE, f64::from(ty) * TILE);
                let turn = self.turn;
                let b = if let Some(k) = self.tiles.get_mut(&key) {
                    k.used = turn;
                    k.what.clone()
                } else {
                    let (tw, th) = ((w - dx).min(TILE), (h - dy).min(TILE));
                    let b = self.canvas(tw.ceil() as u32, th.ceil() as u32, D2D1_BITMAP_OPTIONS_TARGET)?;
                    let side = self.side.clone();
                    // SAFETY: `b` lives until the target is taken away again.
                    unsafe {
                        side.SetTarget(&b);
                        side.BeginDraw();
                        side.SetTransform(&Matrix3x2::identity());
                        side.Clear(Some(&color(0)));
                    }
                    let mut slow = crate::Slow::new();
                    self.scene(&side, &s.scene, cairo::Matrix::new(z, 0.0, 0.0, z, -dx, -dy), (tw, th));
                    slow.say(|| format!("the {} operations of a square", s.scene.ops.len()));
                    // SAFETY: as above.
                    let r = unsafe {
                        let r = side.EndDraw(None, None);
                        side.SetTarget(None);
                        r
                    };
                    r?;
                    slow.say(|| "the end of a square".into());
                    self.tiles.insert(key, Kept { what: b.clone(), used: turn, bytes: (tw * th * 4.0) as usize });
                    b
                };
                put.push((b, x0 + dx, y0 + dy, (x0.max(0.0), y0.max(0.0), (x0 + w).min(fw), (y0 + h).min(fh))));
            }
        }
        Ok(())
    }

    /// Lets go what was not used for the longest time.
    fn tidy(&mut self) {
        let mut ages: Vec<(u64, usize)> = self.tiles.values().map(|k| (k.used, k.bytes)).chain(self.images.values().map(|k| (k.used, k.bytes))).collect();
        let mut all: usize = ages.iter().map(|a| a.1).sum();
        if all <= KEEP {
            return;
        }
        ages.sort_unstable();
        let mut limit = 0;
        for (used, bytes) in ages {
            if all <= KEEP / 2 || used == self.turn {
                break;
            }
            limit = used;
            all -= bytes;
        }
        self.tiles.retain(|_, k| k.used > limit);
        self.images.retain(|_, k| k.used > limit);
    }

    /// Forgets the kept squares.
    pub fn forget(&mut self) {
        self.tiles.clear();
    }

    /// The pixels of a frame, blue, green, red and alpha in rows without gaps, with their width and height.
    pub fn picture(&mut self, f: &Frame, scale: f64) -> Result<(Vec<u8>, u32, u32)> {
        let (w, h) = ((f.w * scale).ceil().max(1.0) as u32, (f.h * scale).ceil().max(1.0) as u32);
        let to = self.canvas(w, h, D2D1_BITMAP_OPTIONS_TARGET)?;
        let read = self.canvas(w, h, D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)?;
        // SAFETY: the map gives `pitch * h` bytes until the unmap.
        unsafe {
            self.dc.SetTarget(&to);
            let r = self.frame(f, scale);
            self.dc.SetTarget(None);
            r?;
            read.CopyFromBitmap(None, &to, None)?;
            let m = read.Map(D2D1_MAP_OPTIONS_READ)?;
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                out.extend_from_slice(std::slice::from_raw_parts(m.bits.add((y * m.pitch) as usize), (w * 4) as usize));
            }
            read.Unmap()?;
            Ok((out, w, h))
        }
    }
}

pub(crate) fn color(c: u32) -> D2D1_COLOR_F {
    let f = |k: u32| (c >> k & 255) as f32 / 255.0;
    D2D1_COLOR_F { r: f(16), g: f(8), b: f(0), a: f(24) }
}
