//! Diagram on AI drafts (S20, ADR-26, `docs/TRD.md` 6.16), stage 4: the SVG
//! a model wrote becomes a bitmap here, on the server. The bitmap then goes
//! through the ordinary question-image pipeline (`image_processor`), so what
//! a teacher reviews and a student sees is a plain WebP; the SVG is never
//! stored and never reaches a browser.
//!
//! The SVG is untrusted. Three things keep the renderer closed:
//! - it is checked again with the domain allowlist before it is parsed;
//! - nothing outside the document is ever loaded: `<image>` references
//!   resolve to nothing, and the crate is built without system fonts,
//!   memory-mapped fonts, and raster-image decoders;
//! - text is drawn with the one font compiled into the binary, so the result
//!   is the same on every server (the runtime image ships no fonts).

use boemi_domain::ai::figure::{FIGURE_RASTER_PX, check_svg};
use image::{DynamicImage, RgbaImage};
use resvg::{
    tiny_skia::{Color, Pixmap, Transform},
    usvg::{
        Font, FontData, FontKey, FontResolver, ImageHrefResolver, Options, Resolvers, Tree,
        roxmltree,
    },
};

use crate::image_processor::ImageProcessError;

/// DejaVu Sans 2.37 (Bitstream Vera licence, see `assets/fonts/`): covers
/// Latin text and the mathematical symbols a diagram label needs.
const FONT: &[u8] = include_bytes!("../assets/fonts/DejaVuSans.ttf");
const FONT_FAMILY: &str = "DejaVu Sans";
const FONT_KEY: FontKey = FontKey(0);

/// Every `font-family` a diagram asks for resolves to the bundled font.
struct BundledFont;

impl FontResolver for BundledFont {
    fn select_font(&self, _font: &Font) -> Option<FontKey> {
        Some(FONT_KEY)
    }

    fn select_fallback(&self, _c: char, _font: &Font, _used: &[FontKey]) -> Option<FontKey> {
        // One font only: a character it lacks stays missing.
        None
    }

    fn load(&self, key: FontKey) -> Option<FontData> {
        (key == FONT_KEY).then(|| FontData::new(FONT, 0))
    }
}

/// Renders a diagram on a white background, longest side
/// [`FIGURE_RASTER_PX`]. Fails on anything the allowlist refuses, on SVG the
/// renderer cannot read, and on a picture that comes out blank.
pub fn rasterize(svg: &str) -> Result<DynamicImage, ImageProcessError> {
    check_svg(svg).map_err(|_| ImageProcessError::Render)?;
    let image = render(svg)?;
    if is_blank(&image) {
        return Err(ImageProcessError::Render);
    }
    Ok(DynamicImage::ImageRgba8(image))
}

