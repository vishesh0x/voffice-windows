//! The kinds of files that Voffice opens, for the Open with menu of Windows.

pub struct Kind {
    /// The name in the registry.
    pub id: &'static str,
    /// What Explorer calls the file.
    pub words: &'static str,
    pub icon: &'static str,
    pub ends: &'static [&'static str],
}

pub const KINDS: [Kind; 5] = [
    Kind { id: "Voffice.Document", words: "Document", icon: "document.ico", ends: &["docx", "docm", "dotx", "dotm", "doc", "dot", "wps", "odt", "ott", "fodt", "sxw", "stw", "rtf", "md", "markdown", "txt", "html", "htm", "xhtml", "epub"] },
    Kind { id: "Voffice.Sheet", words: "Spreadsheet", icon: "sheet.ico", ends: &["xlsx", "xlsm", "xltx", "xltm", "xlsb", "xls", "xlt", "ods", "ots", "fods", "sxc", "stc", "csv", "tsv", "slk", "dif"] },
    Kind { id: "Voffice.Slides", words: "Presentation", icon: "slides.ico", ends: &["pptx", "pptm", "potx", "potm", "ppsx", "ppsm", "ppt", "pps", "pot", "odp", "otp", "fodp", "sxi", "sti"] },
    Kind { id: "Voffice.Pdf", words: "PDF document", icon: "pdf.ico", ends: &["pdf"] },
    Kind { id: "Voffice.Picture", words: "Picture", icon: "picture.ico", ends: &["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff"] },
];

#[test]
fn the_kinds_are_those_of_the_core() {
    let ours: Vec<&str> = KINDS.iter().flat_map(|k| k.ends).copied().collect();
    assert_eq!(ours, documents_core::file::READABLE);
}
