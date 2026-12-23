use super::*;

#[derive(Debug, Default)]
struct Counter<const PROJECT: bool>(u64);

impl<const PROJECT: bool> Aggregate for Counter<PROJECT> {
    const PROJECT: bool = PROJECT;
    type Event = u64;

    fn validate_event(&self, n: &u64) -> Result<()> {
        ensure!(*n > 0 || self.0 != 0, "invalid initial event");
        Ok(())
    }

    fn apply(&mut self, n: &u64) {
        self.0 += n;
    }

    fn encode(&self) -> Result<Vec<u8>> {
        Ok(self.0.to_be_bytes().to_vec())
    }

    fn restore(bytes: &[u8]) -> Result<Self> {
        Ok(Self(u64::from_be_bytes(bytes.try_into()?)))
    }
}

fn fresh() -> Result<Stream<Counter<false>>> {
    let dir = std::env::temp_dir().join(format!("stream-{}", types::Id::new()?));
    let stream = Stream::new(dir);
    stream.decide(|_, _| Ok((Some(2), ())))?;
    stream.decide(|_, _| Ok((Some(3), ())))?;
    Ok(stream)
}

#[test]
fn replacement_is_validated_from_empty_under_the_decision_lock() -> Result<()> {
    let stream = fresh()?;
    let events = || stream.project(Vec::new(), |events, n| events.push(*n));
    assert!(stream.compact(|_| anyhow::bail!("refused")).is_err());
    assert!(stream.compact(|_| Ok(0)).is_err());
    assert_eq!(events()?, [2, 3]);
    assert!(!stream.directory.join(HEAD).exists());

    let cache = Snapshot::default();
    let previous = stream.snapshot(&cache)?;
    stream.compact(|s| {
        let lock = File::open(stream.directory.join("stream.lock"))?;
        assert!(matches!(
            lock.try_lock_shared(),
            Err(fs::TryLockError::WouldBlock)
        ));
        Ok(s.0)
    })?;
    assert_eq!(events()?, [5]);
    assert_eq!(stream.stage(&cache, |s| Ok(s.0))?, 5);
    assert!(!Arc::ptr_eq(&previous, &stream.snapshot(&cache)?));
    let restart = Stream::<Counter<false>>::new(stream.directory.clone());
    restart.decide(|s, revision| {
        assert_eq!((s.0, revision), (5, 1));
        Ok((Some(4), ()))
    })?;
    assert_eq!(events()?, [5, 4]);
    assert_eq!(stream.snapshot(&cache)?.0, 9);
    assert_eq!(previous.0, 5);
    fs::remove_dir_all(stream.directory)?;
    Ok(())
}

#[test]
fn full_disk_during_reservation_preserves_the_old_interval_across_restart() -> Result<()> {
    use std::os::unix::fs::MetadataExt;

    let stream = fresh()?;
    for full_at in [1, 2] {
        let mut sizes = Vec::new();
        let error = stream
            .compact_with(
                |s| Ok(s.0),
                |file, len| {
                    sizes.push(len);
                    if sizes.len() == full_at {
                        if full_at == 2 {
                            // The checkpoint has reserved blocks, but neither
                            // file has received any of its contents yet.
                            assert_eq!(fs::read(stream.event_path(4))?, [0]);
                            assert_eq!(file.metadata()?.len(), 0);
                        }
                        return Err(std::io::Error::from(rustix::io::Errno::NOSPC).into());
                    }
                    reserve(file, len)?;
                    assert!(file.metadata()?.blocks() > 0);
                    Ok(())
                },
            )
            .unwrap_err();
        assert_eq!(
            error.downcast_ref::<std::io::Error>().unwrap().kind(),
            ErrorKind::StorageFull
        );
        assert_eq!(sizes, [1, 48][..full_at]);
        let restart = Stream::<Counter<false>>::new(stream.directory.clone());
        assert_eq!(restart.project(Vec::new(), |v, n| v.push(*n))?, [2, 3]);
        assert!(restart.journal()?.obsolete.is_empty());

        // Simulate a crash with both reservations outstanding. Reading
        // ignores them. The next writer must free them before reserving.
        for (path, len) in [
            (stream.event_path(4), 8192),
            (stream.directory.join(PENDING), 48),
        ] {
            stage_new(&path, |file| reserve(&file, len))?;
        }
        assert_eq!(restart.state()?.0, 5);
    }
    let restart = Stream::<Counter<false>>::new(stream.directory.clone());
    restart.compact(|s| Ok(s.0))?;
    restart.decide(|_, _| Ok((Some(7), ())))?;
    assert_eq!(restart.project(Vec::new(), |v, n| v.push(*n))?, [5, 7]);
    assert!(restart.journal()?.obsolete.is_empty());
    fs::remove_dir_all(stream.directory)?;
    Ok(())
}

