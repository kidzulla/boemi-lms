//! Diagram on AI drafts (S20, ADR-26, `docs/TRD.md` 6.16), stages 1–3: is
//! the SVG a model wrote safe and sane enough to hand to the rasterizer?
//! Pure rules, no I/O; rasterizing lives in the `infra` crate.
//!
//! The SVG is untrusted input, so this is an allowlist: an element or
//! attribute the list does not name is refused, whatever it is. Nothing that
//! can run code, load a file or a URL, or pull in CSS gets through, and the
//! SVG itself never reaches a browser: only the bitmap made from it does.

use thiserror::Error;

/// Longest SVG accepted, in characters; also `maxLength` of `figure_svg`.
pub const FIGURE_MAX_CHARS: usize = 10_000;
pub const FIGURE_MAX_ELEMENTS: usize = 400;
/// The picture may be at most this many times wider than tall, or taller
/// than wide.
pub const FIGURE_MAX_ASPECT: f64 = 4.0;
/// Longest side of the rasterized figure, in pixels.
pub const FIGURE_RASTER_PX: u32 = 1_200;

/// Smallest and largest `viewBox` side.
const VIEW_BOX_MIN: f64 = 1.0;
const VIEW_BOX_MAX: f64 = 100_000.0;
/// No coordinate or length may be larger than this.
const NUMBER_MAX: f64 = 1_000_000.0;
/// A dash may not be shorter than the longest `viewBox` side divided by
/// this, so a dashed line cannot explode into millions of segments.
const DASHES_PER_SIDE: f64 = 2_000.0;

const SVG_NS: &str = "http://www.w3.org/2000/svg";
const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";

const ALLOWED_ELEMENTS: [&str; 15] = [
    "svg", "g", "defs", "title", "desc", "path", "rect", "circle", "ellipse", "line", "polyline",
    "polygon", "text", "tspan", "marker",
];

/// Elements that put ink on the picture; a figure needs at least one.
const DRAWN_ELEMENTS: [&str; 8] = [
    "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "text",
];

/// Attributes whose value is numbers: checked against [`NUMBER_MAX`].
const NUMERIC_ATTRIBUTES: [&str; 33] = [
    "x",
    "y",
    "x1",
    "y1",
    "x2",
    "y2",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "width",
    "height",
    "d",
    "points",
    "dx",
    "dy",
    "rotate",
    "viewBox",
    "transform",
    "markerWidth",
    "markerHeight",
    "refX",
    "refY",
    "stroke-width",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-miterlimit",
    "font-size",
    "letter-spacing",
    "word-spacing",
    "textLength",
    "pathLength",
];

/// Every other attribute that is accepted: identity, paint, and text. No
/// `href`, no `style`, no event handler, and nothing that names a filter,
/// mask, clip path, or pattern.
const OTHER_ATTRIBUTES: [&str; 31] = [
    "id",
    "class",
    "version",
    "preserveAspectRatio",
    "markerUnits",
    "orient",
    "marker-start",
    "marker-mid",
    "marker-end",
    "fill",
    "fill-opacity",
    "fill-rule",
    "stroke",
    "stroke-opacity",
    "stroke-linecap",
    "stroke-linejoin",
    "opacity",
    "color",
    "display",
    "visibility",
    "paint-order",
    "shape-rendering",
    "text-rendering",
    "font-family",
    "font-weight",
    "font-style",
    "font-variant",
    "text-anchor",
    "text-decoration",
    "dominant-baseline",
    "lengthAdjust",
];

/// The only attributes that may hold `url(#id)`: a marker of this document.
const MARKER_ATTRIBUTES: [&str; 3] = ["marker-start", "marker-mid", "marker-end"];

