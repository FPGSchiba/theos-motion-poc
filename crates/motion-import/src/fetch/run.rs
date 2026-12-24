//! One run over the list, clip by clip: compute everything, then write.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use motion_formats::body::{self, Body};
use time::Date;

use super::make::{Made, credit, make};
use super::{ClipFailure, FetchError, FetchPaths, Fetched, Outcome, Summary};
use crate::download::{DownloadError, Downloader};
use crate::licence::{LicenceError, allowed};
use crate::list::{ClipEntry, ClipList};
use crate::store::{Target, below, read_if_there, remove_left_over, replace_all, sha256_hex};
use crate::table::{LicenceTable, Row};

/// The licence table below the data folder.
const TABLE: &str = "LICENSES.md";

/// Runs over the list. `today` is the date that new rows get.
pub(super) fn run(
    paths: &FetchPaths,
    downloader: &Downloader,
    today: Date,
) -> Result<Summary, FetchError> {
    let list = read_list(&paths.list)?;
    let run = Run {
        paths,
        body: read_body(below(&paths.root, &list.body))?,
        // `Date` is written as YYYY-MM-DD.
        today: today.to_string(),
    };
    run.table()?;
    run.remove_left_overs(&list.clips);
    // Every licence is judged before the first request.
    let licences: Vec<_> = list.clips.iter().map(allowed).collect();
    let mut downloads = Downloads::new(downloader);
    let mut clips = Vec::with_capacity(list.clips.len());
    for (index, (entry, licence)) in list.clips.iter().zip(licences).enumerate() {
        let result = run.clip(entry, licence, &mut downloads);
        downloads.keep_for(&list.clips[index + 1..]);
        clips.push(Outcome {
            name: entry.name.clone(),
            result,
        });
    }
    Ok(Summary { clips })
}

fn read(path: &Path) -> Result<String, FetchError> {
    fs::read_to_string(path).map_err(|source| FetchError::Read {
        path: path.to_path_buf(),
        source,
    })
}

fn read_list(path: &Path) -> Result<ClipList, FetchError> {
    ClipList::load(&read(path)?).map_err(|source| FetchError::List {
        path: path.to_path_buf(),
        source,
    })
}

fn read_body(path: PathBuf) -> Result<Body, FetchError> {
    body::load(&read(&path)?).map_err(|source| FetchError::Body { path, source })
}

/// What stays the same for every clip of a run.
struct Run<'a> {
    paths: &'a FetchPaths,
    body: Body,
    today: String,
}

/// The bytes of a BVH and whether they came from the network.
struct Bvh {
    bytes: Vec<u8>,
    downloaded: bool,
}

