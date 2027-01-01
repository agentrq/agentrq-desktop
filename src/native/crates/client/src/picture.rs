// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

//! Pictures may be hosted by the signed-in server or a public image host.
//! A redirect away from the server permanently loses access to the session.
use crate::api::Api;
use reqwest::header::{ACCEPT, LOCATION};
use std::time::Duration;
use url::Url;

const MAX_BYTES: usize = 4 * 1024 * 1024;

impl Api {
    /// Fetch a profile image, returning no image on rejection, timeout or transfer failure.
    pub async fn picture(&self, source: &str) -> Option<Vec<u8>> {
        tokio::time::timeout(Duration::from_secs(8), self.fetch_picture(source))
            .await
            .ok()?
    }

    async fn fetch_picture(&self, source: &str) -> Option<Vec<u8>> {
        if source.trim().is_empty() || source.len() > 8192 {
            return None;
        }
        let server = Url::parse(self.server()).ok()?;
        let mut url = server.join(source).ok()?;
        let mut signed = true;
        let public = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .ok()?;
        for _ in 0..=4 {
            signed &= url.origin() == server.origin();
            if !url.username().is_empty()
                || url.password().is_some()
                || !(url.scheme() == "https"
                    || url.scheme() == "http"
                        && (signed || cfg!(test) && url.host_str() == Some("127.0.0.1")))
            {
                return None;
            }
            if signed {
                self.wait_for_limit().await;
            }
            let http = if signed { &self.http } else { &public };
            let mut response = http
                .get(url.clone())
                .header(ACCEPT, "image/webp,image/png,image/jpeg,image/gif")
                .send()
                .await
                .ok()?;
            if signed && response.status().as_u16() == 429 {
                self.limited(
                    response
                        .headers()
                        .get("retry-after")
                        .and_then(|v| v.to_str().ok()),
                )
                .await;
                return None;
            }
            if response.status().is_redirection() {
                url = url
                    .join(response.headers().get(LOCATION)?.to_str().ok()?)
                    .ok()?;
                continue;
            }
            if !response.status().is_success()
                || response
                    .content_length()
                    .is_some_and(|n| n > MAX_BYTES as u64)
            {
                return None;
            }
            let mut data = Vec::new();
            while let Some(chunk) = response.chunk().await.ok()? {
                if chunk.len() > MAX_BYTES - data.len() {
                    return None;
                }
                data.extend_from_slice(&chunk);
            }
            return (!data.is_empty()).then_some(data);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_server::{Step, TestServer, reply, send};

    #[tokio::test]
    async fn picture_session_is_scoped_even_across_redirects() {
        let other =
            TestServer::start(|_| reply("200 OK", &["content-type: image/webp"], "public")).await;
        let location = format!("Location: {}/avatar", other.url);
        let home = TestServer::start(move |r| match r.target.as_str() {
            "/login" => reply("200 OK", &["Set-Cookie: at=private; Path=/"], "ok"),
            "/self" => reply("302 Found", &["Location: /photo"], ""),
            "/public" => reply("302 Found", &[&location], ""),
            "/photo" => reply("200 OK", &["content-type: image/jpeg"], "private"),
            "/loop" => reply("302 Found", &["Location: /loop"], ""),
            "/huge" => vec![send("HTTP/1.1 200 OK\r\ncontent-length: 99999999\r\n\r\n")],
            "/stream" => vec![
                send("HTTP/1.1 200 OK\r\nconnection: close\r\n\r\n"),
                Step::Send(vec![7; MAX_BYTES + 1]),
            ],
            "/slow" => vec![Step::Wait(10000)],
            _ => reply("404 Not Found", &[], "gone"),
        })
        .await;
        let api = Api::new(&home.url).unwrap();
        api.http
            .get(format!("{}/login", home.url))
            .send()
            .await
            .unwrap();
        assert_eq!(api.picture("/self").await.unwrap(), b"private");
        assert_eq!(
            home.requests().last().unwrap().header("cookie"),
            Some("at=private")
        );
        assert_eq!(api.picture("/public").await.unwrap(), b"public");
        for header in ["cookie", "authorization", "referer"] {
            assert_eq!(other.requests()[0].header(header), None);
        }
        for path in [
            "/missing",
            "/loop",
            "/huge",
            "/stream",
            "file:///tmp/a",
            "https://x:y@host",
            "http://example.invalid/a",
            "",
        ] {
            assert!(api.picture(path).await.is_none(), "{path}");
        }
        assert!(api.picture("/slow").await.is_none());
    }
}
