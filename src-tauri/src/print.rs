// Seek's own print window (Windows; ui/print.js): the engine makes a PDF of the
// page with your choices, Windows turns its pages into pictures to look at, and
// "Print" hands the same choices to the printer. The PDF is only kept in memory
// while the window is open.

use std::sync::{mpsc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Manager, Runtime, Webview};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, PrintCompletedHandler, PrintToPdfStreamCompletedHandler};
use windows::core::{Interface, HSTRING, PWSTR};
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream};

type Res<T> = Result<T, String>;

#[derive(Debug, Clone, serde::Deserialize)]
pub struct Options {
    /// "" makes a PDF.
    printer: String,
    copies: i32,
    pages: String,
    wide: bool,
    color: bool,
    paper: String,
    margins: String,
    scale: f64,
    sides: String,
    backgrounds: bool,
    header: bool,
}

struct Job {
    pdf: Vec<u8>,
    pages: PdfDocument,
}
static JOB: Mutex<Option<Job>> = Mutex::new(None);

fn page<R: Runtime>(app: &AppHandle<R>, id: u64) -> Res<Webview<R>> {
    app.get_webview(&crate::tab::label(id)).ok_or_else(|| "This page is asleep".into())
}

/// Width and height in inches.
fn paper(name: &str) -> (f64, f64) {
    match name {
        "a3" => (11.69, 16.54),
        "a5" => (5.83, 8.27),
        "letter" => (8.5, 11.0),
        "legal" => (8.5, 14.0),
        _ => (8.27, 11.69),
    }
}

/// The paper people use where Windows says you are.
fn usual_paper() -> &'static str {
    use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_IPAPERSIZE};
    let mut b = [0u16; 8];
    let n = unsafe { GetLocaleInfoEx(windows::core::PCWSTR::null(), LOCALE_IPAPERSIZE, Some(&mut b)) };
    match String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]).as_str() {
        "1" => "letter",
        "5" => "legal",
        _ => "a4",
    }
}

/// "1-3, 5" as the engine takes it. None: not a list of pages.
fn ranges(text: &str) -> Option<String> {
    let mut out = vec![];
    for part in text.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()) {
        let mut ends = part.splitn(2, '-').map(|n| n.trim().parse::<u32>().ok().filter(|n| *n > 0 && *n < 100_000));
        let from = ends.next()??;
        out.push(match ends.next() {
            Some(to) => format!("{from}-{}", to.filter(|t| *t >= from)?),
            None => from.to_string(),
        });
    }
    Some(out.join(","))
}

fn printers() -> (Vec<String>, String) {
    use windows::Win32::Graphics::Printing::{EnumPrintersW, GetDefaultPrinterW, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL, PRINTER_INFO_4W};
    let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    let (mut need, mut n) = (0u32, 0u32);
    let mut names = vec![];
    unsafe {
        let _ = EnumPrintersW(flags, None, 4, None, &mut need, &mut n);
        // In u64s, so the list inside lies where it must.
        let mut buf = vec![0u64; need as usize / 8 + 1];
        let bytes = std::slice::from_raw_parts_mut(buf.as_mut_ptr().cast::<u8>(), buf.len() * 8);
        if need > 0 && EnumPrintersW(flags, None, 4, Some(bytes), &mut need, &mut n).is_ok() {
            for p in std::slice::from_raw_parts(buf.as_ptr().cast::<PRINTER_INFO_4W>(), n as usize) {
                names.extend(p.pPrinterName.to_string().ok().filter(|s| !s.is_empty()));
            }
        }
        let mut len = 0u32;
        let _ = GetDefaultPrinterW(None, &mut len);
        let mut name = vec![0u16; len as usize + 1];
        let usual = GetDefaultPrinterW(Some(PWSTR(name.as_mut_ptr())), &mut len).as_bool();
        let usual = if usual { String::from_utf16_lossy(&name[..(len.max(1) - 1) as usize]) } else { String::new() };
        // Seek saves PDFs itself, without a second box of Windows.
        names.retain(|n| n != "Microsoft Print to PDF" && n != "Microsoft XPS Document Writer" && n != "Fax");
        names.sort_by_key(|n| n.to_lowercase());
        (names, usual)
    }
}

/// None: the engine's own window opened instead (a PDF).
pub fn start<R: Runtime>(app: &AppHandle<R>, id: u64) -> Res<Option<serde_json::Value>> {
    let wv = page(app, id)?;
    let kind = crate::webview2::script_value(&wv, "document.contentType");
    if kind.as_ref().and_then(|v| v.as_str()) == Some("application/pdf") {
        engine(&wv, COREWEBVIEW2_PRINT_DIALOG_KIND_BROWSER);
        return Ok(None);
    }
    let (list, usual) = printers();
    Ok(Some(serde_json::json!({ "printers": list, "usual": usual, "paper": usual_paper() })))
}

