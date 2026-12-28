//! All requests go to a local mock server, never to the real price service.

use rust_decimal::Decimal;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::*;
use crate::provider::NoopQuoteProvider;

const ISIN: &str = "DE0007164600";
const BODY: &str = r#"{"instrumentStatus":"Active","lastPrice":177.98,"nominal":false}"#;

fn provider(server: &MockServer) -> BoerseFrankfurtQuoteProvider {
    BoerseFrankfurtQuoteProvider::with_endpoint(&format!("{}/quote", server.uri()))
}

async fn answer(server: &MockServer, venue: &str, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path("/quote"))
        .and(query_param("isin", ISIN))
        .and(query_param("mic", venue))
        .respond_with(response)
        .mount(server)
        .await;
}

fn ok(body: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body, "application/json")
}

async fn requested_queries(server: &MockServer) -> Vec<String> {
    let requests = server.received_requests().await.unwrap();
    requests
        .iter()
        .map(|request| request.url.query().unwrap_or_default().to_owned())
        .collect()
}

#[tokio::test]
async fn a_xetra_quote_is_used_without_asking_frankfurt() {
    let server = MockServer::start().await;
    answer(&server, "XETR", ok(BODY)).await;

    let quote = provider(&server).quote(ISIN).await.unwrap();

    assert_eq!(quote.venue, "XETR");
    assert_eq!(quote.price, Decimal::new(17798, 2));
    assert_eq!(
        requested_queries(&server).await,
        [format!("isin={ISIN}&mic=XETR")]
    );
}

#[tokio::test]
async fn any_unusable_xetra_answer_falls_back_to_frankfurt() {
    for unusable in [
        ResponseTemplate::new(404),
        ResponseTemplate::new(429),
        ResponseTemplate::new(500),
        ResponseTemplate::new(201).set_body_raw(BODY, "application/json"),
        ok("<html>rate limited</html>"),
        ok(""),
        ok(r#"{"instrumentStatus":"Suspended","lastPrice":1}"#),
    ] {
        let server = MockServer::start().await;
        answer(&server, "XETR", unusable).await;
        answer(&server, "XFRA", ok(BODY)).await;

        let quote = provider(&server).quote(ISIN).await.unwrap();

        assert_eq!(quote.venue, "XFRA");
        assert_eq!(requested_queries(&server).await.len(), 2);
    }
}

#[tokio::test]
async fn no_usable_venue_yields_no_quote() {
    let server = MockServer::start().await;
    answer(&server, "XETR", ResponseTemplate::new(503)).await;
    answer(&server, "XFRA", ok("{")).await;

    assert_eq!(provider(&server).quote(ISIN).await, None);
    assert_eq!(requested_queries(&server).await.len(), 2);
}

#[tokio::test]
async fn an_unreachable_server_yields_no_quote() {
    // Port 1 on the loopback interface has no listener.
    let provider = BoerseFrankfurtQuoteProvider::with_endpoint("http://127.0.0.1:1/quote");
    assert!(provider.available());
    assert_eq!(provider.quote(ISIN).await, None);
}

#[tokio::test]
async fn a_request_carries_nothing_beyond_accept_and_user_agent() {
    let server = MockServer::start().await;
    let moved = format!("{}/moved", server.uri());
    let redirect = ResponseTemplate::new(302).insert_header("Location", moved.as_str());
    answer(&server, "XETR", redirect).await;
    Mock::given(path("/moved"))
        .respond_with(ok(BODY))
        .mount(&server)
        .await;

    assert!(provider(&server).quote(ISIN).await.is_some());

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 2);
    for request in requests {
        let mut names: Vec<&str> = request
            .headers
            .keys()
            .map(reqwest::header::HeaderName::as_str)
            .collect();
        names.sort_unstable();
        assert_eq!(names, ["accept", "host", "user-agent"]);
        assert_eq!(request.headers["accept"], "application/json");
        assert_eq!(request.headers["user-agent"], USER_AGENT);
    }
}

#[tokio::test]
async fn a_redirect_loop_ends_at_the_request_limit() {
    let server = MockServer::start().await;
    let looping = ResponseTemplate::new(302).insert_header("Location", "/loop");
    Mock::given(method("GET"))
        .respond_with(looping)
        .mount(&server)
        .await;

    assert_eq!(provider(&server).quote(ISIN).await, None);
    assert_eq!(
        requested_queries(&server).await.len(),
        MAX_REQUESTS * VENUES.len()
    );
}

#[tokio::test]
async fn text_that_is_no_isin_is_never_sent() {
    let server = MockServer::start().await;
    for isin in ["DE0007164600&mic=XETR", "DE00 0716", "a/b", "ü"] {
        assert_eq!(provider(&server).quote(isin).await, None, "{isin}");
    }
    assert_eq!(requested_queries(&server).await.len(), 0);
}

#[test]
fn https_is_never_downgraded() {
    let url = |text: &str| Url::parse(text).unwrap();
    let secure = [url("https://example.invalid/a")];
    assert!(follows_redirect(&secure, &url("https://example.invalid/b")));
    assert!(!follows_redirect(&secure, &url("http://example.invalid/b")));
}

#[tokio::test]
async fn the_noop_provider_has_nothing() {
    assert!(!NoopQuoteProvider.available());
    assert_eq!(NoopQuoteProvider.quote(ISIN).await, None);
}
