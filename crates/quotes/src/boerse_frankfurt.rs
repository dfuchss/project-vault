//! Current prices from Börse Frankfurt / Xetra, looked up by ISIN.
//!
//! This is the JSON backend of boerse-frankfurt.de rather than a contractual API, so it may change
//! without notice. The only thing sent is an ISIN: no amounts, quantities or account identity.

use std::time::Duration;

use reqwest::{Client, StatusCode, Url, redirect};

use crate::provider::{Quote, QuoteProvider};
use crate::quote_box::parse_quote_box;

const ENDPOINT: &str = "https://api.boerse-frankfurt.de/v1/data/quote_box/single";
const USER_AGENT: &str = "ProjectVault/0.1 (personal finance app; local-first)";
/// XETR is the reference market; XFRA catches instruments not traded on Xetra.
const VENUES: [&str; 2] = ["XETR", "XFRA"];
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(8);
/// Requests per lookup including redirects, as in the JDK client of the Kotlin app.
const MAX_REQUESTS: usize = 5;

/// Looks up quotes by ISIN, trying Xetra first and then the Frankfurt floor.
#[derive(Debug, Clone)]
pub struct BoerseFrankfurtQuoteProvider {
    /// `None` if the TLS backend could not be set up; the provider is then unavailable.
    client: Option<Client>,
    endpoint: String,
}

impl Default for BoerseFrankfurtQuoteProvider {
    fn default() -> Self {
        Self::with_endpoint(ENDPOINT)
    }
}

impl BoerseFrankfurtQuoteProvider {
    pub fn new() -> Self {
        Self::default()
    }

    fn with_endpoint(endpoint: &str) -> Self {
        Self {
            client: build_client().ok(),
            endpoint: endpoint.to_owned(),
        }
    }

    async fn fetch(&self, isin: &str, venue: &str) -> Option<Quote> {
        let url = format!("{}?isin={isin}&mic={venue}", self.endpoint);
        let request = self.client.as_ref()?.get(url);
        let response = request
            .header(reqwest::header::ACCEPT, "application/json")
            .send()
            .await
            .ok()?;
        if response.status() != StatusCode::OK {
            return None;
        }
        parse_quote_box(isin, venue, &response.text().await.ok()?)
    }
}

impl QuoteProvider for BoerseFrankfurtQuoteProvider {
    fn available(&self) -> bool {
        self.client.is_some()
    }

    async fn quote(&self, isin: &str) -> Option<Quote> {
        // An ISIN is letters and digits; anything else could smuggle text into the request.
        if !isin.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            return None;
        }
        for venue in VENUES {
            if let Some(quote) = self.fetch(isin, venue).await {
                return Some(quote);
            }
        }
        None
    }
}

fn build_client() -> reqwest::Result<Client> {
    let redirects = redirect::Policy::custom(|attempt| {
        if follows_redirect(attempt.previous(), attempt.url()) {
            attempt.follow()
        } else {
            attempt.stop()
        }
    });
    Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .redirect(redirects)
        .referer(false)
        // Like the Kotlin client, ignore proxy environment variables.
        .no_proxy()
        .build()
}

/// Redirects are followed within the limit, but never from HTTPS down to plain HTTP.
fn follows_redirect(previous: &[Url], next: &Url) -> bool {
    let downgrade =
        previous.last().is_some_and(|url| url.scheme() == "https") && next.scheme() != "https";
    previous.len() < MAX_REQUESTS && !downgrade
}

#[cfg(test)]
mod tests;
