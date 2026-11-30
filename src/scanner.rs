//! Lo scanner: su Windows la finestra di scansione di Windows (WIA), su Linux SANE (`scanimage`).
//! Ogni pagina torna come JPEG (a colori o in grigi), pronta da mettere in un PDF.

use image::DynamicImage;

/// Una pagina scansionata: JPEG e misure in pixel.
pub struct Scanned {
    pub jpeg: Vec<u8>,
    pub w: u32,
    pub h: u32,
    pub dpi: u32,
}

/// Come si scansiona: risoluzione e colore. Su Windows la finestra di Windows lascia cambiare tutto.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub dpi: u32,
    pub color: bool,
    /// Tutti i fogli del caricatore (se lo scanner ne ha uno), non solo il primo.
    pub feeder: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { dpi: 300, color: true, feeder: false }
    }
}

/// Scansiona: una pagina (o tutte quelle del caricatore). Vuoto se chi scansiona annulla.
pub fn acquire(opts: Options) -> Result<Vec<Scanned>, String> {
    let raw = acquire_raw(opts)?;
    raw.into_iter().map(|img| to_jpeg(img, opts)).collect()
}

/// Una scansione in JPEG: q85, in grigi se l'immagine non ha colore o se lo si è chiesto.
fn to_jpeg(img: DynamicImage, opts: Options) -> Result<Scanned, String> {
    let gray = !opts.color || is_gray(&img);
    let (w, h) = (img.width(), img.height());
    let mut jpeg = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 85);
    if gray {
        enc.encode_image(&img.to_luma8()).map_err(|e| format!("JPEG: {e}"))?;
    } else {
        enc.encode_image(&img.to_rgb8()).map_err(|e| format!("JPEG: {e}"))?;
    }
    Ok(Scanned { jpeg, w, h, dpi: opts.dpi })
}

/// Vero se l'immagine è grigia (scansione di un foglio in bianco e nero salvata a colori).
fn is_gray(img: &DynamicImage) -> bool {
    let rgb = img.thumbnail(400, 400).to_rgb8();
    let tinted = rgb.pixels().filter(|p| {
        let [r, g, b] = p.0;
        r.max(g).max(b) - r.min(g).min(b) > 24
    });
    tinted.count() * 200 < (rgb.width() * rgb.height()) as usize
}

#[cfg(windows)]
fn acquire_raw(opts: Options) -> Result<Vec<DynamicImage>, String> {
    // COM vuole il suo thread: la finestra di Windows ha il suo giro di messaggi.
    std::thread::spawn(move || wia::acquire(opts)).join().map_err(|_| "lo scanner si è fermato".to_string())?
}

