//! The listener's own rules, in front of routes that say they were reached. What
//! the service answers a page is tested over a real one with a real database
//! (`central-client/tests/support/page.rs`).
use super::*;
use crate::boundary::with_page;
use axum::body::Body;
use tower::ServiceExt as _;

const HOST: &str = "127.0.0.1:28799";
const PAGE: &str = "https://play.baylee.app";

fn app() -> Router {
    let reached = || async { "reached" };
    with_page(
        HeaderValue::from_static(HOST),
        HeaderValue::from_static(PAGE),
        1024,
        32,
        Router::new()
            .route(PATH, post(reached))
            .route(PICTURE_PATH, post(reached))
            .layer(middleware::from_fn(native::protocol))
            .route(SOCKET_PATH, get(reached))
            .route(RANKED_SOCKET_PATH, get(reached)),
    )
}

/// `method path` with `headers` and a `Host`.
async fn ask(method: Method, path: &str, headers: &[(&str, &str)], body: &'static str) -> Response {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, HOST);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    app()
        .oneshot(request.body(Body::from(body)).unwrap())
        .await
        .unwrap()
}

/// What the answer lets a page do: the origin that may read it, if any. No
/// answer ever allows credentials or sends the browser elsewhere.
fn readable_by(response: &Response) -> Option<&str> {
    let headers = response.headers();
    assert!(!headers.contains_key("access-control-allow-credentials"));
    assert!(!headers.contains_key(header::LOCATION));
    assert_eq!(headers.get(header::VARY).unwrap(), "Origin");
    assert_eq!(headers.get(header::CACHE_CONTROL).unwrap(), "no-store");
    let mut origins = headers.get_all(header::ACCESS_CONTROL_ALLOW_ORIGIN).iter();
    let origin = origins.next().map(|value| value.to_str().unwrap());
    assert!(origins.next().is_none());
    assert_eq!(
        origin.is_some(),
        headers
            .get(header::ACCESS_CONTROL_EXPOSE_HEADERS)
            .is_some_and(|names| names == "Date")
    );
    origin
}

const VERSION: (&str, &str) = ("baylee-central-protocol", "3");
const JSON: (&str, &str) = ("content-type", "application/json");

#[tokio::test]
async fn the_page_reaches_its_four_routes() {
    for (method, path) in [
        (Method::POST, "/v1/page"),
        (Method::POST, "/v1/page/picture"),
        (Method::GET, "/v1/page/ws"),
        (Method::GET, "/v1/page/ranked/socket"),
    ] {
        let response = ask(
            method,
            path,
            &[("origin", PAGE), VERSION, JSON, ("content-length", "2")],
            "{}",
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK, "{path}");
        assert_eq!(readable_by(&response), Some(PAGE), "{path}");
    }
    // A browser adds its cookies to a socket whether the page wants it or not.
    for path in [SOCKET_PATH, RANKED_SOCKET_PATH] {
        let response = ask(
            Method::GET,
            path,
            &[("origin", PAGE), ("cookie", "a=b")],
            "",
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK, "{path}");
    }
}

/// Byte for byte the configured origin, once: nothing like it, nothing beside
/// it, nothing in its place; and the refusal may be read by nobody.
#[tokio::test]
async fn every_other_origin_is_refused_everywhere() {
    let wrong: &[&[(&str, &str)]] = &[
        &[],
        &[("origin", "null")],
        &[("origin", "https://baylee.app")],
        &[("origin", "https://play.baylee.app.invalid")],
        &[("origin", "https://play.baylee.app/")],
        &[("origin", "https://play.baylee.app:443")],
        &[("origin", "https://PLAY.baylee.app")],
        &[("origin", "http://play.baylee.app")],
        &[("origin", "https://play.baylee.app, https://play.baylee.app")],
        &[("origin", PAGE), ("origin", PAGE)],
        &[("origin", PAGE), ("origin", "https://other.invalid")],
        &[("referer", "https://play.baylee.app/")],
    ];
    for headers in wrong {
        for (method, path) in [
            (Method::OPTIONS, "/v1/page"),
            (Method::POST, "/v1/page"),
            (Method::POST, "/v1/page/picture"),
            (Method::GET, "/v1/page/ws"),
            (Method::GET, "/v1/page/ranked/socket"),
            (Method::GET, "/nowhere"),
        ] {
            let mut headers = headers.to_vec();
            headers.extend([VERSION, JSON, ("content-length", "2")]);
            let response = ask(method, path, &headers, "{}").await;
            assert_eq!(
                response.status(),
                StatusCode::FORBIDDEN,
                "{path} {headers:?}"
            );
            assert_eq!(readable_by(&response), None, "{path} {headers:?}");
        }
    }
}

