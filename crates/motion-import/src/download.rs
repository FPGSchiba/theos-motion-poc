//! Fetching a file over HTTPS and reading one member of a zip (§5.5 of the phase spec).
//!
//! Nothing here writes to the disk: a download and a member are bytes in memory, each of at most
//! [`MAX_BYTES`]. The hash is compared before the zip is opened, and a member is read through a
//! limit of its own, so a zip that claims less than it holds cannot fill the memory.

use std::io::{self, Cursor, Read as _};
use std::sync::Arc;
use std::time::Duration;

use ureq::Agent;
use ureq::config::{Config, ConfigBuilder};
use ureq::tls::TlsConfig;
use ureq::typestate::AgentScope;
use zip::ZipArchive;
use zip::result::ZipError;

use crate::store::sha256_hex;

#[cfg(test)]
pub(crate) mod server;
#[cfg(test)]
pub(crate) mod tests;

/// The most bytes a download or a member of a zip may have: 100 MB.
pub const MAX_BYTES: u64 = 100_000_000;
/// The longest a whole download may take.
const TOTAL_TIME: Duration = Duration::from_mins(10);
/// The longest it may take to reach the server.
const CONNECT_TIME: Duration = Duration::from_secs(30);

/// Why a file could not be fetched, or a member not be read.
#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    /// The address, or one it leads to, is not HTTPS.
    #[error("`{url}` is not HTTPS; only HTTPS addresses are used, after a redirect too")]
    NotHttps {
        /// The address that was refused.
        url: String,
    },
    /// The server cannot be reached or did not send the file.
    #[error("cannot download `{url}`: {source}")]
    Request {
        /// The address.
        url: String,
        /// What went wrong.
        source: Box<ureq::Error>,
    },
    /// The file at the address is too large.
    #[error("the file at `{url}` has more than {limit} bytes, the most a download may have")]
    TooLarge {
        /// The address.
        url: String,
        /// The most bytes.
        limit: u64,
    },
    /// The file at the address is not the one the list means.
    #[error(
        "the file at the address has changed: `{url}` has the SHA-256 {found}, but the list says \
         {expected}; look at the new file and its licence before you change `sha256`"
    )]
    Hash {
        /// The address.
        url: String,
        /// The hash in the list.
        expected: String,
        /// The hash of what came.
        found: String,
    },
    /// The download is not a zip that can be read.
    #[error("the download is not a zip that can be read: {0}")]
    Zip(#[source] ZipError),
    /// The zip has no such member.
    #[error("the zip has no file `{member}`; `member` is its whole path inside the zip")]
    MissingMember {
        /// The member.
        member: String,
    },
    /// The member cannot be unpacked.
    #[error("cannot unpack `{member}`: {source}")]
    Unpack {
        /// The member.
        member: String,
        /// What went wrong.
        source: io::Error,
    },
    /// The member is too large.
    #[error("`{member}` has more than {limit} bytes, the most a file may have")]
    MemberTooLarge {
        /// The member.
        member: String,
        /// The most bytes.
        limit: u64,
    },
}

/// Fetches files with fixed limits.
#[derive(Debug)]
pub(crate) struct Downloader {
    agent: Agent,
    limit: u64,
}

impl Downloader {
    /// The downloader of the shipped command: HTTPS only, at every redirect too.
    pub(crate) fn new() -> Self {
        Self {
            agent: settings().https_only(true).build().new_agent(),
            limit: MAX_BYTES,
        }
    }

    /// A downloader that also takes plain HTTP, for a server on this machine.
    #[cfg(test)]
    pub(crate) fn for_tests(limit: u64) -> Self {
        Self {
            agent: settings().proxy(None).build().new_agent(),
            limit,
        }
    }

    /// The file at `url`, whose SHA-256 must be `sha256` (hex in any case).
    ///
    /// # Errors
    /// A [`DownloadError`] when it does not come, is too large or has another hash.
    pub(crate) fn fetch(&self, url: &str, sha256: &str) -> Result<Vec<u8>, DownloadError> {
        tracing::info!(url, "downloading");
        let bytes = self
            .get(url)
            .map_err(|source| self.request_failed(url, source))?;
        let found = sha256_hex(&bytes);
        if found.eq_ignore_ascii_case(sha256) {
            tracing::debug!(url, bytes = bytes.len(), "downloaded");
            Ok(bytes)
        } else {
            Err(DownloadError::Hash {
                url: url.to_owned(),
                expected: sha256.to_ascii_lowercase(),
                found,
            })
        }
    }

    /// The content of `member` of a zip.
    ///
    /// # Errors
    /// A [`DownloadError`] when the zip or the member cannot be read, or the member is too large.
    pub(crate) fn member(&self, zip: &[u8], member: &str) -> Result<Vec<u8>, DownloadError> {
        let mut archive = ZipArchive::new(Cursor::new(zip)).map_err(DownloadError::Zip)?;
        let file = archive.by_name(member).map_err(|error| match error {
            ZipError::FileNotFound => DownloadError::MissingMember {
                member: member.to_owned(),
            },
            other => DownloadError::Zip(other),
        })?;
        let mut bytes = Vec::new();
        file.take(self.limit.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|source| DownloadError::Unpack {
                member: member.to_owned(),
                source,
            })?;
        if u64::try_from(bytes.len()).is_ok_and(|length| length <= self.limit) {
            Ok(bytes)
        } else {
            Err(DownloadError::MemberTooLarge {
                member: member.to_owned(),
                limit: self.limit,
            })
        }
    }

    fn get(&self, url: &str) -> Result<Vec<u8>, ureq::Error> {
        let mut response = self.agent.get(url).call()?;
        response
            .body_mut()
            .with_config()
            .limit(self.limit)
            .read_to_vec()
    }

    fn request_failed(&self, url: &str, source: ureq::Error) -> DownloadError {
        match source {
            // The address `ureq` names is the one refused, which may be the target of a redirect.
            ureq::Error::RequireHttpsOnly(refused) => DownloadError::NotHttps { url: refused },
            ureq::Error::BodyExceedsLimit(_) => DownloadError::TooLarge {
                url: url.to_owned(),
                limit: self.limit,
            },
            other => DownloadError::Request {
                url: url.to_owned(),
                source: Box::new(other),
            },
        }
    }
}

/// The settings every downloader has.
#[expect(
    deprecated,
    reason = "ring lacks post-quantum key exchange, which protects secrets for the future; these \
              downloads are public files that the SHA-256 of the list pins (plan decision 7)"
)]
fn settings() -> ConfigBuilder<AgentScope> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    Config::builder()
        .timeout_global(Some(TOTAL_TIME))
        .timeout_connect(Some(CONNECT_TIME))
        .tls_config(
            TlsConfig::builder()
                .unversioned_rustls_crypto_provider(provider)
                .build(),
        )
}
