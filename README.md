# Voffice for Windows

Voffice opens, changes and saves documents, sheets, slides and PDF files on Windows 11 and Windows 10. It works offline.

The screens are WinUI 3. The files, the editing and the calculations are in [voffice-core](https://github.com/vishesh0x/voffice-core), which the apps for Android and Linux use too.

**This is the first version, and it is not released yet.** GitHub's Windows computers build and test it after each change.

## What it does

- **Documents:** Word, OpenDocument, RTF, Markdown, HTML, EPUB and old `.doc` files. Styles, tables, pictures, equations, comments, recorded changes, footnotes, headers, mail merge and a spell check.
- **Sheets:** Excel, OpenDocument, CSV and old `.xls` files. Formulas, charts, filters, summaries, rules for colours, checks for input, and printing.
- **Slides:** PowerPoint, OpenDocument and old `.ppt` files. Shapes, pictures, charts, movement, and a show with a second window for the speaker.
- **PDF:** read, mark, draw, sign, fill forms, change pages, and take words away for good.
- **Pictures and paper:** pictures become pages, with a crop and better colours.

## Build it

You need Windows 10 or 11, the .NET 10 SDK, Rust from [rustup](https://rustup.rs), and the C++ build tools of Visual Studio.

```powershell
git clone --recurse-submodules https://github.com/vishesh0x/voffice-windows
cd voffice-windows
tools\build.ps1              # dist\Voffice-x64
dist\Voffice-x64\Voffice.exe
tools\pack.ps1               # the setup program and the portable zip
```

`-Arch arm64` builds for ARM64. `-Profile ci` builds faster, for tests.

The tests of the logic and the screens also run on Linux:

```sh
cargo test --workspace
```

## Parts

| Folder | What it has |
| --- | --- |
| `core` | voffice-core, as a git submodule |
| `crates/app` | the screens, the same code as in [voffice-linux](https://github.com/vishesh0x/voffice-linux) |
| `crates/gtk`, `crates/adw` | our own code with the names that the screens use. It keeps a tree of controls and sends each change to WinUI 3 |
| `crates/cairo`, `crates/pango`, `crates/pangocairo` | our own code that lays out text and records what a page shows |
| `crates/draw` | draws documents, sheets, slides and PDF pages |
| `crates/gpu` | shows the recorded pages with Direct2D |
| `crates/files` | opens and saves files safely |
| `crates/bridge` | the library that the program calls, and printing |
| `crates/setup` | the setup program |
| `app` | the WinUI 3 program in C# |
| `tools` | scripts for the build, the packages and the checks |

`tools/sync.sh` brings new screens from voffice-linux here. Logic that has no code for one system goes into voffice-core, not here.

## Where things are

- Settings, recent files and unsaved work: `%LOCALAPPDATA%\Voffice`. The portable version keeps them in its own folder `data`.
- When something goes wrong: `%LOCALAPPDATA%\Voffice\state\faults.txt`. The file never leaves your computer.
- With `VOFFICE_TRACE=1`, `trace.txt` in the same folder says what happens step by step.

## Licence

Apache License 2.0. The licences of the fonts and the libraries are in `docs/licenses` and in the folder `licenses` of each build.