#[tokio::test]
async fn the_browser_s_question_is_answered_before_any_credential() {
    for path in ["/v1/page", "/v1/page/picture"] {
        let response = ask(
            Method::OPTIONS,
            path,
            &[
                ("origin", PAGE),
                ("access-control-request-method", "POST"),
                ("access-control-request-headers", "authorization"),
            ],
            "",
        )
        .await;
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        assert_eq!(readable_by(&response), Some(PAGE));
        let said = |name| response.headers().get(name).unwrap().to_str().unwrap();
        assert_eq!(said(header::ACCESS_CONTROL_ALLOW_METHODS), "POST");
        assert_eq!(
            said(header::ACCESS_CONTROL_ALLOW_HEADERS),
            "authorization, content-type, baylee-central-protocol, baylee-mat-framing"
        );
        assert_eq!(said(header::ACCESS_CONTROL_MAX_AGE), "7200");
    }
    for path in ["/v1/native", "/v1/page/ws", "/api/v1"] {
        let response = ask(Method::OPTIONS, path, &[("origin", PAGE)], "").await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
        assert!(
            !response
                .headers()
                .contains_key(header::ACCESS_CONTROL_ALLOW_METHODS)
        );
    }
}

/// A page can only tell a refusal from a dead network when it may read it, so
/// each layer's refusal carries the permission.
#[tokio::test]
async fn every_refusal_can_be_read_by_the_page() {
    let page = ("origin", PAGE);
    let refused = async |status, method, path, headers: &[(&str, &str)], body| {
        let response = ask(method, path, headers, body).await;
        assert_eq!(response.status(), status, "{path} {headers:?}");
        assert_eq!(readable_by(&response), Some(PAGE), "{path} {headers:?}");
    };
    refused(
        StatusCode::FORBIDDEN,
        Method::POST,
        PATH,
        &[page, VERSION, JSON, ("cookie", "a=b")],
        "{}",
    )
    .await;
    refused(
        StatusCode::FORBIDDEN,
        Method::POST,
        PICTURE_PATH,
        &[page, VERSION, ("content-length", "2"), ("cookie", "a=b")],
        "{}",
    )
    .await;
    refused(
        StatusCode::from_u16(central_api::UPDATE_REQUIRED_STATUS).unwrap(),
        Method::POST,
        PATH,
        &[page, JSON],
        "{}",
    )
    .await;
    refused(
        StatusCode::PAYLOAD_TOO_LARGE,
        Method::POST,
        PATH,
        &[page, VERSION, JSON, ("content-length", "1025")],
        "",
    )
    .await;
    refused(
        StatusCode::LENGTH_REQUIRED,
        Method::POST,
        PICTURE_PATH,
        &[page, VERSION],
        "",
    )
    .await;
    refused(
        StatusCode::METHOD_NOT_ALLOWED,
        Method::PUT,
        PICTURE_PATH,
        &[page, VERSION],
        "",
    )
    .await;
}

/// Nothing of the other listeners is here, their health routes included.
#[tokio::test]
async fn the_other_listeners_routes_are_not_found_here() {
    for (method, path) in [
        (Method::POST, "/v1/native"),
        (Method::PUT, "/v1/picture"),
        (Method::GET, "/v1/ws"),
        (Method::GET, "/v1/ranked/socket"),
        (Method::POST, "/v1/kofi"),
        (Method::GET, "/v1/reports"),
        (Method::POST, "/mcp"),
        (Method::POST, "/api/v1"),
        (Method::GET, "/.well-known/jwks.json"),
        (Method::GET, "/health/live"),
    ] {
        let response = ask(
            method,
            path,
            &[("origin", PAGE), VERSION, ("content-length", "0")],
            "",
        )
        .await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
        assert_eq!(readable_by(&response), Some(PAGE), "{path}");
    }
}