impl Run<'_> {
    fn clip(
        &self,
        entry: &ClipEntry,
        licence: Result<&'static str, LicenceError>,
        downloads: &mut Downloads<'_>,
    ) -> Result<Fetched, ClipFailure> {
        let licence = licence?;
        let bvh = match self.stored_bvh(entry)? {
            Some(bytes) => Bvh {
                bytes,
                downloaded: downloads.brought(entry),
            },
            None => Bvh {
                bytes: downloads.bvh(entry)?,
                downloaded: true,
            },
        };
        let made = make(entry, licence, &bvh.bytes, &self.body, &self.paths.root)?;
        let written = self.write(entry, licence, &bvh.bytes, &made)?;
        tracing::debug!(clip = entry.name, bvh.downloaded, written, "made");
        Ok(Fetched {
            downloaded: bvh.downloaded,
            written,
            dropped: made.dropped,
            report: made.report,
        })
    }

    /// The BVH in `data/`, if it is the one its row speaks of and the row is from the address of
    /// the entry. Without a zip the BVH is the download itself, so its hash must be the list's too.
    fn stored_bvh(&self, entry: &ClipEntry) -> Result<Option<Vec<u8>>, ClipFailure> {
        let file = entry.stored_file();
        let Some(row) = self.table_again()?.row(&file) else {
            return Ok(None);
        };
        let other_download =
            entry.member.is_none() && !row.sha256.eq_ignore_ascii_case(&entry.sha256);
        if row.url != entry.url || other_download {
            return Ok(None);
        }
        let bytes = read_if_there(&below(&self.paths.data, &file))?;
        Ok(bytes.filter(|bytes| sha256_hex(bytes).eq_ignore_ascii_case(&row.sha256)))
    }

    /// Writes the BVH, the clip and, last, the table with their rows; says whether the BVH or the
    /// clip was written. The table is read again just before, so a row that somebody added in the
    /// meantime stays.
    fn write(
        &self,
        entry: &ClipEntry,
        licence: &str,
        bvh: &[u8],
        made: &Made,
    ) -> Result<bool, ClipFailure> {
        let table = self.table_again()?;
        let row = |file: String, source: String, bytes: &[u8]| Row {
            file,
            source,
            url: entry.url.clone(),
            licence: licence.to_owned(),
            fetched: self.today.clone(),
            sha256: sha256_hex(bytes),
        };
        let bvh_row = row(entry.stored_file(), credit(entry), bvh);
        let clip_row = row(
            entry.clip_file(),
            format!("{}, retargeted", credit(entry)),
            made.text.as_bytes(),
        );
        let bvh_path = below(&self.paths.data, &bvh_row.file);
        let clip_path = below(&self.paths.data, &clip_row.file);
        let new_table = [bvh_row, clip_row]
            .into_iter()
            .try_fold(table, |table, row| table.with(&with_old_date(&table, row)));
        let new_table = new_table.map_err(|source| {
            ClipFailure::Table(Box::new(FetchError::Table {
                path: self.table_path(),
                source,
            }))
        })?;
        let written = replace_all(&[
            Target {
                path: &bvh_path,
                bytes: bvh,
            },
            Target {
                path: &clip_path,
                bytes: made.text.as_bytes(),
            },
            Target {
                path: &self.table_path(),
                bytes: new_table.text().as_bytes(),
            },
        ])?;
        Ok(written[..2].contains(&true))
    }

    fn table_path(&self) -> PathBuf {
        self.paths.data.join(TABLE)
    }

    fn table(&self) -> Result<LicenceTable, FetchError> {
        let path = self.table_path();
        LicenceTable::parse(&read(&path)?).map_err(|source| FetchError::Table { path, source })
    }

    /// The table as it is now. It could be used when the run began.
    fn table_again(&self) -> Result<LicenceTable, ClipFailure> {
        self.table()
            .map_err(|error| ClipFailure::Table(Box::new(error)))
    }

    /// Removes the `.part` files that a killed run left beside the files of the list.
    fn remove_left_overs(&self, clips: &[ClipEntry]) {
        remove_left_over(&self.table_path());
        for entry in clips {
            for file in [entry.stored_file(), entry.clip_file()] {
                remove_left_over(&below(&self.paths.data, &file));
            }
        }
    }
}

/// `row` with the date of the row that `table` has for the same file with the same hash, if it has
/// one: the date is that of the content, whatever else in the row changes.
fn with_old_date(table: &LicenceTable, row: Row) -> Row {
    match table.row(&row.file) {
        Some(old) if old.sha256.eq_ignore_ascii_case(&row.sha256) && !old.fetched.is_empty() => {
            Row {
                fetched: old.fetched,
                ..row
            }
        }
        _ => row,
    }
}

/// The address and the hash of a download.
type Key = (String, String);

fn key(entry: &ClipEntry) -> Key {
    (entry.url.clone(), entry.sha256.to_ascii_lowercase())
}

/// The downloads of a run, so that clips of one file make one request, also when it failed.
struct Downloads<'a> {
    downloader: &'a Downloader,
    done: HashMap<Key, Result<Vec<u8>, Arc<DownloadError>>>,
    /// The stored files whose content came from the network in this run.
    brought: HashSet<String>,
}

impl<'a> Downloads<'a> {
    fn new(downloader: &'a Downloader) -> Self {
        Self {
            downloader,
            done: HashMap::new(),
            brought: HashSet::new(),
        }
    }

    /// The BVH of `entry` from the network: the download itself or a member of it.
    fn bvh(&mut self, entry: &ClipEntry) -> Result<Vec<u8>, Arc<DownloadError>> {
        let file = self
            .done
            .entry(key(entry))
            .or_insert_with(|| {
                self.downloader
                    .fetch(&entry.url, &entry.sha256)
                    .map_err(Arc::new)
            })
            .as_ref()
            .map_err(Arc::clone)?;
        let bvh = match &entry.member {
            Some(member) => self.downloader.member(file, member).map_err(Arc::new)?,
            None => file.clone(),
        };
        self.brought.insert(entry.stored_file());
        Ok(bvh)
    }

    /// Whether the BVH of `entry` came from the network in this run.
    fn brought(&self, entry: &ClipEntry) -> bool {
        self.brought.contains(&entry.stored_file())
    }

    /// Forgets the files that none of the clips to come needs; one may have 100 MB.
    fn keep_for(&mut self, to_come: &[ClipEntry]) {
        self.done
            .retain(|done, _| to_come.iter().any(|entry| key(entry) == *done));
    }
}
