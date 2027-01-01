// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

use super::*;
use std::cell::{Cell, RefCell};

const SERVER: &str = "http://localhost:3000";

fn proto(server: &str) -> AppProtocol<impl Fn() -> String> {
    let server = server.to_string();
    AppProtocol::new(move || server.clone(), "")
}

fn dev_proto() -> AppProtocol<impl Fn() -> String> {
    dev_proto_at("http://localhost:5174")
}

fn dev_proto_at(dev_server_url: &str) -> AppProtocol<impl Fn() -> String> {
    AppProtocol::new(|| SERVER.to_string(), dev_server_url)
}

fn plan_with(probe: &Probe, raw: &str) -> StaticOutcome {
    plan_static_request(raw, &|path| probe.exists(path))
}

fn headers_counted(serve: &StaticServe, calls: &Cell<u32>) -> HeaderList {
    serve.headers(&|| counted(calls))
}

fn dev_headers_counted(
    upstream: Vec<(&'static str, &'static str)>,
    calls: &Cell<u32>,
) -> HeaderList {
    dev_response_headers(upstream, &|| counted(calls))
}

fn opts(dev: bool, dev_server_url: &str, server_url: &str) -> CspOptions {
    CspOptions {
        dev,
        dev_server_url: dev_server_url.to_string(),
        server_url: server_url.to_string(),
    }
}

fn directive(csp: &str, name: &str) -> String {
    csp.split("; ")
        .find(|d| d.starts_with(name))
        .unwrap()
        .to_string()
}

/// A filesystem that says everything exists and remembers what it was asked.
#[derive(Default)]
struct Probe {
    asked: Cell<u32>,
    paths: RefCell<Vec<String>>,
}

impl Probe {
    fn exists(&self, path: &str) -> bool {
        self.asked.set(self.asked.get() + 1);
        self.paths.borrow_mut().push(path.to_string());
        true
    }
}

/// A policy builder that counts how often it was asked.
fn counted(calls: &Cell<u32>) -> String {
    calls.set(calls.get() + 1);
    "policy".to_string()
}

fn pairs(list: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    list.to_vec()
}

fn names(headers: &HeaderList) -> Vec<&str> {
    headers.iter().map(|(name, _)| name.as_str()).collect()
}

fn get<'a>(headers: &'a HeaderList, name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

// isProxyPath

#[test]
fn forwards_the_api_mcp_and_well_known_prefixes() {
    assert!(is_proxy_path("/api/v1/workspaces"));
    assert!(is_proxy_path("/.well-known/oauth-authorization-server"));
}

#[test]
fn matches_mcp_both_bare_and_with_a_workspace_segment() {
    // The backend registers /mcp without a trailing slash, so both forms route.
    assert!(is_proxy_path("/mcp"));
    assert!(is_proxy_path("/mcp/workspace"));
}

#[test]
fn leaves_renderer_routes_alone() {
    assert!(!is_proxy_path("/"));
    assert!(!is_proxy_path("/workspaces/abc/board"));
    assert!(!is_proxy_path("/assets/index-abc123.js"));
}

#[test]
fn does_not_forward_a_route_that_merely_starts_with_the_word_api() {
    // '/api/' carries its slash precisely so this stays a renderer route.
    assert!(!is_proxy_path("/apiary"));
}

#[test]
fn exposes_the_prefixes_it_uses() {
    assert_eq!(PROXY_PREFIXES, ["/api/", "/mcp", "/.well-known/"]);
}

// planStatic

#[test]
fn serves_index_html_at_the_root() {
    assert_eq!(plan_static("/", false), StaticPlan::Index);
    assert_eq!(plan_static("", false), StaticPlan::Index);
}

#[test]
fn serves_a_file_that_exists() {
    assert_eq!(
        plan_static("/assets/app.js", true),
        StaticPlan::File {
            path: "/assets/app.js".to_string()
        }
    );
}

#[test]
fn four_oh_fours_a_missing_asset_rather_than_handing_back_the_spa() {
    // Returning index.html for a missing .js would make the browser parse
    // HTML as a script.
    assert_eq!(
        plan_static("/assets/missing.js", false),
        StaticPlan::NotFound
    );
    assert_eq!(plan_static("/favicon.ico", false), StaticPlan::NotFound);
}

#[test]
fn falls_back_to_index_html_for_spa_routes() {
    assert_eq!(
        plan_static("/workspaces/abc/board", false),
        StaticPlan::Index
    );
    assert_eq!(plan_static("/tasks/all", false), StaticPlan::Index);
}

#[test]
fn treats_html_as_a_route_not_an_asset() {
    assert_eq!(plan_static("/anything.html", false), StaticPlan::Index);
}

#[test]
fn ignores_a_dot_that_belongs_to_a_directory_segment() {
    // The dot is before the last slash, so this has no extension.
    assert_eq!(plan_static("/v1.2/board", false), StaticPlan::Index);
}

#[test]
fn a_path_with_no_slash_is_judged_by_its_dot() {
    assert_eq!(plan_static("app.js", false), StaticPlan::NotFound);
    assert_eq!(plan_static("route", false), StaticPlan::Index);
}

// isSafeAssetPath

#[test]
fn accepts_ordinary_asset_paths() {
    assert!(is_safe_asset_path("/assets/index.js"));
    assert!(is_safe_asset_path("/a..b/c"));
}

#[test]
fn rejects_traversal_and_null_bytes() {
    assert!(!is_safe_asset_path("/../../etc/passwd"));
    assert!(!is_safe_asset_path("/assets/\0.js"));
}

#[test]
fn exports_decode_asset_path_which_reports_malformed_escapes_as_none() {
    assert_eq!(
        decode_asset_path("/assets/my%20file.js").as_deref(),
        Some("/assets/my file.js")
    );
    assert_eq!(decode_asset_path("/assets/%zz.js"), None);
}

// filterRequestHeaders

#[test]
fn drops_headers_that_describe_the_app_origin() {
    let out = filter_request_headers(pairs(&[
        ("origin", "app://agentrq"),
        ("referer", "app://agentrq/login"),
        ("host", "agentrq"),
        ("content-length", "12"),
        ("content-type", "application/json"),
        ("accept", "text/event-stream"),
    ]));
    assert_eq!(get(&out, "origin"), None);
    assert_eq!(get(&out, "referer"), None);
    assert_eq!(get(&out, "host"), None);
    assert_eq!(get(&out, "content-length"), None);
    assert_eq!(get(&out, "content-type"), Some("application/json"));
    assert_eq!(get(&out, "accept"), Some("text/event-stream"));
}

