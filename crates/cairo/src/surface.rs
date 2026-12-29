use crate::{raster, Error, Scene, Target};
use std::cell::{OnceCell, RefCell, RefMut};
use std::ops::{Deref, DerefMut};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    ARgb32,
}

struct Inner {
    id: AtomicU64,
    w: i32,
    h: i32,
    /// Four bytes a pixel: blue, green, red and alpha on this computer, with the colours multiplied by the alpha.
    data: RefCell<Vec<u8>>,
    /// Drawing that is not in the pixels yet.
    todo: Rc<RefCell<Scene>>,
    jpeg: RefCell<Option<Rc<Vec<u8>>>>,
    skia: RefCell<OnceCell<Rc<tiny_skia::Pixmap>>>,
}

/// A picture in memory. Its clones are the same picture.
#[derive(Clone)]
pub struct ImageSurface(Rc<Inner>);

impl std::fmt::Debug for ImageSurface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ImageSurface {} ({} x {})", self.id(), self.0.w, self.0.h)
    }
}

fn next() -> u64 {
    static N: AtomicU64 = AtomicU64::new(1);
    N.fetch_add(1, Ordering::Relaxed)
}

impl ImageSurface {
    pub fn create(_: Format, w: i32, h: i32) -> Result<ImageSurface, Error> {
        // The limit of Cairo.
        if w < 0 || h < 0 || w > 32767 || h > 32767 {
            return Err(Error::InvalidSize);
        }
        let data = vec![0; w as usize * h as usize * 4];
        Ok(ImageSurface(Rc::new(Inner { id: next().into(), w, h, data: RefCell::new(data), todo: Rc::default(), jpeg: RefCell::default(), skia: RefCell::default() })))
    }

    /// Pixels that are made already, in rows without gaps.
    pub fn create_for_data(data: Vec<u8>, _: Format, w: i32, h: i32, stride: i32) -> Result<ImageSurface, Error> {
        if w < 0 || h < 0 || stride != w * 4 || data.len() != w as usize * h as usize * 4 {
            return Err(Error::InvalidSize);
        }
        Ok(ImageSurface(Rc::new(Inner { id: next().into(), w, h, data: RefCell::new(data), todo: Rc::default(), jpeg: RefCell::default(), skia: RefCell::default() })))
    }

    /// The pixels of a picture that tiny-skia made.
    pub(crate) fn of_skia(p: tiny_skia::Pixmap) -> Option<ImageSurface> {
        let data = p.data().as_chunks::<4>().0.iter().flat_map(|c| u32::from_be_bytes([c[3], c[0], c[1], c[2]]).to_ne_bytes()).collect();
        let s = ImageSurface::create_for_data(data, crate::Format::ARgb32, p.width() as i32, p.height() as i32, p.width() as i32 * 4).ok()?;
        let _ = s.0.skia.borrow().set(Rc::new(p));
        Some(s)
    }

    /// A number for these pixels. It changes when the pixels change.
    pub fn id(&self) -> u64 {
        self.0.id.load(Ordering::Relaxed)
    }
    pub fn width(&self) -> i32 {
        self.0.w
    }
    pub fn height(&self) -> i32 {
        self.0.h
    }
    pub fn stride(&self) -> i32 {
        self.0.w * 4
    }

    /// Puts the drawing into the pixels.
    pub fn flush(&self) {
        let scene = std::mem::take(&mut *self.0.todo.borrow_mut());
        if scene.ops.is_empty() {
            return;
        }
        raster::onto(&scene, &mut self.0.data.borrow_mut(), self.0.w as u32, self.0.h as u32);
        self.mark_dirty();
    }

    pub fn mark_dirty(&self) {
        self.0.id.store(next(), Ordering::Relaxed);
        self.0.skia.borrow_mut().take();
    }

    pub fn data(&mut self) -> Result<ImageSurfaceData<'_>, Error> {
        self.flush();
        self.mark_dirty();
        Ok(ImageSurfaceData(self.0.data.borrow_mut()))
    }

    /// The pixels, to read only.
    pub fn pixels(&self) -> std::cell::Ref<'_, Vec<u8>> {
        self.flush();
        self.0.data.borrow()
    }

    /// A JPEG file with the same picture: a PDF takes it as it is.
    pub fn set_mime_data(&self, kind: &str, data: Vec<u8>) -> Result<(), Error> {
        if kind == "image/jpeg" {
            self.0.jpeg.replace(Some(Rc::new(data)));
        }
        Ok(())
    }

    pub fn jpeg(&self) -> Option<Rc<Vec<u8>>> {
        self.0.jpeg.borrow().clone()
    }

    /// Writes the picture as a PNG file.
    pub fn write_to_png(&self, w: &mut impl std::io::Write) -> Result<(), Error> {
        let p = self.skia().ok_or(Error::InvalidSize)?;
        let bytes = p.encode_png().map_err(|_| Error::WriteError)?;
        w.write_all(&bytes).map_err(|_| Error::WriteError)
    }

    pub(crate) fn skia(&self) -> Option<Rc<tiny_skia::Pixmap>> {
        self.flush();
        if let Some(p) = self.0.skia.borrow().get() {
            return Some(p.clone());
        }
        let mut p = tiny_skia::Pixmap::new(self.0.w.max(0) as u32, self.0.h.max(0) as u32)?;
        for (to, from) in p.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(self.0.data.borrow().as_chunks::<4>().0) {
            let [a, r, g, b] = u32::from_ne_bytes(*from).to_be_bytes();
            // A picture with a colour brighter than its alpha would break the arithmetic of tiny-skia.
            *to = [r.min(a), g.min(a), b.min(a), a];
        }
        let p = Rc::new(p);
        let _ = self.0.skia.borrow().set(p.clone());
        Some(p)
    }
}

impl Target for ImageSurface {
    fn scene(&self) -> Rc<RefCell<Scene>> {
        self.0.todo.clone()
    }
}

impl AsRef<ImageSurface> for ImageSurface {
    fn as_ref(&self) -> &ImageSurface {
        self
    }
}

pub struct ImageSurfaceData<'a>(RefMut<'a, Vec<u8>>);

impl Deref for ImageSurfaceData<'_> {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.0
    }
}
impl DerefMut for ImageSurfaceData<'_> {
    fn deref_mut(&mut self) -> &mut [u8] {
        &mut self.0
    }
}
