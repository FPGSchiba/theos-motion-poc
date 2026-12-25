//! Tests of the download, with a server on this machine and zips made here.

use std::io::Write as _;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::server::{Reply, Server};
use super::*;

const LIMIT: u64 = 10_000;

/// A zip of files, deflated.
pub(crate) fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        zip.start_file(*name, options).expect("a member");
        zip.write_all(bytes).expect("writes");
    }
    zip.finish().expect("finishes").into_inner()
}

// AC: MP-03.4
#[test]
fn a_file_comes_when_its_hash_is_right_in_any_case_and_after_a_redirect() {
    let server = Server::start(&[("/a", Reply::ok(b"abc")), ("/old", Reply::redirect("/a"))]);
    let downloader = Downloader::for_tests(LIMIT);
    let hash = sha256_hex(b"abc");
    for (path, hash) in [("/a", hash.clone()), ("/old", hash.to_uppercase())] {
        let bytes = downloader.fetch(&server.url(path), &hash).expect("comes");
        assert_eq!(bytes, b"abc");
    }
    assert_eq!(server.requests(), 3);
}

// AC: MP-03.4
#[test]
fn a_wrong_hash_a_server_error_and_a_large_body_have_their_errors() {
    let full = vec![b'a'; 10_000];
    let more = vec![b'a'; 10_001];
    let server = Server::start(&[
        ("/a", Reply::ok(b"abc")),
        ("/broken", Reply::status("500 Internal Server Error")),
        ("/full", Reply::ok(&full)),
        ("/more", Reply::ok(&more)),
    ]);
    let downloader = Downloader::for_tests(LIMIT);
    let fetch = |path: &str, hash: &str| downloader.fetch(&server.url(path), hash);
    let zeros = "0".repeat(64);

    let error = fetch("/a", &zeros).expect_err("another hash");
    assert!(matches!(error, DownloadError::Hash { .. }), "{error}");
    let message = error.to_string();
    assert!(
        message.contains("the file at the address has changed"),
        "{message}"
    );
    assert!(message.contains(&sha256_hex(b"abc")), "{message}");

    let error = fetch("/broken", &zeros).expect_err("a server error");
    assert!(matches!(error, DownloadError::Request { .. }), "{error}");
    assert!(error.to_string().contains("500"), "{error}");

    assert_eq!(fetch("/full", &sha256_hex(&full)).expect("fits"), full);
    let error = fetch("/more", &sha256_hex(&more)).expect_err("too large");
    assert!(
        matches!(error, DownloadError::TooLarge { limit: LIMIT, .. }),
        "{error}"
    );
}

// AC: MP-03.4
#[test]
fn the_shipped_settings_refuse_plain_http_before_any_request() {
    let server = Server::start(&[("/a", Reply::ok(b"abc"))]);
    let shipped = Downloader::new();
    let error = shipped
        .fetch(&server.url("/a"), &sha256_hex(b"abc"))
        .expect_err("plain HTTP");
    assert!(matches!(error, DownloadError::NotHttps { .. }), "{error}");
    assert_eq!(server.requests(), 0);
    let config = shipped.agent.config();
    assert!(config.https_only() && !config.tls_config().disable_verification());
    assert_eq!(config.timeouts().global, Some(TOTAL_TIME));
    assert_eq!(config.timeouts().connect, Some(CONNECT_TIME));
    assert_eq!(shipped.limit, 100_000_000);
}

// AC: MP-03.4
/// TLS starts with the crypto of `ring`: without a provider `ureq` would panic here. The agent is
/// the shipped one without the proxy of the environment.
#[test]
fn an_https_address_starts_tls_and_a_server_without_it_is_an_error() {
    let server = Server::start(&[("/a", Reply::ok(b"abc"))]);
    let url = server.url("/a").replace("http://", "https://");
    let direct = Downloader {
        agent: settings().https_only(true).proxy(None).build().new_agent(),
        limit: LIMIT,
    };
    let error = direct.fetch(&url, "").expect_err("no TLS");
    assert!(matches!(error, DownloadError::Request { .. }), "{error}");
    assert_eq!(server.requests(), 1);
}

// AC: MP-03.4
#[test]
fn only_the_named_member_is_read_from_a_zip() {
    let zip = zip_of(&[("set/a.bvh", b"first"), ("../x.bvh", b"second")]);
    let downloader = Downloader::for_tests(LIMIT);
    let read = |member: &str| downloader.member(&zip, member);
    assert_eq!(read("set/a.bvh").expect("reads"), b"first");
    assert_eq!(read("../x.bvh").expect("reads"), b"second");
    let error = read("a.bvh").expect_err("needs the whole path");
    assert!(
        matches!(&error, DownloadError::MissingMember { member } if member == "a.bvh"),
        "{error}"
    );
}

// AC: MP-03.4
#[test]
fn a_member_that_unpacks_to_too_much_is_refused_whatever_it_claims() {
    let (full, more) = (vec![b'a'; 10_000], vec![b'a'; 10_001]);
    let honest = zip_of(&[("full.bvh", &full), ("more.bvh", &more)]);
    assert!(honest.len() < 1000, "the limit is not about the zip");
    // The same zip with the size of `more.bvh` (10 001) written as 1 wherever it stands.
    let mut lying = honest.clone();
    let mut at = 0;
    while at + 4 <= lying.len() {
        if lying[at..at + 4] == 10_001_u32.to_le_bytes() {
            lying[at..at + 4].copy_from_slice(&1_u32.to_le_bytes());
        }
        at += 1;
    }
    assert_ne!(honest, lying);
    let downloader = Downloader::for_tests(LIMIT);
    assert_eq!(downloader.member(&honest, "full.bvh").expect("fits"), full);
    let error = downloader
        .member(&honest, "more.bvh")
        .expect_err("too large");
    assert!(
        matches!(error, DownloadError::MemberTooLarge { limit: LIMIT, .. }),
        "{error}"
    );
    // However the reader treats the lie, no more than the limit comes out.
    if let Ok(bytes) = downloader.member(&lying, "more.bvh") {
        assert!(bytes.len() <= 10_000, "{}", bytes.len());
    }
}

// AC: MP-03.4
#[test]
fn a_download_that_is_no_zip_or_is_damaged_is_an_error() {
    let downloader = Downloader::for_tests(LIMIT);
    let error = downloader.member(b"abc", "a.bvh").expect_err("no zip");
    assert!(matches!(error, DownloadError::Zip(_)), "{error}");
    let text: Vec<u8> = (0..2000_u32).flat_map(u32::to_le_bytes).collect();
    let mut zip = zip_of(&[("a.bvh", &text)]);
    let middle = zip.len() / 2;
    zip[middle] ^= 0xff;
    assert!(downloader.member(&zip, "a.bvh").is_err());
}