#[test]
fn matches_header_names_in_any_case_and_keeps_order_and_repeats() {
    let out = filter_request_headers(pairs(&[
        ("Origin", "app://agentrq"),
        ("X-One", "1"),
        ("x-one", "2"),
        ("HOST", "agentrq"),
    ]));
    assert_eq!(
        out,
        [
            ("x-one".to_string(), "1".to_string()),
            ("x-one".to_string(), "2".to_string())
        ]
    );
}

// filterResponseHeaders

#[test]
fn withholds_set_cookie_from_the_renderer() {
    // The cookie belongs to the main-process jar; the renderer must not fork it.
    let out = filter_response_headers(pairs(&[("set-cookie", "at=secret; HttpOnly")]));
    assert_eq!(get(&out, "set-cookie"), None);
}

#[test]
fn drops_encoding_and_length_which_no_longer_describe_the_body() {
    let out = filter_response_headers(pairs(&[
        ("content-encoding", "gzip"),
        ("content-length", "4096"),
        ("content-type", "application/json"),
    ]));
    assert_eq!(get(&out, "content-encoding"), None);
    assert_eq!(get(&out, "content-length"), None);
    assert_eq!(get(&out, "content-type"), Some("application/json"));
}

#[test]
fn drops_cors_headers_that_are_meaningless_once_same_origin() {
    let out = filter_response_headers(pairs(&[
        ("access-control-allow-origin", "*"),
        ("access-control-allow-credentials", "true"),
        ("access-control-allow-headers", "Origin"),
        ("access-control-allow-methods", "GET"),
        ("access-control-expose-headers", "mcp-session-id"),
        ("cache-control", "no-cache"),
    ]));
    assert_eq!(names(&out), ["cache-control"]);
}

#[test]
fn drops_hop_by_hop_headers_both_ways() {
    let hop = [
        ("Connection", "keep-alive, X-Conn-Only"),
        ("keep-alive", "timeout=5"),
        ("te", "trailers"),
        ("trailer", "x-sum"),
        ("transfer-encoding", "chunked"),
        ("upgrade", "websocket"),
        ("proxy-authorization", "Basic x"),
        ("Proxy-Authenticate", "Basic"),
        ("x-conn-only", "1"),
        ("x-kept", "1"),
    ];
    assert_eq!(names(&filter_request_headers(pairs(&hop))), ["x-kept"]);
    assert_eq!(names(&filter_response_headers(pairs(&hop))), ["x-kept"]);
}

// proxiedResponseHeaders

#[test]
fn sandboxes_every_forwarded_response_in_place_of_the_servers_own_policy() {
    let out = proxied_response_headers(pairs(&[
        ("content-type", "text/html;pdf"),
        ("content-security-policy", "default-src *"),
        ("X-Content-Type-Options", "sniff"),
        ("set-cookie", "at=1"),
    ]));
    assert_eq!(
        out,
        [
            ("content-type".to_string(), "text/html;pdf".to_string()),
            ("x-content-type-options".to_string(), "nosniff".to_string()),
            (
                "content-security-policy".to_string(),
                "sandbox; default-src 'none'".to_string()
            ),
        ]
    );
}

#[test]
fn leaves_a_real_pdf_unsandboxed_so_the_preview_can_show_it() {
    for pdf in ["application/pdf", "Application/PDF; charset=binary"] {
        let out = proxied_response_headers(pairs(&[
            ("Content-Type", pdf),
            ("content-security-policy", "default-src *"),
        ]));
        assert_eq!(
            out,
            [
                ("content-type".to_string(), pdf.to_string()),
                ("x-content-type-options".to_string(), "nosniff".to_string()),
            ],
            "{pdf}"
        );
    }
    for not_pdf in ["text/html;pdf", "application/pdf+html", "application/x-pdf"] {
        let out = proxied_response_headers(pairs(&[("content-type", not_pdf)]));
        assert!(
            out.iter()
                .any(|(name, value)| name == "content-security-policy"
                    && value == "sandbox; default-src 'none'"),
            "{not_pdf}"
        );
    }
    let cached = attachment_hit_reply(b"%PDF".to_vec(), "application/pdf", "");
    assert!(cached
        .headers
        .iter()
        .all(|(name, _)| name != "content-security-policy"));
}

// buildCSP

#[test]
fn allows_wasm_and_blob_workers_for_the_speech_to_text_pipeline() {
    let csp = build_csp(&CspOptions::default());
    assert!(csp.contains("script-src 'self' 'wasm-unsafe-eval'"));
    assert!(csp.contains("worker-src 'self' blob:"));
    assert!(csp.contains("huggingface.co"));
}

#[test]
fn locks_down_navigation_and_embedding() {
    let csp = build_csp(&CspOptions::default());
    assert!(csp.contains("object-src 'none'"));
    assert!(csp.contains("frame-ancestors 'none'"));
    assert!(csp.contains("base-uri 'self'"));
    assert!(csp.contains("form-action 'self'"));
}

#[test]
fn does_not_permit_eval_or_inline_script_in_production() {
    let csp = build_csp(&opts(false, "", ""));
    assert!(!csp.contains("'unsafe-eval'"));
    assert!(!csp.contains("script-src 'self' 'unsafe-inline'"));
}

#[test]
fn allows_profile_photos_from_any_https_host() {
    // user.picture may be the server's bucket or any OAuth2 provider the
    // operator added, so a host list left the avatar broken (v0.16.0).
    for csp in [
        build_csp(&CspOptions::default()),
        build_csp(&opts(true, "http://localhost:5174", "")),
    ] {
        assert_eq!(
            directive(&csp, "img-src"),
            "img-src 'self' data: blob: https:"
        );
    }
}

#[test]
fn relaxes_only_in_dev_where_the_vite_client_needs_it() {
    let csp = build_csp(&opts(true, "http://localhost:5174", ""));
    assert!(csp.contains("'unsafe-eval'"));
    assert!(csp.contains("http://localhost:5174"));
    assert!(csp.contains("ws://localhost:*"));
}

#[test]
fn allows_a_websocket_to_the_configured_server() {
    let connect = directive(
        &build_csp(&opts(false, "", "https://agentrq.example")),
        "connect-src",
    );
    assert!(connect.contains("wss://agentrq.example"));
}

