//! Compact Unicode QR rendering for the terminal.

use colored::Colorize;
use qrcode::render::unicode::Dense1x2;
use qrcode::QrCode;

use crate::error::Result;

/// Render `data` as a QR code string using half-block Unicode glyphs.
pub fn render_unicode(data: &str) -> Result<String> {
    let code = QrCode::new(data.as_bytes())?;
    let image = code
        .render::<Dense1x2>()
        .quiet_zone(false)
        .dark_color(Dense1x2::Light)
        .light_color(Dense1x2::Dark)
        .build();
    Ok(image)
}

/// Print a framed QR code for `url` to stdout.
pub fn render_url(url: &str) -> Result<()> {
    println!();
    println!("  {}", "Scan to download:".bold());
    for line in render_unicode(url)?.lines() {
        println!("  {}", line.bright_white());
    }
    println!();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_non_empty_qr() {
        let rendered = render_unicode("http://192.168.1.10:8080/abc123").expect("qr should render");
        assert!(rendered.lines().count() > 4);
    }
}
