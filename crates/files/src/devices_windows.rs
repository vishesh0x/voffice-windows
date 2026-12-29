//! Scanners and the reading of text in pictures, with the parts that Windows has for them.

use std::path::PathBuf;
use windows::core::{Result as Win, HSTRING};
use windows::Devices::Enumeration::{DeviceClass, DeviceInformation};
use windows::Devices::Scanners::{ImageScanner, ImageScannerColorMode, ImageScannerFormat, ImageScannerResolution, ImageScannerScanSource};
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::StorageFolder;
use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};

/// The languages that Windows can read, each with its short name in the other code of the app.
const NAMES: [(&str, &str); 24] = [
    ("en", "eng"), ("de", "deu"), ("fr", "fra"), ("es", "spa"), ("pt", "por"), ("hi", "hin"), ("id", "ind"), ("it", "ita"), ("nl", "nld"), ("pl", "pol"), ("ru", "rus"), ("uk", "ukr"),
    ("tr", "tur"), ("sv", "swe"), ("mr", "mar"), ("ta", "tam"), ("te", "tel"), ("bn", "ben"), ("gu", "guj"), ("ja", "jpn"), ("ko", "kor"), ("zh", "chi_sim"), ("ar", "ara"), ("ur", "urd"),
];

/// Whether this computer has a part. The names are those of the programs that do this on Linux.
pub fn have(part: &str) -> bool {
    match part {
        "scanimage" => true,
        "tesseract" => !reading_languages().is_empty(),
        _ => false,
    }
}

fn message(e: windows::core::Error) -> String {
    let m = e.message();
    if m.is_empty() { crate::words("The program failed.") } else { m.trim().to_string() }
}

/// The scanners of this computer: (its number in Windows, the name for a person).
pub fn scanners() -> Result<Vec<(String, String)>, String> {
    let all = || -> Win<Vec<(String, String)>> {
        let l = DeviceInformation::FindAllAsyncDeviceClass(DeviceClass::ImageScanner)?.join()?;
        l.into_iter().map(|d| Ok((d.Id()?.to_string(), d.Name()?.to_string()))).collect()
    };
    all().map_err(message)
}

/// Scans one page in colour, as a picture file.
pub fn scan(device: &str, dpi: u32) -> Result<Vec<u8>, String> {
    let folder = Temp::new().map_err(|e| e.to_string())?;
    let go = || -> Win<Vec<u8>> {
        let s = ImageScanner::FromIdAsync(&HSTRING::from(device))?.join()?;
        // The glass is for one page; a scanner without it takes the page from the feeder.
        let source = [ImageScannerScanSource::Flatbed, ImageScannerScanSource::Feeder, ImageScannerScanSource::AutoConfigured].into_iter().find(|k| s.IsScanSourceSupported(*k).unwrap_or(false)).unwrap_or(ImageScannerScanSource::Default);
        let want = ImageScannerResolution { DpiX: dpi as f32, DpiY: dpi as f32 };
        match source {
            ImageScannerScanSource::Flatbed => {
                let c = s.FlatbedConfiguration()?;
                let _ = c.SetDesiredResolution(want);
                if c.IsColorModeSupported(ImageScannerColorMode::Color)? {
                    c.SetColorMode(ImageScannerColorMode::Color)?;
                }
                for f in [ImageScannerFormat::Png, ImageScannerFormat::Jpeg, ImageScannerFormat::DeviceIndependentBitmap] {
                    if c.IsFormatSupported(f)? {
                        c.SetFormat(f)?;
                        break;
                    }
                }
            }
            ImageScannerScanSource::Feeder => {
                let c = s.FeederConfiguration()?;
                let _ = c.SetDesiredResolution(want);
                if c.IsColorModeSupported(ImageScannerColorMode::Color)? {
                    c.SetColorMode(ImageScannerColorMode::Color)?;
                }
                c.SetMaxNumberOfPages(1)?;
                for f in [ImageScannerFormat::Png, ImageScannerFormat::Jpeg, ImageScannerFormat::DeviceIndependentBitmap] {
                    if c.IsFormatSupported(f)? {
                        c.SetFormat(f)?;
                        break;
                    }
                }
            }
            _ => {}
        }
        let to = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(folder.0.as_path()))?.join()?;
        let work = s.ScanFilesToFolderAsync(source, &to)?;
        let files = work.join()?.ScannedFiles()?;
        let path = files.GetAt(0)?.Path()?.to_string();
        Ok(std::fs::read(path).unwrap_or_default())
    };
    match go() {
        Ok(b) if b.is_empty() => Err(crate::words("The program failed.")),
        r => r.map_err(message),
    }
}