#[test]
fn allows_one_in_dev_too_without_dropping_the_vite_client() {
    let connect = directive(
        &build_csp(&opts(
            true,
            "http://localhost:5174",
            "http://localhost:3000",
        )),
        "connect-src",
    );
    assert!(connect.contains("ws://localhost:3000"));
    assert!(connect.contains("ws://localhost:*"));
    assert!(connect.contains("http://localhost:5174"));
}

#[test]
fn does_not_also_allow_ordinary_requests_to_the_server() {
    let connect = directive(
        &build_csp(&opts(false, "", "https://agentrq.example")),
        "connect-src",
    );
    assert!(!connect.contains("https://agentrq.example"));
}

#[test]
fn is_still_a_well_formed_policy_with_no_server_configured() {
    for server_url in ["", "not a url", "ftp://nope/"] {
        let csp = build_csp(&opts(false, "", server_url));
        assert!(csp.contains("connect-src 'self'"));
        // A trailing or doubled separator is what a naive concatenation
        // leaves behind, and Chromium discards a directive it cannot parse.
        assert!(!csp.contains(";;") && !csp.contains("; ;"));
        assert!(!csp.trim_end().ends_with(';'));
        assert!(!csp.contains("  "));
    }
}

/// Strings produced by running the JS `buildCSP` on the same options, so
/// "identical" is checked byte for byte rather than by sampling directives.
/// The empty `devServerUrl` in dev leaves a double space, as the JS does.
#[test]
fn is_byte_identical_to_the_js_policy() {
    let golden = [
    (
        opts(false, "", ""),
        "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; font-src 'self' data:; connect-src 'self' https://huggingface.co https://*.hf.co https://cdn-lfs.huggingface.co https://cdn-lfs-us-1.huggingface.co; worker-src 'self' blob:; media-src 'self' blob:; object-src 'none'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'",
    ),
    (
        opts(false, "", "https://agentrq.example"),
        "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; font-src 'self' data:; connect-src 'self' https://huggingface.co https://*.hf.co https://cdn-lfs.huggingface.co https://cdn-lfs-us-1.huggingface.co wss://agentrq.example; worker-src 'self' blob:; media-src 'self' blob:; object-src 'none'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'",
    ),
    (
        opts(false, "", "http://localhost:3000"),
        "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; font-src 'self' data:; connect-src 'self' https://huggingface.co https://*.hf.co https://cdn-lfs.huggingface.co https://cdn-lfs-us-1.huggingface.co ws://localhost:3000; worker-src 'self' blob:; media-src 'self' blob:; object-src 'none'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'",
    ),
    (
        opts(true, "http://localhost:5174", ""),
        "default-src 'self'; script-src 'self' 'unsafe-inline' 'unsafe-eval' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; font-src 'self' data:; connect-src 'self' https://huggingface.co https://*.hf.co https://cdn-lfs.huggingface.co https://cdn-lfs-us-1.huggingface.co http://localhost:5174 ws://localhost:* ws://127.0.0.1:*; worker-src 'self' blob:; media-src 'self' blob:; object-src 'none'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'",
    ),
    (
        opts(true, "http://localhost:5174", "http://localhost:3000"),
        "default-src 'self'; script-src 'self' 'unsafe-inline' 'unsafe-eval' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; font-src 'self' data:; connect-src 'self' https://huggingface.co https://*.hf.co https://cdn-lfs.huggingface.co https://cdn-lfs-us-1.huggingface.co http://localhost:5174 ws://localhost:* ws://127.0.0.1:* ws://localhost:3000; worker-src 'self' blob:; media-src 'self' blob:; object-src 'none'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'",
    ),
    (
        opts(true, "", ""),
        "default-src 'self'; script-src 'self' 'unsafe-inline' 'unsafe-eval' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; font-src 'self' data:; connect-src 'self' https://huggingface.co https://*.hf.co https://cdn-lfs.huggingface.co https://cdn-lfs-us-1.huggingface.co  ws://localhost:* ws://127.0.0.1:*; worker-src 'self' blob:; media-src 'self' blob:; object-src 'none'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'",
    ),
    (
        opts(true, "", "https://a.example:8443/x"),
        "default-src 'self'; script-src 'self' 'unsafe-inline' 'unsafe-eval' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; font-src 'self' data:; connect-src 'self' https://huggingface.co https://*.hf.co https://cdn-lfs.huggingface.co https://cdn-lfs-us-1.huggingface.co  ws://localhost:* ws://127.0.0.1:* wss://a.example:8443; worker-src 'self' blob:; media-src 'self' blob:; object-src 'none'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'",
    ),
    (
        opts(false, "", "ftp://nope/"),
        "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; font-src 'self' data:; connect-src 'self' https://huggingface.co https://*.hf.co https://cdn-lfs.huggingface.co https://cdn-lfs-us-1.huggingface.co; worker-src 'self' blob:; media-src 'self' blob:; object-src 'none'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'",
    ),
    ];
    for (options, expected) in golden {
        assert_eq!(build_csp(&options), expected, "{options:?}");
    }
}

// webSocketOrigin

#[test]
fn is_the_ws_form_of_the_server_origin_and_nothing_else_from_the_url() {
    assert_eq!(
        web_socket_origin("https://agentrq.example/base/path?q=1"),
        "wss://agentrq.example"
    );
    assert_eq!(
        web_socket_origin("http://localhost:3000/"),
        "ws://localhost:3000"
    );
    // The port is part of the origin, and dropping it addresses a different
    // server that is usually not there at all.
    assert_eq!(
        web_socket_origin("https://agentrq.example:8443"),
        "wss://agentrq.example:8443"
    );
}

#[test]
fn answers_nothing_for_anything_that_is_not_a_server_address() {
    // Half-typed input from the connection screen reaches this, and a broken
    // source makes Chromium reject the whole directive.
    for bad in [
        "",
        "not a url",
        "ftp://files/",
        "app://bundle/index.html",
        "https://",
        "https://exa mple.com",
    ] {
        assert_eq!(web_socket_origin(bad), "", "{bad}");
    }
}