/// Why a figure is refused. The labels are fixed, so they can be logged
/// without any of the SVG's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum FigureError {
    #[error("figure is empty")]
    Empty,
    #[error("figure is longer than the limit")]
    TooLong,
    #[error("figure declares a DOCTYPE or an entity")]
    Doctype,
    #[error("figure is not well-formed XML")]
    NotXml,
    #[error("figure's root element is not <svg>")]
    RootNotSvg,
    #[error("figure uses an element outside the allowlist")]
    ElementNotAllowed,
    #[error("figure uses an attribute outside the allowlist")]
    AttributeNotAllowed,
    #[error("figure refers to something outside itself")]
    ExternalReference,
    #[error("figure has no usable viewBox")]
    ViewBox,
    #[error("figure is too wide or too tall")]
    AspectRatio,
    #[error("figure has too many elements")]
    TooManyElements,
    #[error("figure has a number outside the accepted range")]
    NumberOutOfRange,
    #[error("figure draws nothing")]
    NothingDrawn,
}

impl FigureError {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong => "too_long",
            Self::Doctype => "doctype",
            Self::NotXml => "not_xml",
            Self::RootNotSvg => "root_not_svg",
            Self::ElementNotAllowed => "element_not_allowed",
            Self::AttributeNotAllowed => "attribute_not_allowed",
            Self::ExternalReference => "external_reference",
            Self::ViewBox => "view_box",
            Self::AspectRatio => "aspect_ratio",
            Self::TooManyElements => "too_many_elements",
            Self::NumberOutOfRange => "number_out_of_range",
            Self::NothingDrawn => "nothing_drawn",
        }
    }
}

/// Stages 1–3 of `docs/TRD.md` 6.16. `Ok` means the rasterizer may read it;
/// it says nothing about whether the picture is correct, which only the
/// teacher can judge.
pub fn check_svg(svg: &str) -> Result<(), FigureError> {
    if svg.trim().is_empty() {
        return Err(FigureError::Empty);
    }
    if svg.chars().count() > FIGURE_MAX_CHARS {
        return Err(FigureError::TooLong);
    }
    // Refused before parsing, so an entity bomb never reaches the parser.
    let lowered = svg.to_ascii_lowercase();
    if lowered.contains("<!doctype") || lowered.contains("<!entity") {
        return Err(FigureError::Doctype);
    }
    let document = roxmltree::Document::parse(svg).map_err(|_| FigureError::NotXml)?;
    let root = document.root_element();
    if !is_svg_element(&root, "svg") {
        return Err(FigureError::RootNotSvg);
    }
    let longest_side = check_view_box(root.attribute("viewBox"))?;

    let mut elements = 0_usize;
    let mut drawn = false;
    for node in document.descendants() {
        // `<?xml-stylesheet …?>` and friends: nothing a diagram needs.
        if node.is_pi() {
            return Err(FigureError::ElementNotAllowed);
        }
        if !node.is_element() {
            continue;
        }
        elements += 1;
        if elements > FIGURE_MAX_ELEMENTS {
            return Err(FigureError::TooManyElements);
        }
        let name = node.tag_name().name();
        let allowed = node.tag_name().namespace() == Some(SVG_NS)
            && ALLOWED_ELEMENTS.contains(&name)
            // One picture: no `<svg>` inside the `<svg>`.
            && (name != "svg" || node == root);
        if !allowed {
            return Err(FigureError::ElementNotAllowed);
        }
        drawn |= DRAWN_ELEMENTS.contains(&name);
        for attribute in node.attributes() {
            check_attribute(
                attribute.namespace(),
                attribute.name(),
                attribute.value(),
                longest_side,
            )?;
        }
    }
    if drawn {
        Ok(())
    } else {
        Err(FigureError::NothingDrawn)
    }
}

fn is_svg_element(node: &roxmltree::Node<'_, '_>, name: &str) -> bool {
    node.tag_name().namespace() == Some(SVG_NS) && node.tag_name().name() == name
}

