use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, HeaderValue, header},
    response::IntoResponse,
    routing::get,
};

use super::SessionToken;

const INDEX: &str = include_str!("../../web/index.html");
const SCRIPT: &str = include_str!("../../web/app.js");
const ACTIONS: &str = include_str!("../../web/actions.js");
const STYLE: &str = include_str!("../../web/style.css");
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; \
                   img-src 'self' data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

pub(super) fn routes<S: Clone + Send + Sync + 'static>(
    port: u16,
    token: &SessionToken,
) -> Router<S> {
    Router::new()
        .route("/", get(index))
        .route("/app.js", get(script))
        .route("/actions.js", get(actions))
        .route("/style.css", get(style))
        .with_state(Bytes::from(render_index(token.as_str(), port)))
}

fn render_index(token: &str, port: u16) -> String {
    let mut escaped = String::with_capacity(token.len());
    for character in token.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            _ => escaped.push(character),
        }
    }
    INDEX
        .replace("{{TROLL_PORT}}", &port.to_string())
        .replace("{{TROLL_TOKEN}}", &escaped)
}

async fn index(State(page): State<Bytes>) -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        page,
    )
}

async fn script() -> impl IntoResponse {
    javascript(SCRIPT)
}

async fn actions() -> impl IntoResponse {
    javascript(ACTIONS)
}

fn javascript(source: &'static str) -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        source,
    )
}

async fn style() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], STYLE)
}

pub(super) fn apply_browser_headers(headers: &mut HeaderMap) {
    for (name, value) in [
        (header::CONTENT_SECURITY_POLICY, CSP),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::X_FRAME_OPTIONS, "DENY"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_inserts_and_escapes_the_meta_token() {
        let html = render_index("ab0123", 8123);
        assert!(html.contains(r#"<meta name="troll-token" content="ab0123">"#));
        assert!(html.contains("127.0.0.1:8123"));
        assert!(!html.contains("{{TROLL_"));

        let html = render_index(r#"a"'><&"#, 8123);
        assert!(html.contains(r#"<meta name="troll-token" content="a&quot;&#39;&gt;&lt;&amp;">"#));
    }

    #[test]
    fn embedded_page_uses_only_local_assets_and_safe_dom_apis() {
        for (asset, source) in [("app.js", SCRIPT), ("actions.js", ACTIONS)] {
            let script: String = source.chars().filter(|ch| !ch.is_whitespace()).collect();
            for forbidden in [
                "innerHTML",
                "outerHTML",
                "insertAdjacentHTML",
                "document.write",
                r#"document["write"#,
                "document['write",
                "document[`write",
                "newFunction",
                "alert(",
                "confirm(",
                "prompt(",
            ] {
                assert!(!script.contains(forbidden), "{asset} contains {forbidden}");
            }
            for name in source.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_')) {
                assert_ne!(name, "eval", "{asset} contains eval");
            }
            for timer in ["setTimeout(", "setInterval("] {
                for arguments in script.split(timer).skip(1) {
                    let arguments = arguments.trim_start_matches('(');
                    assert!(
                        !arguments.starts_with(['\'', '"', '`']),
                        "{asset} passes a string to {timer}",
                    );
                }
            }
        }

        let css: String = STYLE
            .to_ascii_lowercase()
            .chars()
            .filter(|ch| !ch.is_whitespace())
            .collect();
        assert!(!css.contains("@import"), "style.css imports a resource");
        for arguments in css.split("url(").skip(1) {
            assert!(
                !arguments
                    .trim_start_matches(['\'', '"'])
                    .starts_with("http"),
                "style.css contains a remote resource URL",
            );
        }

        let html = INDEX.to_ascii_lowercase();
        for protocol in ["http:", "https:"] {
            assert!(!html.contains(protocol), "index.html contains {protocol}");
        }
        let icons: Vec<_> = html.split("<link rel=\"icon\"").skip(1).collect();
        assert!(!icons.is_empty(), "missing favicon link");
        for icon in icons {
            let (attributes, _) = icon.split_once('>').expect("unterminated icon link");
            assert!(
                attributes
                    .split_whitespace()
                    .any(|attr| attr.starts_with("href=\"data:")),
                "favicon must use a data URL"
            );
        }
        assert!(!html.contains("<style"));
        for (index, _) in html.match_indices("style") {
            let (before, after) = html.split_at(index);
            assert!(
                !(before.ends_with(char::is_whitespace)
                    && after["style".len()..].trim_start().starts_with('=')),
                "found an inline style attribute"
            );
        }
        for (index, _) in html.match_indices("on") {
            let (before, after) = html.split_at(index);
            let name_len = after
                .find(|c: char| c.is_whitespace() || "=/>\"'<".contains(c))
                .unwrap_or(after.len());
            assert!(
                !(before.ends_with(char::is_whitespace)
                    && after[name_len..].trim_start().starts_with('=')),
                "found an HTML event-handler attribute"
            );
        }
        let mut scripts = html.split("<script").skip(1);
        for expected in ["/app.js", "/actions.js"] {
            let script = scripts.next().expect("missing external script");
            let (attributes, rest) = script.split_once('>').unwrap();
            let (body, _) = rest.split_once("</script>").unwrap();
            assert_eq!(attributes.trim(), format!(r#"src="{expected}" defer"#));
            assert!(body.trim().is_empty(), "found inline script content");
        }
        assert!(scripts.next().is_none(), "found an unexpected script tag");
    }
}