fn engine<R: Runtime>(wv: &Webview<R>, kind: COREWEBVIEW2_PRINT_DIALOG_KIND) {
    let _ = wv.with_webview(move |pw| unsafe {
        if let Ok(c) = pw.controller().CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_16>()) {
            let _ = c.ShowPrintUI(kind);
        }
    });
}

/// Windows' own print window, for what Seek's doesn't have.
pub fn windows_box<R: Runtime>(app: &AppHandle<R>, id: u64) {
    if let Ok(wv) = page(app, id) {
        engine(&wv, COREWEBVIEW2_PRINT_DIALOG_KIND_SYSTEM);
    }
}

fn settings(env: &ICoreWebView2Environment, o: &Options, pages: &str) -> windows::core::Result<ICoreWebView2PrintSettings> {
    unsafe {
        let s = env.cast::<ICoreWebView2Environment6>()?.CreatePrintSettings()?;
        s.SetOrientation(if o.wide { COREWEBVIEW2_PRINT_ORIENTATION_LANDSCAPE } else { COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT })?;
        s.SetScaleFactor((o.scale / 100.0).clamp(0.1, 2.0))?;
        let (w, h) = paper(&o.paper);
        s.SetPageWidth(w)?;
        s.SetPageHeight(h)?;
        let m = match o.margins.as_str() {
            "none" => 0.0,
            "small" => 0.2,
            _ => 0.4,
        };
        s.SetMarginTop(m)?;
        s.SetMarginBottom(m)?;
        s.SetMarginLeft(m)?;
        s.SetMarginRight(m)?;
        s.SetShouldPrintBackgrounds(o.backgrounds)?;
        s.SetShouldPrintHeaderAndFooter(o.header)?;
        let s2 = s.cast::<ICoreWebView2PrintSettings2>()?;
        if !pages.is_empty() {
            s2.SetPageRanges(&HSTRING::from(pages))?;
        }
        Ok(s)
    }
}

/// Makes the PDF. How many pages it has.
pub fn preview<R: Runtime>(app: &AppHandle<R>, id: u64, o: Options) -> Res<u32> {
    let pages = ranges(&o.pages).ok_or("Pages look like this: 1-3, 5")?;
    let (tx, rx) = mpsc::channel::<Option<Vec<u8>>>();
    page(app, id)?
        .with_webview(move |pw| {
            let tx2 = tx.clone();
            let done = PrintToPdfStreamCompletedHandler::create(Box::new(move |r, stream| {
                let _ = tx2.send(r.ok().and(stream).map(|s| read_all(&s)));
                Ok(())
            }));
            let go = || unsafe {
                let s = settings(&pw.environment(), &o, &pages)?;
                pw.controller().CoreWebView2()?.cast::<ICoreWebView2_16>()?.PrintToPdfStream(&s, &done)
            };
            if go().is_err() {
                let _ = tx.send(None);
            }
        })
        .map_err(|e| e.to_string())?;
    let pdf = rx.recv_timeout(Duration::from_secs(60)).ok().flatten().filter(|p| p.starts_with(b"%PDF")).ok_or("This page can't be printed with these choices")?;
    let doc = open(&pdf).map_err(|e| e.message())?;
    let n = doc.PageCount().map_err(|e| e.message())?;
    *JOB.lock().unwrap() = Some(Job { pdf, pages: doc });
    Ok(n)
}

fn read_all(s: &windows::Win32::System::Com::IStream) -> Vec<u8> {
    let mut out = Vec::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let mut n = 0u32;
        let r = unsafe { s.Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut n)) };
        if r.is_err() || n == 0 {
            return out;
        }
        out.extend_from_slice(&buf[..n as usize]);
    }
}

fn open(pdf: &[u8]) -> windows::core::Result<PdfDocument> {
    let mem = InMemoryRandomAccessStream::new()?;
    let w = DataWriter::CreateDataWriter(&mem.GetOutputStreamAt(0)?)?;
    w.WriteBytes(pdf)?;
    w.StoreAsync()?.join()?;
    w.FlushAsync()?.join()?;
    PdfDocument::LoadFromStreamAsync(&mem)?.join()
}