/// Returns the longest side of the `viewBox`.
fn check_view_box(value: Option<&str>) -> Result<f64, FigureError> {
    let numbers: Vec<f64> = value
        .ok_or(FigureError::ViewBox)?
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<f64>().map_err(|_| FigureError::ViewBox))
        .collect::<Result<_, _>>()?;
    let [_, _, width, height] = numbers[..] else {
        return Err(FigureError::ViewBox);
    };
    let usable = |side: f64| side.is_finite() && (VIEW_BOX_MIN..=VIEW_BOX_MAX).contains(&side);
    if !numbers.iter().all(|n| n.is_finite()) || !usable(width) || !usable(height) {
        return Err(FigureError::ViewBox);
    }
    let ratio = width / height;
    if !(1.0 / FIGURE_MAX_ASPECT..=FIGURE_MAX_ASPECT).contains(&ratio) {
        return Err(FigureError::AspectRatio);
    }
    Ok(width.max(height))
}

fn check_attribute(
    namespace: Option<&str>,
    name: &str,
    value: &str,
    longest_side: f64,
) -> Result<(), FigureError> {
    match namespace {
        None => {}
        // `xml:space` and `xml:lang` only change how text is read.
        Some(XML_NS) if matches!(name, "space" | "lang") => return Ok(()),
        // `xlink:href` and every other foreign attribute.
        Some(_) => return Err(FigureError::AttributeNotAllowed),
    }
    let numeric = NUMERIC_ATTRIBUTES.contains(&name);
    if !numeric && !OTHER_ATTRIBUTES.contains(&name) {
        return Err(FigureError::AttributeNotAllowed);
    }
    let compact: String = value
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    if compact.contains("url(") {
        let local = MARKER_ATTRIBUTES.contains(&name) && is_local_reference(&compact);
        if !local {
            return Err(FigureError::ExternalReference);
        }
    }
    if numeric {
        let numbers = numbers_in(value);
        if numbers
            .iter()
            .any(|n| !n.is_finite() || n.abs() > NUMBER_MAX)
        {
            return Err(FigureError::NumberOutOfRange);
        }
        if name == "stroke-dasharray" {
            let shortest = longest_side / DASHES_PER_SIDE;
            if numbers.iter().any(|n| *n != 0.0 && n.abs() < shortest) {
                return Err(FigureError::NumberOutOfRange);
            }
        }
    }
    Ok(())
}

/// `url(#name)` and nothing else.
fn is_local_reference(compact: &str) -> bool {
    compact
        .strip_prefix("url(#")
        .and_then(|rest| rest.strip_suffix(')'))
        .is_some_and(|id| {
            !id.is_empty()
                && id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
        })
}

/// Every number written in an attribute value, signs dropped: path data,
/// point lists, transforms, and plain lengths all read the same way here.
fn numbers_in(value: &str) -> Vec<f64> {
    let chars: Vec<char> = value.chars().collect();
    let mut numbers = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        if !(chars[index].is_ascii_digit() || chars[index] == '.') {
            index += 1;
            continue;
        }
        let start = index;
        let mut seen_dot = false;
        while index < chars.len() {
            match chars[index] {
                c if c.is_ascii_digit() => {}
                // `1.5.5` is two numbers in path data.
                '.' if !seen_dot => seen_dot = true,
                _ => break,
            }
            index += 1;
        }
        // An exponent only counts when digits follow it (`1em` is a unit).
        if matches!(chars.get(index), Some('e' | 'E')) {
            let mut after = index + 1;
            if matches!(chars.get(after), Some('+' | '-')) {
                after += 1;
            }
            if chars.get(after).is_some_and(char::is_ascii_digit) {
                while chars.get(after).is_some_and(char::is_ascii_digit) {
                    after += 1;
                }
                index = after;
            }
        }
        let token: String = chars[start..index].iter().collect();
        if let Ok(number) = token.parse::<f64>() {
            numbers.push(number);
        }
    }
    numbers
}