#[test]
fn normalises_the_host_as_the_js_url_does() {
    // Checked against `new URL(...).host` in Node.
    assert_eq!(web_socket_origin("https://a.com:443"), "wss://a.com");
    assert_eq!(web_socket_origin("http://a.com:80/x"), "ws://a.com");
    assert_eq!(web_socket_origin("https://[::1]:8443/"), "wss://[::1]:8443");
    assert_eq!(web_socket_origin("HTTPS://Ex.COM"), "wss://ex.com");
    assert_eq!(web_socket_origin("https://user:pw@h.com/"), "wss://h.com");
    assert_eq!(
        web_socket_origin("http://xn--e1afmkfd.com"),
        "ws://xn--e1afmkfd.com"
    );
    assert_eq!(web_socket_origin("https:///x"), "wss://x");
}

// mimeTypeFor

#[test]
fn maps_the_types_the_renderer_bundle_actually_emits() {
    assert_eq!(mime_type_for("/index.html"), "text/html; charset=utf-8");
    assert_eq!(
        mime_type_for("/assets/app.js"),
        "text/javascript; charset=utf-8"
    );
    assert_eq!(
        mime_type_for("/assets/app.mjs"),
        "text/javascript; charset=utf-8"
    );
    assert_eq!(mime_type_for("/assets/app.css"), "text/css; charset=utf-8");
    assert_eq!(mime_type_for("/model.wasm"), "application/wasm");
    assert_eq!(mime_type_for("/inter.woff2"), "font/woff2");
    assert_eq!(mime_type_for("/FAVICON.SVG"), "image/svg+xml");
}

#[test]
fn falls_back_to_octet_stream_when_there_is_no_usable_extension() {
    assert_eq!(mime_type_for("/noextension"), "application/octet-stream");
    assert_eq!(mime_type_for("/v1.2/board"), "application/octet-stream");
    assert_eq!(mime_type_for("/archive.zip"), "application/octet-stream");
}

#[test]
fn maps_every_extension_the_js_table_lists() {
    for (path, mime) in [
        ("/a.json", "application/json; charset=utf-8"),
        ("/a.map", "application/json; charset=utf-8"),
        ("/a.png", "image/png"),
        ("/a.jpg", "image/jpeg"),
        ("/a.jpeg", "image/jpeg"),
        ("/a.gif", "image/gif"),
        ("/a.webp", "image/webp"),
        ("/a.ico", "image/x-icon"),
        ("/a.woff", "font/woff"),
        ("/a.ttf", "font/ttf"),
        ("/a.txt", "text/plain; charset=utf-8"),
    ] {
        assert_eq!(mime_type_for(path), mime, "{path}");
    }
    assert_eq!(mime_type_for("noslash.css"), "text/css; charset=utf-8");
}

// the served policy

/// The index page's policy, with whatever server the shell currently reports.
fn index_policy(protocol: &AppProtocol<impl Fn() -> String>) -> String {
    let serve = plan_static_request("/", &|_| false)
        .serve()
        .expect("served");
    get(
        &serve.headers(&|| protocol.csp()),
        "content-security-policy",
    )
    .unwrap()
    .to_string()
}

#[test]
fn names_the_configured_server_so_the_terminal_socket_can_be_opened() {
    assert!(index_policy(&proto("https://agentrq.example")).contains("wss://agentrq.example"));
}

// Built per request rather than at startup, because the server is not fixed:
// switching profile or answering the connection screen changes it, and a
// policy captured once would still name the previous server.
#[test]
fn follows_the_server_changing_under_a_running_app() {
    let server = RefCell::new("https://first.example".to_string());
    let protocol = AppProtocol::new(|| server.borrow().clone(), "");

    assert!(index_policy(&protocol).contains("wss://first.example"));

    *server.borrow_mut() = "https://second.example".to_string();
    let after = index_policy(&protocol);
    assert!(after.contains("wss://second.example"));
    assert!(!after.contains("first.example"));
}

#[test]
fn serves_a_valid_policy_before_any_server_is_configured() {
    let csp = index_policy(&proto(""));
    assert!(csp.contains("connect-src 'self'"));
    assert!(!csp.contains(";;") && !csp.contains("; ;"));
}

// proxying

#[test]
fn forwards_an_api_request_to_the_configured_server_preserving_the_query() {
    assert_eq!(
        proto(SERVER).proxy_target("/api/v1/tasks", "?limit=10&offset=20"),
        Ok("http://localhost:3000/api/v1/tasks?limit=10&offset=20".to_string())
    );
    assert_eq!(
        proto(SERVER).proxy_target("/api/v1/auth/user", ""),
        Ok("http://localhost:3000/api/v1/auth/user".to_string())
    );
}

#[test]
fn resolves_against_the_server_origin_whatever_path_it_was_saved_with() {
    // `new URL("/api/…", "https://h.example/base/")` replaces the path.
    assert_eq!(
        proto("https://h.example/base/").proxy_target("/api/v1/tasks", ""),
        Ok("https://h.example/api/v1/tasks".to_string())
    );
}

#[test]
fn sends_no_body_for_get_and_head() {
    assert!(!sends_body("GET", true));
    assert!(!sends_body("head", true));
    assert!(!sends_body("Head", true));
}

#[test]
fn sends_a_body_for_any_other_method_that_has_one() {
    assert!(sends_body("POST", true));
    assert!(sends_body("put", true));
    assert!(sends_body("DELETE", true));
}

#[test]
fn omits_the_body_when_a_post_carries_none() {
    assert!(!sends_body("POST", false));
}

