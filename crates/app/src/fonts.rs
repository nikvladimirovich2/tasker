//! egui ships no CJK glyphs. We map a system CJK font (not embedded: the binary must stay small)
//! as the last fallback, so Chinese renders in every UI language. The file is memory-mapped, so
//! it does not count against private RAM.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui;

fn candidates() -> Vec<(PathBuf, u32)> {
    let mut v = Vec::new();
    #[cfg(windows)]
    {
        let fonts = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("Fonts");
        for f in ["msyh.ttc", "msyh.ttf", "Deng.ttf", "simsun.ttc", "simhei.ttf"] {
            v.push((fonts.join(f), 0));
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = std::process::Command::new("fc-match").args(["-f", "%{file}\n%{index}", "Noto Sans CJK SC:lang=zh-cn"]).output() {
            let s = String::from_utf8_lossy(&out.stdout);
            let mut lines = s.lines();
            if let Some(file) = lines.next() {
                let idx = lines.next().and_then(|i| i.trim().parse().ok()).unwrap_or(0);
                if file.to_lowercase().contains("cjk") || file.to_lowercase().contains("wqy") || file.to_lowercase().contains("droid") {
                    v.push((PathBuf::from(file), idx));
                }
            }
        }
        for f in [
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/google-noto-sans-cjk-fonts/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
            "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
        ] {
            v.push((PathBuf::from(f), 2)); // index 2 = SC in Noto Sans CJK .ttc
        }
    }
    v
}

struct Mapped(memmap2::Mmap);
impl AsRef<[u8]> for Mapped {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

fn map(path: &Path) -> Option<Mapped> {
    let f = std::fs::File::open(path).ok()?;
    // SAFETY: system font files are not modified while we run; worst case is garbled glyphs.
    unsafe { memmap2::Mmap::map(&f).ok().map(Mapped) }
}

/// Returns the font file used, if any.
pub fn install_cjk_fallback(ctx: &egui::Context) -> Option<PathBuf> {
    for (path, index) in candidates() {
        if !path.exists() {
            continue;
        }
        let Some(m) = map(&path) else { continue };
        // .ttf files have one face; a wrong index for a .ttc would fail later, so be careful
        let is_collection = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ttc"));
        let index = if is_collection { index } else { 0 };
        let data = egui::FontData::from_blob(Arc::new(m), index);
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("cjk".to_owned(), Arc::new(data));
        for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts.families.entry(fam).or_default().push("cjk".to_owned());
        }
        ctx.set_fonts(fonts);
        tracing::info!("CJK fallback font: {} (face {index})", path.display());
        return Some(path);
    }
    tracing::warn!("no CJK font found; Chinese text will show as boxes");
    None
}