/// The renderer itself, without the allowlist: nothing here may read a file
/// or a URL even when the document asks for one.
fn render(svg: &str) -> Result<RgbaImage, ImageProcessError> {
    // Parsed here rather than by `Tree::from_str`, which would accept a DTD.
    let document = roxmltree::Document::parse(svg).map_err(|_| ImageProcessError::Render)?;
    let options = Options {
        resources_dir: None,
        font_family: FONT_FAMILY.to_owned(),
        ..Options::default()
    };
    let resolvers = Resolvers {
        image_href: ImageHrefResolver {
            resolve_data: Box::new(|_, _, _, _| None),
            resolve_string: Box::new(|_, _, _| None),
        },
        font: &BundledFont,
    };
    let tree = Tree::from_xmltree(&document, &options, &resolvers)
        .map_err(|_| ImageProcessError::Render)?;
    let size = tree.size();
    let longest = size.width().max(size.height());
    if !longest.is_finite() || longest <= 0.0 {
        return Err(ImageProcessError::Render);
    }
    let scale = FIGURE_RASTER_PX as f32 / longest;
    let side = |length: f32| ((length * scale).round() as u32).clamp(1, FIGURE_RASTER_PX);
    let (width, height) = (side(size.width()), side(size.height()));
    let mut pixmap = Pixmap::new(width, height).ok_or(ImageProcessError::Render)?;
    pixmap.fill(Color::WHITE);
    resvg::render(
        &tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    // The background is opaque, so premultiplied and plain RGBA are the same.
    RgbaImage::from_raw(width, height, pixmap.take()).ok_or(ImageProcessError::Render)
}

/// `true` when nothing was drawn: every pixel is still the white background.
fn is_blank(image: &RgbaImage) -> bool {
    image.pixels().all(|pixel| pixel.0 == [255, 255, 255, 255])
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRIANGLE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 300">
  <g stroke="#111" stroke-width="3" fill="none">
    <polygon points="60,240 340,240 60,60"/>
    <line x1="60" y1="240" x2="340" y2="60" stroke-dasharray="6 4"/>
  </g>
  <text x="200" y="275" font-family="Arial, sans-serif" font-size="20" text-anchor="middle">8 cm</text>
</svg>"##;

    fn label(text: &str) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><text x="10" y="70" font-size="60">{text}</text></svg>"#
        )
    }

    fn ink(image: &RgbaImage) -> usize {
        image
            .pixels()
            .filter(|pixel| pixel.0 != [255, 255, 255, 255])
            .count()
    }

    #[test]
    fn a_diagram_becomes_an_opaque_bitmap_of_the_expected_size() {
        let image = rasterize(TRIANGLE).expect("renders").into_rgba8();
        assert_eq!((image.width(), image.height()), (1200, 900));
        assert!(image.pixels().all(|pixel| pixel.0[3] == 255));
        assert!(ink(&image) > 5_000, "lines and text are drawn");
        // The corner is background.
        assert_eq!(image.get_pixel(5, 5).0, [255, 255, 255, 255]);
    }

    #[test]
    fn a_tall_diagram_keeps_its_ratio() {
        let tall = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 400"><rect x="10" y="10" width="80" height="380"/></svg>"#;
        let image = rasterize(tall).expect("renders");
        assert_eq!((image.width(), image.height()), (300, 1200));
    }

    #[test]
    fn text_is_drawn_with_the_bundled_font_whatever_family_is_asked() {
        let serif = label("Sudut").replace("<text ", "<text font-family=\"Times New Roman\" ");
        let fantasy = label("Sudut").replace("<text ", "<text font-family=\"Tidak Ada Font Ini\" ");
        let plain = render(&label("Sudut")).expect("renders");
        assert!(ink(&plain) > 1_000);
        assert_eq!(render(&serif).expect("renders"), plain);
        assert_eq!(render(&fantasy).expect("renders"), plain);
    }

    #[test]
    fn math_symbols_are_real_glyphs_not_empty_boxes() {
        // A private-use character the font cannot have: what "missing" looks
        // like with this renderer.
        let missing = render(&label("\u{E000}")).expect("renders");
        for symbol in ["²", "√", "°", "π", "≤", "≥", "×", "÷", "∠", "△", "α", "θ"]
        {
            let image = render(&label(symbol)).expect("renders");
            assert!(ink(&image) > 50, "{symbol} draws something");
            assert_ne!(image, missing, "{symbol} is not the missing glyph");
        }
        // And they are different glyphs, not one placeholder for all.
        assert_ne!(
            render(&label("π")).expect("renders"),
            render(&label("√")).expect("renders")
        );
    }

    #[test]
    fn a_refused_figure_is_never_rendered() {
        for svg in [
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><script>alert(1)</script><rect width="5" height="5"/></svg>"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="5" height="5" onclick="x()"/></svg>"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><image href="file:///etc/passwd" width="5" height="5"/></svg>"#,
            r#"<!DOCTYPE svg [<!ENTITY x SYSTEM "file:///etc/passwd">]><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><text>&x;</text></svg>"#,
            "bukan svg",
        ] {
            assert!(
                matches!(rasterize(svg), Err(ImageProcessError::Render)),
                "{svg}"
            );
        }
    }

    #[test]
    fn a_blank_picture_is_refused() {
        // White on white, and a shape far outside the view box.
        for inner in [
            r#"<rect width="50" height="50" fill="white" stroke="none"/>"#,
            r#"<rect x="5000" y="5000" width="50" height="50"/>"#,
        ] {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">{inner}</svg>"#
            );
            assert!(matches!(rasterize(&svg), Err(ImageProcessError::Render)));
        }
    }

    #[test]
    fn the_renderer_never_loads_a_file_even_without_the_allowlist() {
        // A real picture on disk that an `<image>` points at. The allowlist
        // would refuse this document; here the renderer is asked directly.
        let dir = std::env::temp_dir().join(format!("boemi-figure-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("hitam.png");
        image::RgbaImage::from_pixel(64, 64, image::Rgba([0, 0, 0, 255]))
            .save(&path)
            .expect("png on disk");
        for href in [
            path.display().to_string(),
            format!("file://{}", path.display()),
        ] {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 64 64"><image href="{href}" xlink:href="{href}" width="64" height="64"/></svg>"#
            );
            let image = render(&svg).expect("renders");
            assert!(is_blank(&image), "{href} was not loaded");
        }
        // The same for a picture embedded as a data URL.
        let data = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><image href="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==" width="8" height="8"/></svg>"#;
        assert!(is_blank(&render(data).expect("renders")));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_dtd_is_refused_by_the_renderer_too() {
        let svg = r#"<!DOCTYPE svg [<!ENTITY x "teks">]><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><text>&x;</text></svg>"#;
        assert!(matches!(render(svg), Err(ImageProcessError::Render)));
    }
}