#[test]
fn reports_503_when_no_server_has_been_configured_yet() {
    // First run, before the connection screen is answered: there is nowhere
    // to forward to, and failing the load would surface as an opaque error.
    let error = proto("").proxy_target("/api/v1/auth/user", "").unwrap_err();
    assert_eq!(error, ProxyError::NoServer);

    let reply = proxy_error_reply(&error);
    assert_eq!(reply.status, 503);
    assert_eq!(reply.body, r#"{"error":"No AgentRQ server is configured"}"#);
    assert_eq!(reply.header("content-type"), Some("application/json"));
}

#[test]
fn reports_an_unreachable_server_as_502_instead_of_failing() {
    let reply = proxy_error_reply(&ProxyError::Unreachable("ECONNREFUSED".to_string()));
    assert_eq!(reply.status, 502);
    assert_eq!(
        reply.body,
        r#"{"error":"Cannot reach the AgentRQ server","detail":"ECONNREFUSED"}"#
    );
}

#[test]
fn carries_whatever_the_failure_said_as_the_detail() {
    // The JS survives a thrown string that is not an Error; here the detail
    // is a message and is escaped as JSON.
    let reply = proxy_error_reply(&ProxyError::Unreachable("socket \"hang\" up\n".to_string()));
    let parsed: serde_json::Value = serde_json::from_str(&reply.body).unwrap();
    assert_eq!(parsed["detail"], "socket \"hang\" up\n");
    assert_eq!(parsed["error"], "Cannot reach the AgentRQ server");
}

#[test]
fn answers_504_rather_than_hanging_when_the_response_never_arrives() {
    let reply = proxy_error_reply(&ProxyError::Timeout);
    assert_eq!(reply.status, 504);
    assert_eq!(
        reply.body,
        r#"{"error":"The AgentRQ server did not respond in time"}"#
    );
}

#[test]
fn answers_504_for_a_body_that_stalls_and_502_for_one_too_large() {
    let stalled = proxy_error_reply(&ProxyError::Stalled);
    assert_eq!(stalled.status, 504);
    assert_eq!(
        stalled.body,
        r#"{"error":"The AgentRQ server stopped sending its response"}"#
    );
    let large = proxy_error_reply(&ProxyError::TooLarge);
    assert_eq!(large.status, 502);
    assert_eq!(
        large.body,
        r#"{"error":"The AgentRQ server's response is too large"}"#
    );
    assert_eq!(PROXY_IDLE_TIMEOUT_MS, 30_000);
    assert_eq!(MAX_PROXIED_BODY_BYTES, 128 * 1024 * 1024);
}

#[test]
fn says_why_a_dev_request_failed() {
    let say = |error| dev_failure_message(&error);
    assert_eq!(say(ProxyError::Unreachable("refused".into())), "refused");
    assert_eq!(
        say(ProxyError::Timeout),
        "no response headers after 30000ms"
    );
    assert_eq!(say(ProxyError::Stalled), "no data for 30000ms");
    assert_eq!(say(ProxyError::TooLarge), "over 134217728 bytes");
}

#[test]
fn bounds_a_forwarded_request_at_thirty_seconds_by_default() {
    assert_eq!(PROXY_TIMEOUT_MS, 30000);
    assert_eq!(proto(SERVER).timeout_ms(false), 30000);
}

#[test]
fn gives_a_request_carrying_a_body_the_longer_upload_budget() {
    // The server cannot send headers until it has read the upload, so the
    // transfer is inside the window.
    let protocol = proto(SERVER).with_timeouts(Timeouts {
        proxy_ms: 5,
        upload_ms: 20000,
    });
    assert_eq!(protocol.timeout_ms(true), 20000);
    assert_eq!(protocol.timeout_ms(false), 5);
}

#[test]
fn still_bounds_an_upload_rather_than_waiting_on_it_forever() {
    let protocol = proto(SERVER).with_timeouts(Timeouts {
        proxy_ms: 60000,
        upload_ms: 5,
    });
    assert_eq!(protocol.timeout_ms(true), 5);
}

#[test]
fn allows_two_minutes_for_an_upload_by_default() {
    assert_eq!(UPLOAD_TIMEOUT_MS, 120000);
    assert_eq!(proto(SERVER).timeout_ms(true), 120000);
}

#[test]
fn answers_a_server_that_is_not_a_url_instead_of_failing_the_handler() {
    // The JS throws out of the handler here, which is the freeze.
    for base in ["not a url", "mailto:someone@example.com"] {
        let error = proto(base).proxy_target("/api/v1/tasks", "").unwrap_err();
        assert_eq!(
            error,
            ProxyError::Unreachable("invalid server URL".to_string())
        );
        assert_eq!(proxy_error_reply(&error).status, 502);
    }
}

// bundled assets

fn serve(raw: &str, exists: bool) -> StaticOutcome {
    plan_static_request(raw, &|_| exists)
}

#[test]
fn serves_index_html_at_the_root_with_a_csp_and_no_caching() {
    let serve = serve("/", false).serve().expect("served");
    assert_eq!(serve.file_path, "/index.html");
    let headers = serve.headers(&|| proto(SERVER).csp());
    let calls = Cell::new(0);
    headers_counted(&serve, &calls);
    assert_eq!(calls.get(), 1);
    assert_eq!(
        get(&headers, "content-type"),
        Some("text/html; charset=utf-8")
    );
    assert!(get(&headers, "content-security-policy")
        .unwrap()
        .contains("default-src 'self'"));
    assert_eq!(get(&headers, "cache-control"), Some("no-store"));
}

#[test]
fn serves_an_existing_asset_with_its_own_type_and_no_csp_header() {
    let serve = serve("/assets/app.css", true).serve().expect("served");
    assert_eq!(serve.file_path, "/assets/app.css");
    // The policy is built for the entry only, never for an asset.
    let calls = Cell::new(0);
    let headers = headers_counted(&serve, &calls);
    assert_eq!(calls.get(), 0);
    assert_eq!(
        get(&headers, "content-type"),
        Some("text/css; charset=utf-8")
    );
    assert_eq!(get(&headers, "content-security-policy"), None);
    assert_eq!(get(&headers, "cache-control"), None);
}

#[test]
fn falls_back_to_index_html_for_a_deep_spa_route() {
    let serve = serve("/workspaces/0Zzh/tasks/0hua", false)
        .serve()
        .expect("served");
    assert_eq!(serve.file_path, "/index.html");
    assert!(serve.index);
}

#[test]
fn four_oh_fours_a_missing_asset() {
    assert_eq!(StaticOutcome::NotFound.serve(), None);
    assert_eq!(StaticOutcome::Forbidden.serve(), None);
    assert_eq!(serve("/assets/gone.js", false), StaticOutcome::NotFound);
    assert_eq!(not_found_reply().status, 404);
    assert_eq!(not_found_reply().body, "Not Found");
}

#[test]
fn refuses_a_path_that_decodes_to_a_null_byte() {
    // %00 is one of the few sequences that survives URL parsing intact, so
    // it only becomes dangerous at the point the path is decoded.
    let probe = Probe::default();
    let outcome = plan_with(&probe, "/assets/%00.js");
    assert_eq!(outcome, StaticOutcome::Forbidden);
    assert_eq!(
        probe.asked.get(),
        0,
        "nothing is looked up for a refused path"
    );
    assert_eq!(forbidden_reply().status, 403);
    assert_eq!(forbidden_reply().body, "Forbidden");
}

#[test]
fn refuses_encoded_traversal_which_a_tauri_request_does_not_collapse() {
    // A WHATWG `URL` collapses `%2e%2e` before the handler sees it (the JS
    // case is "never sees encoded traversal"). A Tauri request path is not
    // normalised, so here the guard is the primary control.
    assert_eq!(
        serve("/%2e%2e/%2e%2e/etc/passwd", true),
        StaticOutcome::Forbidden
    );
    assert_eq!(
        serve("/assets/..%2f..%2fsecret", true),
        StaticOutcome::Forbidden
    );
    assert_eq!(serve("/../etc/passwd", true), StaticOutcome::Forbidden);
}

#[test]
fn refuses_backslash_double_slash_drive_letter_and_unc_paths() {
    for raw in [
        "/..%5c..%5cboot",
        "/..%5C..%5Cboot",
        "/..\\..\\boot",
        "/assets/a%5cb.js",
        "/%2f%2fetc%2fpasswd",
        "//etc/passwd",
        "/assets//x.js",
        "/C:/Windows/win",
        "/C%3a/Windows/win",
        "/%5c%5c%3f%5cC%3a%5cx",
        "/%5c%5cserver%5cshare",
        "/assets/a%00b.js",
        "/%252e%252e/%252e%252e/etc/passwd",
        "/assets/%252e%252e%255csecret",
        "/assets/%25252e%25252e/x",
        "/assets/./x.js",
        "/assets/.%2e/x.js",
        "/assets/.\tx",
    ] {
        assert_eq!(serve(raw, true), StaticOutcome::Forbidden, "{raw}");
    }
}

/// The review's table: one malformed escape after a `%2e%2e` must not hide it
/// from `traverses`, because the URL parser collapses the dots anyway.
const MALFORMED_WITH_DOTS: [&str; 7] = [
    "/api/%2e%2e/healthz%zz",
    "/api/%2e%2e/storage/x%",
    "/api/%2E%2e/storage/x%4",
    "/api/.%2e/healthz%zz",
    "/api/%2e%2e/%2e%2e/etc/passwd%c0",
    "/mcp/%2e%2e/oauth/authorize%ff",
    "/.well-known/%2e%2e/healthz%zz",
];

#[test]
fn a_malformed_escape_cannot_hide_a_dot_segment() {
    for path in MALFORMED_WITH_DOTS {
        assert!(traverses(path), "{path}");
        for dev in [false, true] {
            assert_eq!(route(path, dev), Route::Forbidden, "{path}");
        }
        assert_eq!(
            proto("https://srv.example:8443/base").proxy_target(path, "?q=1"),
            Err(ProxyError::Forbidden),
            "{path}"
        );
        assert_eq!(
            dev_proto().dev_target(path, "?q=1"),
            Err("Invalid URL".to_string()),
            "{path}"
        );
    }
}

#[test]
fn the_parsed_path_must_keep_the_shape_it_was_given() {
    let base = "https://srv.example:8443/base";
    // The allow-list is asked about the parsed path.
    assert_eq!(
        join_target(base, "/api/x", "", &|path| path == "/api/x"),
        Ok("https://srv.example:8443/api/x".to_string())
    );
    assert_eq!(
        join_target(base, "/api/x", "", &|_| false),
        Err(ProxyError::Forbidden)
    );
    // A path with no leading slash gains one, which is not a changed shape.
    assert_eq!(
        join_target(base, "api/x", "", &|_| true),
        Ok("https://srv.example:8443/api/x".to_string())
    );
}

#[test]
fn refuses_windows_device_names_and_trailing_dots_and_spaces() {
    for raw in [
        "/con",
        "/CON",
        "/assets/aux.js",
        "/COM1.txt",
        "/x/lpt9",
        "/x/nul.tar.gz",
        "/x/..%20",
        "/x/a%20",
        "/x/a.",
        "/x/con%20.js",
    ] {
        assert_eq!(serve(raw, true), StaticOutcome::Forbidden, "{raw}");
    }
    for raw in [
        "/console.js",
        "/assets/com.js",
        "/assets/com10.js",
        "/assets/lpt0",
        "/assets/auxiliary",
        "/assets/a b.js",
    ] {
        assert!(serve(raw, true).serve().is_some(), "{raw}");
    }
    // Four bytes whose fourth starts inside a character.
    for raw in ["/skills/ab%C3%A9", "/x%E2%82%AC", "/abé"] {
        assert!(serve(raw, true).serve().is_some(), "{raw}");
    }
}

#[test]
fn serves_names_that_merely_look_unusual() {
    // A trailing slash, a dotted name, and a literal percent are fine.
    for raw in ["/assets/", "/assets/a.b.js", "/assets/100%25.js", "/"] {
        assert!(serve(raw, true).serve().is_some(), "{raw}");
    }
}

#[test]
fn accepts_the_empty_path_which_is_the_index() {
    assert!(is_safe_asset_path(""));
    assert!(serve("", true).serve().unwrap().index);
}

#[test]
fn hands_the_shell_a_root_relative_path() {
    let serve = serve("/assets/app.js", true).serve().unwrap();
    assert_eq!(serve.file_path, "/assets/app.js");
    assert_eq!(serve.relative_path(), "assets/app.js");
}

#[test]
fn normaliser_finds_traversal_at_every_decoding_level() {
    for path in [
        "/a/../b",
        "/a/./b",
        "/a/%2e%2e/b",
        "/a/%2E/b",
        "/a/..%5cb",
        "/a/..\\b",
        "/a/%252e%252e/b",
        "/a/%2525252e%2525252e/b",
        "/a/%00",
        "/a/.\tb",
        "/a/%0a",
    ] {
        assert!(traverses(path), "{path}");
    }
    for path in ["/a/b", "/a/.b/c.", "/a/...", "/a/%2561", "/a/100%25"] {
        assert!(!traverses(path), "{path}");
    }
    // A malformed escape is refused, deliberately: see `traverses`.
    for path in ["/a/%zz", "/a/100%", "/a/%c0", "/a/%4"] {
        assert!(traverses(path), "{path}");
    }
    for segment in [".", "%2e", "%2E", "..", ".%2e", "%2e.", "%2E%2e", ".%2E"] {
        assert!(is_dot_segment(segment), "{segment}");
        assert!(traverses(&format!("/a/{segment}/b")), "{segment}");
    }
    for segment in ["...", "%2e%2e%2e", "a.", ".a", "%2f", ""] {
        assert!(!is_dot_segment(segment), "{segment}");
    }
    assert!(traverses("/a/%252525252525252e%252525252525252e/b"));
}

#[test]
fn refuses_a_path_with_a_malformed_escape_sequence() {
    let probe = Probe::default();
    let outcome = plan_with(&probe, "/assets/%zz.js");
    assert_eq!(outcome, StaticOutcome::Forbidden);
    assert_eq!(probe.asked.get(), 0);
}

#[test]
fn decodes_the_path_before_looking_it_up_on_disk() {
    // Without decoding, this asset would be searched for under a literal '%20'.
    let probe = Probe::default();
    let outcome = plan_with(&probe, "/assets/my%20file.js");
    assert_eq!(*probe.paths.borrow(), ["/assets/my file.js"]);
    assert_eq!(
        outcome,
        StaticOutcome::Serve(StaticServe {
            file_path: "/assets/my file.js".to_string(),
            index: false
        })
    );
}

// The allow-list is checked on what the path means, not on its spelling.

const ESCAPES: [(&str, &str); 9] = [
    ("/api/../healthz", ""),
    ("/api/%2e%2e/storage/x", ""),
    ("/mcp/%2e%2e/%2e%2e/etc", ""),
    ("/mcp/../oauth/authorize", "?a=1"),
    ("/.well-known/../x", ""),
    ("/api/..%5chealthz", ""),
    ("/api/%252e%252e/x", ""),
    ("/api/./v1", ""),
    ("/api/v1/%2E%2E/%2E%2E/x", ""),
];

#[test]
fn refuses_every_dot_segment_before_routing_and_builds_no_url() {
    for dev in [false, true] {
        for (path, _) in ESCAPES {
            assert_eq!(route(path, dev), Route::Forbidden, "{path}");
        }
    }
    for (path, search) in ESCAPES {
        assert_eq!(
            proto(SERVER).proxy_target(path, search),
            Err(ProxyError::Forbidden),
            "{path}"
        );
        assert_eq!(
            dev_proto().dev_target(path, search),
            Err("Invalid URL".to_string()),
            "{path}"
        );
    }
    let reply = proxy_error_reply(&ProxyError::Forbidden);
    assert_eq!((reply.status, reply.body.as_str()), (403, "Forbidden"));
}

#[test]
fn a_forwarded_path_is_in_the_allow_list_and_keeps_the_base_origin() {
    let base = "https://srv.example:8443/base";
    let protocol = proto(base);
    assert_eq!(
        protocol.proxy_target("/api/v1/tasks", "?a=1&b=%2e"),
        Ok("https://srv.example:8443/api/v1/tasks?a=1&b=%2e".to_string())
    );
    // A name that merely contains dots, and an escaped slash, stay as sent.
    assert_eq!(
        protocol.proxy_target("/api/v1/a..b/%2Fc", ""),
        Ok("https://srv.example:8443/api/v1/a..b/%2Fc".to_string())
    );
    // Outside the allow-list there is no target, whichever way it is asked.
    for path in [
        "/healthz",
        "/storage/x",
        "/etc",
        "/apix",
        "//evil.example/api/",
    ] {
        assert_eq!(
            protocol.proxy_target(path, ""),
            Err(ProxyError::Forbidden),
            "{path}"
        );
    }
}

#[test]
fn a_double_slash_cannot_change_the_dev_target_host() {
    assert_eq!(
        dev_proto().dev_target("//evil.example/x", ""),
        Ok("http://localhost:5174//evil.example/x".to_string())
    );
}

#[test]
fn a_base_that_cannot_hold_a_path_is_unreachable() {
    assert_eq!(
        proto("mailto:a@b.example").proxy_target("/api/v1/x", ""),
        Err(ProxyError::Unreachable("invalid server URL".to_string()))
    );
}

#[test]
fn a_fragment_in_the_search_is_never_sent() {
    assert_eq!(
        proto(SERVER).proxy_target("/api/v1/x", "?a=1#frag"),
        Ok("http://localhost:3000/api/v1/x?a=1%23frag".to_string())
    );
}

#[test]
fn mcp_is_a_bare_prefix_so_a_longer_name_is_proxied_as_the_js_does() {
    assert!(is_proxy_path("/mcpx"));
    assert_eq!(route("/mcpx", false), Route::Proxy);
}

// attachments

#[test]
fn serves_from_the_store_only_a_proxied_get_of_an_attachment() {
    let path = "/api/v1/workspaces/w/tasks/t/attachments/a";
    assert!(serve_from_store("GET", path));
    assert!(!serve_from_store("POST", path));
    assert!(!serve_from_store("get", path));
    // The events stream and the task list are forwarded untouched.
    assert!(!serve_from_store(
        "GET",
        "/api/v1/workspaces/w/tasks/t/events"
    ));
    assert!(!serve_from_store("GET", "/api/v1/workspaces/w/tasks"));
    assert!(!serve_from_store(
        "GET",
        "/api/v1/workspaces/w/tasks//attachments/a"
    ));
    assert!(!serve_from_store(
        "GET",
        "/api/v1/workspaces/w/tasks/t/attachments/"
    ));
    // Not under a proxied prefix, so never the store's business.
    assert!(!serve_from_store("GET", "/x/tasks/a/attachments/b"));
    assert!(!serve_from_store("GET", "/api/../x/tasks/a/attachments/b"));
}

#[test]
fn replies_to_a_stored_attachment_with_its_type_and_disposition() {
    let reply = attachment_hit_reply(b"png".to_vec(), "image/png", "inline; filename=\"a.png\"");
    assert_eq!(reply.status, 200);
    assert_eq!(reply.body, b"png");
    assert_eq!(
        names(&reply.headers),
        [
            "content-type",
            "content-disposition",
            "x-content-type-options",
            "content-security-policy"
        ]
    );
    assert_eq!(get(&reply.headers, "content-type"), Some("image/png"));
    assert_eq!(
        get(&reply.headers, "content-disposition"),
        Some("inline; filename=\"a.png\"")
    );
}

#[test]
fn leaves_out_an_empty_disposition() {
    let reply = attachment_hit_reply(Vec::new(), "text/plain", "");
    assert_eq!(get(&reply.headers, "content-disposition"), None);
}

#[test]
fn sandboxes_a_stored_attachment_so_framed_html_cannot_run_as_the_app() {
    let reply = attachment_hit_reply(b"<script>".to_vec(), "text/html;pdf", "inline");
    assert_eq!(
        get(&reply.headers, "content-security-policy"),
        Some("sandbox; default-src 'none'")
    );
    assert_eq!(
        get(&reply.headers, "x-content-type-options"),
        Some("nosniff")
    );
}

#[test]
fn answers_502_when_the_body_cannot_be_read_to_the_end() {
    let reply = bad_gateway_reply();
    assert_eq!((reply.status, reply.body.as_str()), (502, "Bad Gateway"));
}

#[test]
fn stores_an_absent_disposition_as_empty() {
    assert_eq!(stored_content_disposition(None), "");
    assert_eq!(stored_content_disposition(Some("inline")), "inline");
}

// a host cannot inject into the policy

#[test]
fn gives_a_host_that_could_inject_a_directive_no_entry() {
    for url in [
        "http://a;script-src.evil/",
        "https://a,b.example/",
        "http://a'b.example:80/",
        "http://under_score.example/",
        "http://[::1;x]/",
    ] {
        assert_eq!(web_socket_origin(url), "", "{url}");
    }
    let csp = build_csp(&opts(false, "", "http://a;script-src.evil/"));
    assert!(!directive(&csp, "connect-src").contains(';'));
    assert!(!csp.contains("evil"));
}

#[test]
fn a_host_with_an_underscore_gets_no_entry() {
    // The CSP host grammar is alphanumerics and `-`, so a browser ignores a
    // source with `_`. The JS lists it all the same; a deliberate divergence.
    for url in ["http://my_host:3000", "http://agentrq_backend:3000"] {
        assert_eq!(web_socket_origin(url), "", "{url}");
    }
}

#[test]
fn still_lists_names_and_ipv6_literals() {
    assert_eq!(
        web_socket_origin("https://Srv-1.example:8443/x"),
        "wss://srv-1.example:8443"
    );
    assert_eq!(web_socket_origin("http://[::1]:8443"), "ws://[::1]:8443");
    assert_eq!(
        web_socket_origin("http://[::ffff:127.0.0.1]/"),
        "ws://[::ffff:7f00:1]"
    );
    assert_eq!(
        web_socket_origin("http://127.0.0.1:3000"),
        "ws://127.0.0.1:3000"
    );
}

// dev server mode

#[test]
fn sources_assets_from_vite_while_still_proxying_the_api() {
    let protocol = dev_proto();
    assert!(protocol.dev());
    assert_eq!(protocol.route("/src/main.js"), Route::DevServer);
    assert_eq!(
        protocol.dev_target("/src/main.js", ""),
        Ok("http://localhost:5174/src/main.js".to_string())
    );

    assert_eq!(protocol.route("/api/v1/auth/user"), Route::Proxy);
    assert_eq!(
        protocol.proxy_target("/api/v1/auth/user", ""),
        Ok("http://localhost:3000/api/v1/auth/user".to_string())
    );
}

#[test]
fn routes_to_disk_when_there_is_no_dev_server() {
    let protocol = proto(SERVER);
    assert!(!protocol.dev());
    assert_eq!(protocol.route("/src/main.js"), Route::Static);
    assert_eq!(protocol.route("/mcp/ws1"), Route::Proxy);
    assert_eq!(protocol.route("/.well-known/x"), Route::Proxy);
}

#[test]
fn applies_the_dev_csp_to_html_from_the_dev_server() {
    let headers = dev_response_headers(pairs(&[("content-type", "text/html")]), &|| {
        dev_proto().csp()
    });
    assert!(get(&headers, "content-security-policy")
        .unwrap()
        .contains("'unsafe-eval'"));

    let calls = Cell::new(0);
    let upstream = pairs(&[("content-type", "text/html")]);
    dev_headers_counted(upstream, &calls);
    assert_eq!(calls.get(), 1);
}

#[test]
fn leaves_non_html_dev_responses_without_a_csp_header() {
    let calls = Cell::new(0);
    let upstream = pairs(&[("content-type", "text/javascript")]);
    let headers = dev_headers_counted(upstream, &calls);
    assert_eq!(calls.get(), 0);
    assert_eq!(get(&headers, "content-security-policy"), None);
}

#[test]
fn tolerates_a_dev_response_with_no_content_type() {
    let calls = Cell::new(0);
    let headers = dev_headers_counted(pairs(&[("x-a", "b")]), &calls);
    assert_eq!(calls.get(), 0);
    assert_eq!(names(&headers), ["x-a"]);
}

#[test]
fn replaces_a_policy_the_dev_server_sent_and_filters_like_the_proxy() {
    let headers = dev_response_headers(
        pairs(&[
            ("content-type", "text/html; charset=utf-8"),
            ("content-security-policy", "default-src *"),
            ("content-encoding", "gzip"),
            ("set-cookie", "a=b"),
        ]),
        &|| "mine".to_string(),
    );
    assert_eq!(
        headers,
        [
            (
                "content-type".to_string(),
                "text/html; charset=utf-8".to_string()
            ),
            ("content-security-policy".to_string(), "mine".to_string())
        ]
    );
}

#[test]
fn forwards_the_query_string_to_the_dev_server() {
    assert_eq!(
        dev_proto().dev_target("/src/App.vue", "?vue&type=style"),
        Ok("http://localhost:5174/src/App.vue?vue&type=style".to_string())
    );
}

#[test]
fn answers_502_rather_than_failing_when_the_dev_server_is_down() {
    // Unhandled this rejects the handler, and a rejected handler leaves the
    // renderer with a request that never completes.
    let reply = dev_unreachable_reply("ECONNREFUSED");
    assert_eq!(reply.status, 502);
    assert_eq!(reply.body, "Cannot reach the dev server: ECONNREFUSED");
}

#[test]
fn answers_502_rather_than_hanging_when_the_dev_server_never_replies() {
    let ms = dev_proto().timeout_ms(false);
    let reply = dev_unreachable_reply(&timeout_message(ms));
    assert_eq!(reply.status, 502);
    assert_eq!(
        reply.body,
        "Cannot reach the dev server: no response headers after 30000ms"
    );
}

#[test]
fn answers_502_for_a_dev_server_url_that_is_not_a_url() {
    let protocol = dev_proto_at("not a url");
    assert_eq!(
        protocol.dev_target("/x", ""),
        Err("Invalid URL".to_string())
    );
}