#[test]
fn publication_separates_interrupted_repack_from_interrupted_cleanup() -> Result<()> {
    let stream = fresh()?;
    let dir = &stream.directory;
    // The first compact pinned the original stream and stopped during staging.
    Head { first: 1, last: 2 }.publish(dir)?;
    fs::write(stream.event_path(4), b"{")?;
    fs::write(dir.join(PENDING), b"partial")?;
    assert_eq!(stream.state()?.0, 5);
    stream.compact(|s| Ok(s.0))?;
    assert!(!dir.join(PENDING).exists());

    // A later repack has written the event and then published its bounds.
    // Interrupt before deleting either old file.
    stream.decide(|_, _| Ok((Some(6), ())))?;
    write_new(&stream.event_path(7), b"11")?;
    let events = || stream.project(Vec::new(), |events, n| events.push(*n));
    assert_eq!(events()?, [5, 6]);
    Head { first: 7, last: 7 }.publish(dir)?;
    assert_eq!(events()?, [11]);
    fs::remove_file(stream.event_path(4))?;
    // A subsequent append itself stops before committing.
    fs::write(stream.event_path(8), b"70")?;
    assert_eq!(stream.state()?.0, 11);
    stream.decide(|_, _| Ok((Some(2), ())))?;
    assert_eq!(events()?, [11, 2]);
    assert!(!stream.event_path(5).exists());
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn lost_head_base_or_last_append_cannot_resurrect_old_history() -> Result<()> {
    let stream = fresh()?;
    let cache = Snapshot::default();
    stream.compact(|s| Ok(s.0))?;
    // Simulate a crash before cleanup. The old history is still contiguous.
    fs::write(stream.event_path(1), b"2")?;
    fs::write(stream.event_path(2), b"3")?;
    assert_eq!(stream.snapshot(&cache)?.0, 5);
    for path in [stream.directory.join(HEAD), stream.event_path(4)] {
        let saved = fs::read(&path)?;
        fs::remove_file(&path)?;
        assert!(stream.snapshot(&cache).is_err());
        assert!(stream.state().is_err());
        assert!(stream.decide::<()>(|_, _| unreachable!()).is_err());
        fs::write(&path, saved)?;
    }
    stream.decide(|_, _| Ok((Some(4), ())))?;
    fs::remove_file(stream.event_path(5))?;
    assert!(stream.compact(|_| unreachable!()).is_err());
    assert!(stream.project((), |_, _| unreachable!()).is_err());
    fs::write(stream.directory.join(HEAD), [0; 48])?;
    assert!(
        stream
            .state()
            .unwrap_err()
            .to_string()
            .contains("damaged journal")
    );
    fs::remove_dir_all(stream.directory)?;
    Ok(())
}

#[test]
fn repeated_compaction_releases_files_and_keeps_the_successor() -> Result<()> {
    let dir = fresh()?.directory;
    for n in 1..=64 {
        let stream = Stream::<Counter<false>>::new(dir.clone());
        stream.decide(|_, _| Ok((Some(1), ())))?;
        stream.compact(|s| Ok(s.0))?;
        let files = dir.read_dir()?.collect::<std::io::Result<Vec<_>>>()?;
        assert_eq!(files.len(), 3);
        let bytes = files
            .iter()
            .map(|f| f.metadata().unwrap().len())
            .sum::<u64>();
        assert_eq!(bytes, 48 + (n + 5).to_string().len() as u64);
        assert_eq!(stream.state()?.0, n + 5);
    }
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn projected_streams_keep_their_full_history() -> Result<()> {
    let stream = Stream::<Counter<true>>::new(fresh()?.directory);
    assert!(stream.compact(|_| unreachable!()).is_err());
    assert_eq!(stream.rebuild()?, types::Address::of(&5_u64.to_be_bytes()));
    stream.decide(|_, revision| {
        assert_eq!(revision, 2);
        Ok((Some(1), ()))
    })?;
    assert_eq!(stream.state()?.0, 6);
    fs::remove_dir_all(stream.directory)?;
    Ok(())
}