#[cfg(target_os = "linux")]
fn acquire_raw(opts: Options) -> Result<Vec<DynamicImage>, String> {
    sane::acquire(opts)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn acquire_raw(_opts: Options) -> Result<Vec<DynamicImage>, String> {
    Err("Su questo sistema lo scanner non si può usare da Cedro.".into())
}

#[cfg(target_os = "linux")]
mod sane {
    use super::Options;
    use image::DynamicImage;
    use std::process::{Command, Stdio};

    /// Gli scanner che vede SANE: (nome per `-d`, descrizione).
    pub fn devices() -> Result<Vec<(String, String)>, String> {
        let out = Command::new("scanimage")
            .arg("-f")
            .arg("%d\t%v %m%n")
            .stdin(Stdio::null())
            .output()
            .map_err(|_| "Per lo scanner serve SANE: installa il pacchetto «sane» (o «sane-utils») e riprova.".to_string())?;
        Ok(parse_devices(&String::from_utf8_lossy(&out.stdout)))
    }

    pub(super) fn parse_devices(text: &str) -> Vec<(String, String)> {
        text.lines()
            .filter_map(|l| {
                let (dev, name) = l.split_once('\t')?;
                let dev = dev.trim();
                (!dev.is_empty()).then(|| (dev.to_string(), name.trim().to_string()))
            })
            .collect()
    }

    pub fn acquire(opts: Options) -> Result<Vec<DynamicImage>, String> {
        let list = devices()?;
        let Some((dev, _)) = list.first() else {
            return Err("Nessuno scanner trovato: controlla che sia acceso e collegato.".into());
        };
        let mode = if opts.color { "Color" } else { "Gray" };
        let res = opts.dpi.to_string();
        if opts.feeder {
            let dir = std::env::temp_dir().join(format!("cedro-scan-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let pattern = dir.join("p%03d.png");
            let out = Command::new("scanimage")
                .args(["-d", dev, "--format=png", "--resolution", &res, "--mode", mode, "--source", "ADF"])
                .arg(format!("--batch={}", pattern.display()))
                .stdin(Stdio::null())
                .output()
                .map_err(|e| e.to_string())?;
            let mut files: Vec<_> = std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).collect();
            files.sort();
            let pages: Vec<DynamicImage> = files.iter().filter_map(|p| image::open(p).ok()).collect();
            let _ = std::fs::remove_dir_all(&dir);
            if pages.is_empty() {
                return Err(say(&out.stderr));
            }
            return Ok(pages);
        }
        let out = Command::new("scanimage")
            .args(["-d", dev, "--format=png", "--resolution", &res, "--mode", mode])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() || out.stdout.is_empty() {
            return Err(say(&out.stderr));
        }
        let img = image::load_from_memory(&out.stdout).map_err(|e| format!("scansione non leggibile: {e}"))?;
        Ok(vec![img])
    }

    fn say(stderr: &[u8]) -> String {
        let t = String::from_utf8_lossy(stderr);
        let last = t.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("nessuna risposta").trim();
        format!("Lo scanner non ha scansionato: {last}")
    }
}

#[cfg(windows)]
mod wia {
    use super::Options;
    use image::DynamicImage;
    use windows::core::{w, BSTR, GUID, PCWSTR};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::System::Com::{
        CLSIDFromProgID, CoCreateInstance, CoInitializeEx, CoUninitialize, IDispatch, CLSCTX_LOCAL_SERVER, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, DISPATCH_METHOD,
        DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS, EXCEPINFO,
    };

    /// Il formato PNG di WIA (wiaFormatPNG).
    const PNG: &str = "{B96B3CAF-0728-11D3-9D7B-0000F81EF32E}";
    const SCANNER: i32 = 1;
    const MAX_QUALITY: i32 = 131072;
    const COLOR_INTENT: i32 = 1;
    const GRAY_INTENT: i32 = 2;

    /// Chiama un metodo (o legge una proprietà) di un oggetto COM con IDispatch.
    unsafe fn call(obj: &IDispatch, name: PCWSTR, args: &[VARIANT], flags: windows::Win32::System::Com::DISPATCH_FLAGS) -> Result<VARIANT, String> {
        let mut id = 0i32;
        obj.GetIDsOfNames(&GUID::zeroed(), &name, 1, 0x0400, &mut id).map_err(|e| format!("WIA: {e}"))?;
        // IDispatch vuole gli argomenti al contrario.
        let mut rev: Vec<VARIANT> = args.iter().rev().cloned().collect();
        let params = DISPPARAMS { rgvarg: if rev.is_empty() { std::ptr::null_mut() } else { rev.as_mut_ptr() }, rgdispidNamedArgs: std::ptr::null_mut(), cArgs: rev.len() as u32, cNamedArgs: 0 };
        let mut out = VARIANT::default();
        let mut ex = EXCEPINFO::default();
        if let Err(e) = obj.Invoke(id, &GUID::zeroed(), 0x0400, flags, &params, Some(&mut out), Some(&mut ex), None) {
            // Gli errori di WIA arrivano dentro l'eccezione (DISP_E_EXCEPTION): il codice vero è lì.
            let code = if ex.scode != 0 { ex.scode } else { e.code().0 };
            let text = ex.bstrDescription.to_string();
            let text = if text.trim().is_empty() { e.message() } else { text };
            let _ = std::mem::ManuallyDrop::into_inner(ex.bstrSource);
            let _ = std::mem::ManuallyDrop::into_inner(ex.bstrDescription);
            let _ = std::mem::ManuallyDrop::into_inner(ex.bstrHelpFile);
            return Err(format!("WIA: {} ({:#010x})", text.trim(), code as u32));
        }
        Ok(out)
    }

    fn dispatch(v: &VARIANT) -> Option<IDispatch> {
        IDispatch::try_from(v).ok()
    }

    pub fn acquire(opts: Options) -> Result<Vec<DynamicImage>, String> {
        unsafe {
            let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let out = run(opts);
            if init.is_ok() {
                CoUninitialize();
            }
            out
        }
    }

    unsafe fn run(opts: Options) -> Result<Vec<DynamicImage>, String> {
        let clsid = CLSIDFromProgID(w!("WIA.CommonDialog")).map_err(|_| "Windows non ha il servizio di scansione (WIA).".to_string())?;
        let dlg: IDispatch = CoCreateInstance(&clsid, None, CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER).map_err(|e| format!("WIA: {} ({:#010x})", e.message(), e.code().0))?;
        let intent = if opts.color { COLOR_INTENT } else { GRAY_INTENT };
        if opts.feeder {
            return feeder(&dlg, opts, intent);
        }
        // ShowAcquireImage(DeviceType, Intent, Bias, FormatID, AlwaysSelectDevice, UseCommonUI, CancelError)
        let args = [VARIANT::from(SCANNER), VARIANT::from(intent), VARIANT::from(MAX_QUALITY), VARIANT::from(BSTR::from(PNG)), VARIANT::from(false), VARIANT::from(true), VARIANT::from(false)];
        let got = call(&dlg, w!("ShowAcquireImage"), &args, DISPATCH_METHOD).map_err(|e| {
            // 0x80210015: nessuno scanner; 0x80020009 senza altro dettaglio: lo stesso, visto su Windows 11.
            if e.contains("0x80210015") || e.contains("0x80020009") {
                "Nessuno scanner trovato: controlla che sia acceso e collegato.".to_string()
            } else {
                e
            }
        })?;
        // Annullato: niente immagine.
        let Some(file) = dispatch(&got) else { return Ok(Vec::new()) };
        Ok(vec![image_of(&file)?])
    }

    /// L'immagine dentro un ImageFile di WIA.
    unsafe fn image_of(file: &IDispatch) -> Result<DynamicImage, String> {
        let data = call(file, w!("FileData"), &[], DISPATCH_PROPERTYGET)?;
        let Some(vector) = dispatch(&data) else { return Err("WIA: scansione vuota".into()) };
        let bytes = call(&vector, w!("BinaryData"), &[], DISPATCH_PROPERTYGET)?;
        let raw = safearray_bytes(&bytes).ok_or("WIA: scansione non leggibile")?;
        image::load_from_memory(&raw).map_err(|e| format!("scansione non leggibile: {e}"))
    }

    /// Scrive una proprietà WIA (per numero) se il dispositivo la ha.
    unsafe fn set_prop(owner: &IDispatch, id: i32, value: i32) {
        let Ok(props) = call(owner, w!("Properties"), &[], DISPATCH_PROPERTYGET) else { return };
        let Some(props) = dispatch(&props) else { return };
        let Ok(prop) = call(&props, w!("Item"), &[VARIANT::from(BSTR::from(id.to_string()))], DISPATCH_METHOD | DISPATCH_PROPERTYGET) else { return };
        let Some(prop) = dispatch(&prop) else { return };
        let mut vid = 0i32;
        let name = w!("Value");
        if prop.GetIDsOfNames(&GUID::zeroed(), &name, 1, 0x0400, &mut vid).is_err() {
            return;
        }
        let mut arg = [VARIANT::from(value)];
        let mut named = -3i32; // DISPID_PROPERTYPUT
        let params = DISPPARAMS { rgvarg: arg.as_mut_ptr(), rgdispidNamedArgs: &mut named, cArgs: 1, cNamedArgs: 1 };
        let _ = prop.Invoke(vid, &GUID::zeroed(), 0x0400, DISPATCH_PROPERTYPUT, &params, None, None, None);
    }

    /// Tutti i fogli del caricatore: si sceglie lo scanner, poi si prende un foglio dopo l'altro finché ce ne sono.
    unsafe fn feeder(dlg: &IDispatch, opts: Options, intent: i32) -> Result<Vec<DynamicImage>, String> {
        let dev = call(dlg, w!("ShowSelectDevice"), &[VARIANT::from(SCANNER), VARIANT::from(false), VARIANT::from(false)], DISPATCH_METHOD)?;
        let Some(dev) = dispatch(&dev) else { return Ok(Vec::new()) };
        // 3088 = Document Handling Select: 1 = caricatore.
        set_prop(&dev, 3088, 1);
        let items = call(&dev, w!("Items"), &[], DISPATCH_PROPERTYGET)?;
        let items = dispatch(&items).ok_or("WIA: lo scanner non ha fogli")?;
        let item = call(&items, w!("Item"), &[VARIANT::from(1i32)], DISPATCH_METHOD | DISPATCH_PROPERTYGET)?;
        let item = dispatch(&item).ok_or("WIA: lo scanner non ha fogli")?;
        // 6146 intento (colore/grigi), 6147-6148 risoluzione.
        set_prop(&item, 6146, intent);
        set_prop(&item, 6147, opts.dpi as i32);
        set_prop(&item, 6148, opts.dpi as i32);
        let mut out = Vec::new();
        for _ in 0..500 {
            match call(&item, w!("Transfer"), &[VARIANT::from(BSTR::from(PNG))], DISPATCH_METHOD) {
                Ok(v) => match dispatch(&v) {
                    Some(file) => out.push(image_of(&file)?),
                    None => break,
                },
                // Caricatore vuoto (0x80210003) dopo almeno un foglio: finito.
                Err(_) if !out.is_empty() => break,
                Err(e) if e.contains("80210003") => return Err("Il caricatore è vuoto: metti i fogli e riprova.".into()),
                Err(e) => return Err(e),
            }
        }
        Ok(out)
    }

    /// I byte di un VARIANT che contiene un SAFEARRAY di byte (VT_ARRAY | VT_UI1).
    unsafe fn safearray_bytes(v: &VARIANT) -> Option<Vec<u8>> {
        use windows::Win32::System::Ole::{SafeArrayAccessData, SafeArrayGetUBound, SafeArrayGetLBound, SafeArrayUnaccessData};
        use windows::Win32::System::Variant::{VT_ARRAY, VT_UI1};
        let vt = v.Anonymous.Anonymous.vt;
        if vt.0 != (VT_ARRAY.0 | VT_UI1.0) {
            return None;
        }
        let arr = v.Anonymous.Anonymous.Anonymous.parray as *const windows::Win32::System::Com::SAFEARRAY;
        if arr.is_null() {
            return None;
        }
        let lo = SafeArrayGetLBound(arr, 1).ok()?;
        let hi = SafeArrayGetUBound(arr, 1).ok()?;
        let n = (hi - lo + 1).max(0) as usize;
        let mut p: *mut core::ffi::c_void = std::ptr::null_mut();
        SafeArrayAccessData(arr, &mut p).ok()?;
        let out = std::slice::from_raw_parts(p as *const u8, n).to_vec();
        let _ = SafeArrayUnaccessData(arr);
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "linux")]
    #[test]
    fn sane_devices_are_read_from_scanimage() {
        let list = super::sane::parse_devices("epson2:libusb:001:004\tEpson Perfection V39 flatbed scanner\n\npixma:04A91234\tCanon MG3600 multi-function peripheral\n");
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].0, "epson2:libusb:001:004");
        assert!(list[1].1.starts_with("Canon"));
    }

    /// Con SANE e il suo scanner di prova («test», da abilitare in /etc/sane.d/dll.conf) scansiona davvero.
    #[cfg(target_os = "linux")]
    #[test]
    fn sane_test_scanner_gives_a_page() {
        let Ok(list) = super::sane::devices() else { return };
        if !list.first().is_some_and(|d| d.0.starts_with("test")) {
            return;
        }
        let pages = super::acquire(super::Options { dpi: 75, color: false, feeder: false }).unwrap();
        assert_eq!(pages.len(), 1);
        assert!(pages[0].w > 100 && pages[0].h > 100, "{}x{}", pages[0].w, pages[0].h);
        assert!(image::load_from_memory(&pages[0].jpeg).is_ok());
    }

    #[test]
    fn a_gray_page_becomes_a_gray_jpeg() {
        let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(200, 300, |x, _| if x % 20 < 2 { image::Rgb([0, 0, 0]) } else { image::Rgb([250, 250, 250]) }));
        let s = super::to_jpeg(img, super::Options::default()).unwrap();
        assert_eq!((s.w, s.h), (200, 300));
        let back = image::load_from_memory(&s.jpeg).unwrap();
        assert!(matches!(back, image::DynamicImage::ImageLuma8(_)));
    }
}