/// The languages that Windows can read here, as `eng`.
pub fn reading_languages() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in OcrEngine::AvailableRecognizerLanguages().into_iter().flatten() {
        let tag = l.LanguageTag().map(|t| t.to_string()).unwrap_or_default();
        let short = tag.split('-').next().unwrap_or("").to_string();
        let name = NAMES.iter().find(|n| n.0 == short).map_or(tag, |n| n.1.to_string());
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// The words of a picture, as the table that `scan_export::tesseract_lines` reads.
pub fn read_text(jpeg: &[u8], languages: &[String]) -> Result<String, String> {
    let go = || -> Win<String> {
        let s = InMemoryRandomAccessStream::new()?;
        let w = DataWriter::CreateDataWriter(&s)?;
        w.WriteBytes(jpeg)?;
        w.StoreAsync()?.join()?;
        w.DetachStream()?;
        s.Seek(0)?;
        let bitmap = BitmapDecoder::CreateAsync(&s)?.join()?.GetSoftwareBitmapConvertedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied)?.join()?;
        // Windows reads one language at a time; the first one is the language of the person.
        let mut best: (usize, String) = (0, String::from("level\n"));
        let tags: Vec<String> = OcrEngine::AvailableRecognizerLanguages()?.into_iter().filter_map(|l| Some(l.LanguageTag().ok()?.to_string())).collect();
        let mut done: Vec<&str> = Vec::new();
        for want in languages {
            let short = NAMES.iter().find(|n| n.1 == want).map_or(want.as_str(), |n| n.0);
            let Some(tag) = tags.iter().find(|t| t.split('-').next() == Some(short) || *t == want) else { continue };
            if done.contains(&tag.as_str()) {
                continue;
            }
            done.push(tag);
            let e = OcrEngine::TryCreateFromLanguage(&Language::CreateLanguage(&HSTRING::from(tag.as_str()))?)?;
            let r = e.RecognizeAsync(&bitmap)?.join()?;
            let (mut out, mut letters) = (String::from("level\n"), 0);
            for (i, l) in r.Lines()?.into_iter().enumerate() {
                for (k, w) in l.Words()?.into_iter().enumerate() {
                    let (t, b) = (w.Text()?.to_string().replace(['\t', '\n', '\r'], " "), w.BoundingRect()?);
                    letters += t.chars().filter(|c| c.is_alphanumeric()).count();
                    out += &format!("5\t1\t1\t1\t{i}\t{k}\t{}\t{}\t{}\t{}\t95\t{t}\n", b.X as i32, b.Y as i32, b.Width.ceil() as i32, b.Height.ceil() as i32);
                }
            }
            if letters > best.0 {
                best = (letters, out);
            }
        }
        Ok(best.1)
    };
    go().map_err(message)
}

/// A new folder that goes at the end.
struct Temp(PathBuf);
impl Temp {
    fn new() -> std::io::Result<Temp> {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let p = std::env::temp_dir().join(format!("voffice-scan-{}-{seed}", std::process::id()));
        std::fs::create_dir(&p)?;
        Ok(Temp(p))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_reads_the_words_of_a_picture() {
        // A computer without a language for reading gives an empty list, and then the button in the program is grey.
        let l = reading_languages();
        println!("languages for reading: {l:?}; scanners: {:?}", scanners());
        if l.is_empty() {
            return;
        }
        let t = read_text(include_bytes!("../tests/words.png"), &l).unwrap();
        println!("{t}");
        assert!(t.contains("Voffice") && t.contains("letters"), "{t}");
    }
}
