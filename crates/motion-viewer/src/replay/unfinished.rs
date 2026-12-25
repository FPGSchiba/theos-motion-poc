//! A recording that is still being written: a temporary file beside its place (§7).

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use rerun::external::re_log_encoding::{Decodable, StreamFooter};
use tempfile::TempPath;

/// The file of a recording until it is complete. Dropping it removes the file, which works on
/// Windows only once its [`Writer`] is dropped.
#[derive(Debug)]
pub(super) struct Unfinished {
    path: TempPath,
    failure: Failure,
}

/// The first error of a [`Writer`].
type Failure = Arc<Mutex<Option<io::Error>>>;

impl Unfinished {
    /// Creates an empty file in the folder of `out`, and the folder when it is missing.
    pub(super) fn beside(out: &Path) -> io::Result<(Self, Writer<File>)> {
        let folder = match out.parent() {
            Some(folder) if !folder.as_os_str().is_empty() => folder,
            _ => Path::new("."),
        };
        fs::create_dir_all(folder)?;
        let (file, path) = tempfile::Builder::new()
            .prefix(".motion-replay-")
            .suffix(".rrd")
            // `tempfile` itself makes files that only their owner may read; a rename keeps that.
            .make_in(folder, |path| File::create_new(path))?
            .into_parts();
        let failure = Failure::default();
        let writer = Writer::new(file, Arc::clone(&failure));
        Ok((Self { path, failure }, writer))
    }

    /// Moves the file to `out`, replacing an old one, if everything was written. The writer must be
    /// dropped before: Windows does not rename an open file.
    pub(super) fn complete(self, out: &Path) -> io::Result<()> {
        if let Some(error) = take(&self.failure) {
            return Err(error);
        }
        check_footer(&self.path)?;
        Ok(self.path.persist(out)?)
    }
}

/// The writer given to rerun. It never fails, but remembers its first error and drops everything
/// after it.
///
/// rerun writes on a thread of its own, which ends at the first error. A flush that waits in the
/// queue at that moment is never answered, and closing the stream then hangs forever (seen with
/// rerun 0.47.0 on a full disk).
#[derive(Debug)]
pub(super) struct Writer<W> {
    /// `None` after an error.
    write: Option<W>,
    failure: Failure,
}

impl<W: Write> Writer<W> {
    fn new(write: W, failure: Failure) -> Self {
        Self {
            write: Some(write),
            failure,
        }
    }

    fn attempt(&mut self, action: impl FnOnce(&mut W) -> io::Result<()>) {
        if let Some(Err(error)) = self.write.as_mut().map(action) {
            self.write = None;
            *self.failure.lock().unwrap_or_else(PoisonError::into_inner) = Some(error);
        }
    }
}

impl<W: Write> Write for Writer<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.attempt(|write| write.write_all(bytes));
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.attempt(Write::flush);
        Ok(())
    }
}

fn take(failure: &Failure) -> Option<io::Error> {
    failure
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
}

/// Checks that the recording ends with rerun's footer. rerun writes it while it closes the file, and
/// only logs an error there.
fn check_footer(rrd: &Path) -> io::Result<()> {
    let incomplete = "the end of the recording was not written";
    let mut file = File::open(rrd)?;
    let mut footer = [0_u8; StreamFooter::ENCODED_SIZE_BYTES];
    let start = file
        .metadata()?
        .len()
        .checked_sub(footer.len() as u64)
        .ok_or_else(|| io::Error::other(incomplete))?;
    file.seek(SeekFrom::Start(start))?;
    file.read_exact(&mut footer)?;
    StreamFooter::from_rrd_bytes(footer.as_slice())
        .map(drop)
        .map_err(|e| io::Error::other(format!("{incomplete}: {e}")))
}

#[cfg(test)]
mod tests {
    use std::io::ErrorKind;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use rerun::RecordingStreamBuilder;
    use rerun::sink::FileSink;

    use super::*;

    /// How long a flush may take.
    const FLUSH_TIMEOUT: Duration = Duration::from_secs(30);

    /// A disk with room for some bytes. The room is shared, so a test can empty it later.
    struct Disk {
        room: Arc<AtomicUsize>,
    }

    impl Write for Disk {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let room = self.room.load(Ordering::SeqCst);
            let taken = bytes.len().min(room);
            self.room.store(room - taken, Ordering::SeqCst);
            if taken == 0 && !bytes.is_empty() {
                return Err(ErrorKind::StorageFull.into());
            }
            Ok(taken)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// Records some rows onto a disk with room for `room` bytes, asks for a flush as `finish` of
    /// the recorder does, lets the disk become `room_after_flush` and closes the stream.
    fn record(room: usize, room_after_flush: Option<usize>) -> Option<io::Error> {
        let room = Arc::new(AtomicUsize::new(room));
        let failure = Failure::default();
        let writer = Writer::new(
            Disk {
                room: Arc::clone(&room),
            },
            Arc::clone(&failure),
        );
        let sink = FileSink::new_stream(writer, "disk").expect("a sink");
        let stream = RecordingStreamBuilder::new("motion-viewer-test")
            .enabled(true)
            .set_sinks((sink,))
            .expect("a stream");
        for _ in 0..50 {
            stream
                .log("text", &rerun::TextLog::new("a line"))
                .expect("queued");
        }
        // A flush that waits in the queue when the writer fails is what hangs rerun.
        let start = Instant::now();
        let flushed = stream.flush_with_timeout(FLUSH_TIMEOUT);
        let took = start.elapsed();
        assert!(took < FLUSH_TIMEOUT / 2, "the flush took {took:?}");
        // The writer hides its error from rerun, so the flush succeeds on a full disk as well.
        assert!(flushed.is_ok(), "{flushed:?}");
        if let Some(left) = room_after_flush {
            room.store(left, Ordering::SeqCst);
        }
        stream.finalize_deferred_sinks();
        drop(stream);
        take(&failure)
    }

    #[test]
    fn a_full_disk_is_an_error_and_closing_the_stream_does_not_hang() {
        for room in [0, 10, 500, 2000] {
            let error = record(room, None).expect("the disk is full");
            assert_eq!(error.kind(), ErrorKind::StorageFull, "room for {room}");
        }
        assert!(record(usize::MAX, None).is_none());
    }

    #[test]
    fn a_disk_that_fills_up_after_the_flush_fails_only_the_footer() {
        let error = record(usize::MAX, Some(0)).expect("the footer does not fit");
        assert_eq!(error.kind(), ErrorKind::StorageFull);
    }

    #[test]
    fn a_write_error_keeps_the_recording_from_its_place() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let out = folder.path().join("x.rrd");
        let (unfinished, writer) = Unfinished::beside(&out).expect("created");
        drop(writer);
        *unfinished.failure.lock().expect("not poisoned") = Some(ErrorKind::StorageFull.into());
        let error = unfinished.complete(&out).expect_err("refused");
        assert_eq!(error.kind(), ErrorKind::StorageFull);
        let left = fs::read_dir(folder.path()).expect("a folder").count();
        assert_eq!(left, 0);
    }

    #[test]
    fn a_recording_without_the_footer_of_rerun_is_refused() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let out = folder.path().join("x.rrd");
        for bytes in [
            &b""[..],
            b"RRF2 and a few bytes more, but no footer at the end",
        ] {
            let (unfinished, mut writer) = Unfinished::beside(&out).expect("created");
            writer.write_all(bytes).expect("never fails");
            drop(writer);
            let error = unfinished.complete(&out).expect_err("refused");
            assert!(error.to_string().contains("the end of the recording"));
            assert!(!out.exists());
        }
    }
}