/// Page `n` (from 1) as an address for an <img>.
pub fn picture(n: u32) -> Res<String> {
    let doc = JOB.lock().unwrap().as_ref().map(|j| j.pages.clone()).ok_or("Nothing to show")?;
    let draw = || -> windows::core::Result<Vec<u8>> {
        let page = doc.GetPage(n.max(1) - 1)?;
        let size = page.Size()?;
        let how = PdfPageRenderOptions::new()?;
        // Sharp enough for a card on a big screen, whichever way it lies.
        let k = 1100.0 / size.Width.max(size.Height).max(1.0);
        how.SetDestinationWidth((size.Width * k) as u32)?;
        how.SetDestinationHeight((size.Height * k) as u32)?;
        let mem = InMemoryRandomAccessStream::new()?;
        page.RenderWithOptionsToStreamAsync(&mem, &how)?.join()?;
        let len = mem.Size()? as u32;
        let r = DataReader::CreateDataReader(&mem.GetInputStreamAt(0)?)?;
        r.LoadAsync(len)?.join()?;
        let mut png = vec![0u8; len as usize];
        r.ReadBytes(&mut png)?;
        Ok(png)
    };
    draw().map(|png| format!("data:image/png;base64,{}", crate::music::base64(&png, false))).map_err(|e| e.message())
}

/// Sends the page to a printer; waits until the printer has it.
pub fn go<R: Runtime>(app: &AppHandle<R>, id: u64, o: Options) -> Res<()> {
    let pages = ranges(&o.pages).ok_or("Pages look like this: 1-3, 5")?;
    let (tx, rx) = mpsc::channel::<Option<COREWEBVIEW2_PRINT_STATUS>>();
    page(app, id)?
        .with_webview(move |pw| {
            let tx2 = tx.clone();
            let done = PrintCompletedHandler::create(Box::new(move |r, status| {
                let _ = tx2.send(r.ok().map(|_| status));
                Ok(())
            }));
            let go = || unsafe {
                let s = settings(&pw.environment(), &o, &pages)?;
                let s2 = s.cast::<ICoreWebView2PrintSettings2>()?;
                s2.SetPrinterName(&HSTRING::from(o.printer.as_str()))?;
                s2.SetCopies(o.copies.clamp(1, 999))?;
                s2.SetColorMode(if o.color { COREWEBVIEW2_PRINT_COLOR_MODE_COLOR } else { COREWEBVIEW2_PRINT_COLOR_MODE_GRAYSCALE })?;
                s2.SetDuplex(match o.sides.as_str() {
                    "long" => COREWEBVIEW2_PRINT_DUPLEX_TWO_SIDED_LONG_EDGE,
                    "short" => COREWEBVIEW2_PRINT_DUPLEX_TWO_SIDED_SHORT_EDGE,
                    _ => COREWEBVIEW2_PRINT_DUPLEX_ONE_SIDED,
                })?;
                // The usual paper: what the printer has in it.
                if o.paper != usual_paper() {
                    s2.SetMediaSize(COREWEBVIEW2_PRINT_MEDIA_SIZE_CUSTOM)?;
                }
                pw.controller().CoreWebView2()?.cast::<ICoreWebView2_16>()?.Print(&s, &done)
            };
            if go().is_err() {
                let _ = tx.send(None);
            }
        })
        .map_err(|e| e.to_string())?;
    match rx.recv_timeout(Duration::from_secs(300)) {
        Ok(Some(COREWEBVIEW2_PRINT_STATUS_SUCCEEDED)) => Ok(()),
        Ok(Some(COREWEBVIEW2_PRINT_STATUS_PRINTER_UNAVAILABLE)) => Err("The printer can't be reached. Is it on?".into()),
        _ => Err("The page couldn't be printed".into()),
    }
}

/// Saves the PDF where you say. Its name, or None if you closed Windows' box.
pub fn save<R: Runtime>(app: &AppHandle<R>, title: &str) -> Res<Option<String>> {
    let clean: String = title.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { ' ' } else { c }).take(80).collect();
    let clean = clean.trim().trim_end_matches('.');
    let name = format!("{}.pdf", if clean.is_empty() { "Page" } else { clean });
    let folder = crate::os::home().map(|h| h.join("Downloads")).unwrap_or_default();
    let (tx, rx) = mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(crate::webview2::save_dialog(&folder.join(name).to_string_lossy()));
    })
    .map_err(|e| e.to_string())?;
    let Some(mut path) = rx.recv().ok().flatten() else { return Ok(None) };
    if !path.to_ascii_lowercase().ends_with(".pdf") {
        path.push_str(".pdf");
    }
    let pdf = JOB.lock().unwrap().as_ref().map(|j| j.pdf.clone()).ok_or("Nothing to save")?;
    std::fs::write(&path, pdf).map_err(|e| format!("Couldn't save it: {e}"))?;
    Ok(std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()))
}

pub fn end() {
    JOB.lock().unwrap().take();
}

#[cfg(test)]
mod tests {
    #[test]
    fn page_lists() {
        assert_eq!(super::ranges("").as_deref(), Some(""));
        assert_eq!(super::ranges(" 1 - 3, 5;7 ").as_deref(), Some("1-3,5,7"));
        for bad in ["x", "3-1", "0", "1-", "-2", "1-2-3"] {
            assert_eq!(super::ranges(bad), None, "{bad}");
        }
    }
}
