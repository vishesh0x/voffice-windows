//! Font files for DirectWrite, from the memory of the program: the same bytes that the text was laid out with.

use cairo::Font;
use std::collections::HashMap;
use windows::core::{Interface, Result, BOOL};
use windows::Win32::Graphics::DirectWrite::*;

#[derive(Default)]
pub(crate) struct Fonts {
    loader: Option<IDWriteInMemoryFontFileLoader>,
    faces: HashMap<u64, Option<Face>>,
}

#[derive(Clone)]
pub(crate) struct Face {
    pub face: IDWriteFontFace,
    pub colors: bool,
}

impl Fonts {
    pub fn face(&mut self, write: &IDWriteFactory, f: &Font) -> Option<Face> {
        if let Some(k) = self.faces.get(&f.id) {
            return k.clone();
        }
        let made = self.make(write, f).ok();
        self.faces.insert(f.id, made.clone());
        made
    }

    fn make(&mut self, write: &IDWriteFactory, f: &Font) -> Result<Face> {
        // SAFETY: COM calls with live objects. The loader copies the bytes, because no owner is given.
        unsafe {
            let w5: IDWriteFactory5 = write.cast()?;
            if self.loader.is_none() {
                let l = w5.CreateInMemoryFontFileLoader()?;
                write.RegisterFontFileLoader(&l)?;
                self.loader = Some(l);
            }
            let Some(loader) = &self.loader else { return Err(windows::core::Error::empty()) };
            let bytes: &[u8] = (*f.data).as_ref();
            let file = loader.CreateInMemoryFontFileReference(write, bytes.as_ptr().cast(), bytes.len() as u32, None)?;
            let bold = if f.embolden { DWRITE_FONT_SIMULATIONS_BOLD } else { DWRITE_FONT_SIMULATIONS_NONE };
            let face: IDWriteFontFace = if f.axes.is_empty() {
                let (mut ok, mut kind, mut face, mut n) = (BOOL(0), DWRITE_FONT_FILE_TYPE_UNKNOWN, DWRITE_FONT_FACE_TYPE_UNKNOWN, 0u32);
                file.Analyze(&mut ok, &mut kind, Some(&mut face), &mut n)?;
                write.CreateFontFace(face, &[Some(file)], f.index, bold)?
            } else {
                let w6: IDWriteFactory6 = write.cast()?;
                let axes: Vec<DWRITE_FONT_AXIS_VALUE> = f.axes.iter().map(|(t, v)| DWRITE_FONT_AXIS_VALUE { axisTag: DWRITE_FONT_AXIS_TAG(u32::from_le_bytes(*t)), value: *v }).collect();
                let r = w6.CreateFontFaceReference(&file, f.index, bold, &axes)?;
                r.CreateFontFace()?.cast()?
            };
            let colors = face.cast::<IDWriteFontFace2>().is_ok_and(|f| f.IsColorFont().as_bool());
            Ok(Face { face, colors })
        }
    }
}