#[cfg(test)]
mod tests {
    use super::*;

    fn svg(inner: &str) -> String {
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 300">{inner}</svg>"#)
    }

    const TRIANGLE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 300">
  <defs>
    <marker id="panah" markerWidth="8" markerHeight="8" refX="6" refY="4" orient="auto">
      <path d="M0,0 L8,4 L0,8 z" fill="#111"/>
    </marker>
  </defs>
  <title>Segitiga siku-siku</title>
  <g stroke="#111" stroke-width="2" fill="none">
    <polygon points="60,240 340,240 60,60"/>
    <line x1="60" y1="240" x2="340" y2="60" stroke-dasharray="6 4" marker-end="url(#panah)"/>
    <rect x="60" y="220" width="20" height="20"/>
  </g>
  <text x="200" y="270" font-family="sans-serif" font-size="18" text-anchor="middle">8 cm</text>
  <text x="30" y="150" font-size="18">6 cm<tspan dy="-6" font-size="12">²</tspan></text>
</svg>"##;

    #[test]
    fn a_plain_diagram_passes() {
        assert_eq!(check_svg(TRIANGLE), Ok(()));
        // An XML declaration and comments are harmless.
        let declared =
            format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- gambar -->{TRIANGLE}");
        assert_eq!(check_svg(&declared), Ok(()));
    }

    #[test]
    fn empty_and_oversized_figures_are_refused() {
        assert_eq!(check_svg("  \n"), Err(FigureError::Empty));
        let filler = format!(
            "<desc>{}</desc><rect width=\"1\" height=\"1\"/>",
            "a".repeat(FIGURE_MAX_CHARS)
        );
        assert_eq!(check_svg(&svg(&filler)), Err(FigureError::TooLong));
    }

