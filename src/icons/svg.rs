//! Rasterize installed vector icons at thumbnail size. Never resolve external
//! files, data URIs, fonts or SVGZ, even for trusted local desktop entries.
use resvg::usvg::{self, roxmltree};
use tiny_skia::{Pixmap, Transform};

pub(super) fn rasterize(bytes: &[u8], edge: u32) -> Option<Pixmap> {
    let text = std::str::from_utf8(bytes).ok()?;
    let doc = roxmltree::Document::parse_with_options(
        text,
        roxmltree::ParsingOptions {
            nodes_limit: 8192,
            ..Default::default()
        },
    )
    .ok()?;
    if !doc.root_element().has_tag_name("svg") {
        return None;
    }
    let options = usvg::Options {
        max_depth: 64,
        ..Default::default()
    };
    let resolvers = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _, _| None),
            resolve_string: Box::new(|_, _, _| None),
        },
    };
    let tree = usvg::Tree::from_xmltree(&doc, &options, &resolvers).ok()?;
    let (w, h) = (tree.size().width(), tree.size().height());
    let scale = edge as f32 / w.max(h);
    if !scale.is_finite() || !tree.root().has_children() {
        return None;
    }
    let side = |len: f32| ((len * scale).round() as u32).clamp(1, edge);
    let mut pixels = Pixmap::new(side(w), side(h))?;
    resvg::render(
        &tree,
        Transform::from_scale(scale, scale),
        &mut pixels.as_mut(),
    );
    pixels
        .pixels()
        .iter()
        .any(|p| p.alpha() > 0)
        .then_some(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewbox_does_not_allocate_a_source_sized_image() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20000 10000">
            <rect width="20000" height="10000" fill="#102030"/></svg>"##;
        let pixmap = rasterize(svg, 32).unwrap();
        assert_eq!((pixmap.width(), pixmap.height()), (32, 16));
        assert_eq!(&pixmap.data()[0..4], &[16, 32, 48, 255]);
    }

    #[test]
    fn block_external_and_recursive_images_entities_and_excessive_nodes() {
        for svg in [
            r#"<svg xmlns="http://www.w3.org/2000/svg"><image width="10" height="10" href="file:///tmp/image.png"/></svg>"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg"><image width="10" height="10" href="data:image/svg+xml,%3Csvg%3E%3C/svg%3E"/></svg>"#,
            r#"<!DOCTYPE svg [<!ENTITY x "rect">]><svg xmlns="http://www.w3.org/2000/svg"><rect width="40" height="40"/></svg>"#,
        ] {
            assert!(rasterize(svg.as_bytes(), 32).is_none());
        }
        let huge = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg">{}</svg>"#,
            r#"<rect width="1" height="1"/>"#.repeat(9000)
        );
        assert!(rasterize(huge.as_bytes(), 32).is_none());
    }
}
