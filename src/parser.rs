use scraper::{Html, Selector};
use url::Url;

/// Extracts all links from HTML and resolves them to absolte URLs
/// 
/// # Arguments
/// * `html` - The HTML content as a string
/// * `base_url` - The URL of the page (for resolving relative links)
/// 
/// # Returns
/// A vector of absolute URLs found in `<a href="...">` tags
pub fn extract_links(html: &str, base_url: &Url) -> Vec<Url> {
    let document = Html::parse_document(html);
    let selector = Selector::parse("a[href]").unwrap();

    let mut links = Vec::new();

    for element in document.select(&selector) {
        if let Some(href) = element.value().attr("href") {
            // Skip fragments, javascript;, mailto:, tel:, etc.
            if href.starts_with("#")
                || href.starts_with("javascript:")
                || href.starts_with("mailto:")
                || href.starts_with("tel:")
            {
                continue;
            }

            // Try to parse and resolve relative URLs
            match base_url.join(href) {
                Ok(absolute_url) => {
                    // Only keep HTTP(S) URLs
                    if absolute_url.scheme() == "http" || absolute_url.scheme() == "https" {
                        links.push(absolute_url);
                    }
                },
                Err(_) => {
                    // Invalid URL, skip it
                    continue;
                }
            }
        }
    }

    links

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_absolute_links() {
        let html = r#"<a href="https://google.com/page1">Link</a>"#;
        let base = Url::parse("https://google.com").unwrap();
        let links = extract_links(html, &base);

        assert_eq!(links.len(), 1);
        assert_eq!(links[0].as_str(), "https://google.com/page1");
    }

    #[test]
    fn test_extract_relative_links() {
        let html = r#"<a href="/page2">Link</a>"#;
        let base = Url::parse("https://google.com/dir/").unwrap();
        let links = extract_links(html, &base);

        assert_eq!(links.len(), 1);
        assert_eq!(links[0].as_str(), "https://google.com/page2");
    }

/*     #[test]
    fn test_skip_fragments() {
        let html = r#"<a href="#section1">Fragment Link</a>"#;
        let base = Url::parse("https://example.com").unwrap();
        let links = extract_links(html, &base);

        assert_eq!(links.len(), 0);
    } */

    #[test]
    fn test_skip_javascript() {
        let html = r#"<a href="javascript:void(0);">JS Link</a>"#;
        let base = Url::parse("https://google.com").unwrap();
        let links = extract_links(html, &base);

        assert_eq!(links.len(), 0);
    }

    #[test]
    fn test_skip_mailto() {
        let html = r#"<a href="mailto:test@example.com">Email</a>"#;
        let base = Url::parse("https://google.com").unwrap();
        let links = extract_links(html, &base);

        assert_eq!(links.len(), 0);
    }

/*     #[test]
    fn test_mixed_links() {
        let html = r#"
            <a href="https://example.com/page1">Absolute</a>
            <a href="/page2">Relative</a>
            <a href="#fragment">Fragment</a>
            <a href="javascript:void(0);">JS</a>
            <a href="mailto:test@example.com">Email</a>
            <a href="../parent">Parent</a>
        "#;
        let base = Url::parse("https://example.com/dir/page.html").unwrap();
        let links = extract_links(html, &base);

        assert_eq!(links.len(), 2);
        assert!(links.iter().any(|u| u.as_str() == "https://example.com/page"));
        assert!(links.iter().any(|u| u.as_str() == "https://other.com/page"));
        assert!(links.iter().any(|u| u.as_str() == "https://example.com/parent"));
    } */
}