    #[test]
    fn doctype_and_entities_are_refused_before_parsing() {
        let bomb = r#"<?xml version="1.0"?>
<!DOCTYPE svg [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;">]>
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><text>&b;</text></svg>"#;
        assert_eq!(check_svg(bomb), Err(FigureError::Doctype));
        let file = r#"<!doctype svg [<!ENTITY x SYSTEM "file:///etc/passwd">]>
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><text>&x;</text></svg>"#;
        assert_eq!(check_svg(file), Err(FigureError::Doctype));
    }

    #[test]
    fn text_that_is_not_xml_is_refused() {
        assert_eq!(check_svg("gambar segitiga"), Err(FigureError::NotXml));
        assert_eq!(
            check_svg(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4"><rect>"#),
            Err(FigureError::NotXml)
        );
        // An entity nobody declared.
        assert_eq!(
            check_svg(&svg("<text>&bom;</text>")),
            Err(FigureError::NotXml)
        );
    }

    #[test]
    fn the_root_must_be_an_svg_element_in_the_svg_namespace() {
        assert_eq!(
            check_svg(r#"<html xmlns="http://www.w3.org/1999/xhtml"><body/></html>"#),
            Err(FigureError::RootNotSvg)
        );
        assert_eq!(
            check_svg(r#"<svg viewBox="0 0 10 10"><rect width="1" height="1"/></svg>"#),
            Err(FigureError::RootNotSvg)
        );
    }

    #[test]
    fn script_is_refused() {
        assert_eq!(
            check_svg(&svg(
                "<script>alert(1)</script><rect width=\"1\" height=\"1\"/>"
            )),
            Err(FigureError::ElementNotAllowed)
        );
    }

    #[test]
    fn event_handlers_are_refused() {
        for attribute in ["onload", "onclick", "onmouseover", "ONLOAD"] {
            let inner = format!("<rect width=\"1\" height=\"1\" {attribute}=\"alert(1)\"/>");
            assert_eq!(
                check_svg(&svg(&inner)),
                Err(FigureError::AttributeNotAllowed),
                "{attribute}"
            );
        }
        let on_root = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4" onload="x()"><rect width="1" height="1"/></svg>"#;
        assert_eq!(check_svg(on_root), Err(FigureError::AttributeNotAllowed));
    }

    #[test]
    fn images_are_refused_whatever_they_point_at() {
        for href in [
            "file:///etc/passwd",
            "https://contoh.test/a.png",
            "data:image/png;base64,AAAA",
        ] {
            let inner = format!("<image href=\"{href}\" width=\"10\" height=\"10\"/>");
            assert_eq!(
                check_svg(&svg(&inner)),
                Err(FigureError::ElementNotAllowed),
                "{href}"
            );
        }
    }

    #[test]
    fn elements_outside_the_allowlist_are_refused() {
        for element in [
            "<foreignObject width=\"10\" height=\"10\"><div xmlns=\"http://www.w3.org/1999/xhtml\">x</div></foreignObject>",
            "<use href=\"#a\"/>",
            "<style>rect{fill:url(https://contoh.test/x)}</style>",
            "<a href=\"https://contoh.test\"><rect width=\"1\" height=\"1\"/></a>",
            "<filter id=\"f\"/>",
            "<mask id=\"m\"/>",
            "<pattern id=\"p\"/>",
            "<clipPath id=\"c\"/>",
            "<linearGradient id=\"g\"/>",
            "<animate attributeName=\"x\" to=\"10\"/>",
            "<set attributeName=\"x\" to=\"10\"/>",
            "<svg viewBox=\"0 0 1 1\"/>",
            "<iframe xmlns=\"http://www.w3.org/1999/xhtml\" src=\"https://contoh.test\"/>",
        ] {
            let inner = format!("<rect width=\"1\" height=\"1\"/>{element}");
            assert_eq!(
                check_svg(&svg(&inner)),
                Err(FigureError::ElementNotAllowed),
                "{element}"
            );
        }
    }

    #[test]
    fn processing_instructions_are_refused() {
        let sheet = format!(
            "<?xml-stylesheet href=\"https://contoh.test/a.css\"?>{}",
            svg("<rect width=\"1\" height=\"1\"/>")
        );
        assert_eq!(check_svg(&sheet), Err(FigureError::ElementNotAllowed));
    }

    #[test]
    fn style_and_href_attributes_are_refused() {
        for attribute in [
            "style=\"fill:red\"",
            "href=\"#a\"",
            "xmlns:xlink=\"http://www.w3.org/1999/xlink\" xlink:href=\"https://contoh.test\"",
            "filter=\"url(#f)\"",
            "mask=\"url(#m)\"",
            "clip-path=\"url(#c)\"",
            "data-x=\"1\"",
        ] {
            let inner = format!("<rect width=\"1\" height=\"1\" {attribute}/>");
            assert_eq!(
                check_svg(&svg(&inner)),
                Err(FigureError::AttributeNotAllowed),
                "{attribute}"
            );
        }
    }

    #[test]
    fn url_references_are_only_local_markers() {
        for attribute in [
            "fill=\"url(#grad)\"",
            "stroke=\"url(https://contoh.test/x.svg#a)\"",
            "fill=\"URL( 'file:///etc/passwd' )\"",
            "marker-end=\"url(https://contoh.test/m.svg#m)\"",
            "marker-end=\"url(#a) url(#b)\"",
            // A character reference spelling `url(`.
            "fill=\"&#x75;rl(https://contoh.test)\"",
        ] {
            let inner = format!("<rect width=\"1\" height=\"1\" {attribute}/>");
            assert_eq!(
                check_svg(&svg(&inner)),
                Err(FigureError::ExternalReference),
                "{attribute}"
            );
        }
        assert_eq!(
            check_svg(&svg(
                "<line x2=\"5\" y2=\"5\" marker-end=\"url( #panah-1 )\"/>"
            )),
            Ok(())
        );
    }

    #[test]
    fn a_usable_view_box_is_required() {
        for root in [
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="300">"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400">"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 0 300">"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 -400 300">"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 lebar tinggi">"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 inf 300">"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1e9 1e9">"#,
        ] {
            let document = format!("{root}<rect width=\"1\" height=\"1\"/></svg>");
            assert_eq!(check_svg(&document), Err(FigureError::ViewBox), "{root}");
        }
        let commas = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-5,-5,10,10"><circle r="2"/></svg>"#;
        assert_eq!(check_svg(commas), Ok(()));
    }

    #[test]
    fn extreme_aspect_ratios_are_refused() {
        for view_box in ["0 0 401 100", "0 0 100 401"] {
            let document = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view_box}"><rect width="1" height="1"/></svg>"#
            );
            assert_eq!(
                check_svg(&document),
                Err(FigureError::AspectRatio),
                "{view_box}"
            );
        }
        let widest = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 100"><rect width="1" height="1"/></svg>"#;
        assert_eq!(check_svg(widest), Ok(()));
    }

    #[test]
    fn too_many_elements_are_refused() {
        // The root counts as one element.
        let fits = "<g/>".repeat(FIGURE_MAX_ELEMENTS - 2);
        assert_eq!(check_svg(&svg(&format!("<circle r=\"1\"/>{fits}"))), Ok(()));
        let over = "<g/>".repeat(FIGURE_MAX_ELEMENTS - 1);
        assert_eq!(
            check_svg(&svg(&format!("<circle r=\"1\"/>{over}"))),
            Err(FigureError::TooManyElements)
        );
    }

    #[test]
    fn absurd_numbers_are_refused() {
        for attribute in [
            "x=\"1e30\"",
            "width=\"1000001\"",
            "transform=\"translate(0 9999999)\"",
            "stroke-dasharray=\"0.0001\"",
            "stroke-dasharray=\"5 0.01\"",
        ] {
            let inner = format!("<circle r=\"1\" {attribute}/>");
            assert_eq!(
                check_svg(&svg(&inner)),
                Err(FigureError::NumberOutOfRange),
                "{attribute}"
            );
        }
        assert_eq!(
            check_svg(&svg("<path d=\"M1e7,0 L10,10\"/>")),
            Err(FigureError::NumberOutOfRange)
        );
        // Units, colours with an `e`, and compact path data are fine.
        assert_eq!(
            check_svg(&svg(
                "<path d=\"M10-20.5.5 1e2\" fill=\"#1e90ff\" stroke-width=\"1em\" stroke-dasharray=\"5,0\"/>"
            )),
            Ok(())
        );
    }

    #[test]
    fn a_figure_must_draw_something() {
        assert_eq!(
            check_svg(&svg("<title>Kosong</title><g/>")),
            Err(FigureError::NothingDrawn)
        );
    }

    #[test]
    fn numbers_are_read_from_every_notation() {
        assert_eq!(numbers_in("M10-20.5.5 1e2"), vec![10.0, 20.5, 0.5, 100.0]);
        assert_eq!(numbers_in("rotate(45 1.5e+1,2E-1)"), vec![45.0, 15.0, 0.2]);
        assert_eq!(numbers_in("1em"), vec![1.0]);
        assert!(numbers_in("none").is_empty());
    }

    #[test]
    fn labels_are_fixed_words() {
        for error in [
            FigureError::Empty,
            FigureError::TooLong,
            FigureError::Doctype,
            FigureError::NotXml,
            FigureError::RootNotSvg,
            FigureError::ElementNotAllowed,
            FigureError::AttributeNotAllowed,
            FigureError::ExternalReference,
            FigureError::ViewBox,
            FigureError::AspectRatio,
            FigureError::TooManyElements,
            FigureError::NumberOutOfRange,
            FigureError::NothingDrawn,
        ] {
            assert!(
                error
                    .as_str()
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c == '_')
            );
        }
    }
}
