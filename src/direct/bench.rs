//! Synthetic response bytes, real Windows filesystem. No HTTP, TLS or user data.
use super::*;
use std::{fs, io::Write, sync::Mutex, time::Instant};

struct Work(PathBuf);
impl Work {
    fn new() -> Self {
        let path = std::env::current_dir()
            .unwrap()
            .join("target")
            .join(format!("range-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}
impl Drop for Work {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn unversioned_ranges_never_mix_responses() -> Result<()> {
    use crate::manager::{Input, Manager};
    let work = Work::new();
    let m = Manager::load(work.0.join("q.json"))?;
    let j = {
        let mut q = m.lock().unwrap();
        q.settings.folder = work.0.clone();
        q.add(Input {
            url: "https://example.org/latest.bin".into(),
            ..Default::default()
        })?;
        q.jobs[0].clone()
    };
    fs::create_dir_all(j.work())?;
    let size = 1024 * 1024;
    let ranges = Ranges::open(&j.work(), size, String::new(), 8, || Ok(()))?;
    // The origin returns a different, equally long revision on each request.
    let file = download_ranges(&m, &j, 8, "latest.bin", ranges, |r, i| {
        let (start, end) = r.plan.bounds(i);
        r.writer(i)?
            .write_all(&vec![i as u8; (end - start) as usize])?;
        r.advance(i, end - start);
        Ok(())
    })?;
    let bytes = fs::read(file)?;
    assert_eq!(bytes.len(), size as usize);
    assert!(bytes.iter().all(|b| *b == bytes[0]));
    assert_eq!(m.lock().unwrap().jobs[0].resumable, Some(false));
    Ok(())
}

#[test]
fn partial_200_is_rejected_even_when_the_length_matches_the_probe() {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_LENGTH, HeaderValue::from_static("2"));
    assert!(recovery::status(StatusCode::OK, &headers).is_ok());
    headers.insert(CONTENT_RANGE, HeaderValue::from_static("bytes 0-1/4096"));
    assert_eq!(probe_size(&headers), Some(4096));
    assert!(recovery::status(StatusCode::OK, &headers).is_err());
    assert!(recovery::status(StatusCode::PARTIAL_CONTENT, &headers).is_ok());
}

#[test]
fn recovery_status_and_delays() {
    let mut hdr = HeaderMap::new();
    let failure = |code, h: &HeaderMap| {
        recovery::status(StatusCode::from_u16(code).unwrap(), h)
            .unwrap_err()
            .context("range")
    };
    for code in [401, 403, 404, 410, 412, 416, 501] {
        assert!(retry_delay(&failure(code, &hdr), 0).is_none());
    }
    for code in [408, 425, 429, 500, 502, 503, 504] {
        let err = failure(code, &hdr);
        assert_eq!(retry_delay(&err, 0), Some(Duration::from_secs(3)));
        assert!(!recovery::quick_retry(&err));
        assert_eq!(retry_delay(&err, 6), None);
    }
    hdr.insert(RETRY_AFTER, HeaderValue::from_static("60"));
    assert_eq!(
        retry_delay(&failure(429, &hdr), 0),
        Some(Duration::from_secs(60))
    );
    hdr.insert(RETRY_AFTER, HeaderValue::from_static("900"));
    assert_eq!(retry_delay(&failure(503, &hdr), 0), None);
    assert!(
        retry_delay(
            &std::io::Error::from(std::io::ErrorKind::InvalidData).into(),
            0
        )
        .is_none()
    );
}

#[test]
fn relocate_merged_pdf_keeps_all_checkpoints_together() -> Result<()> {
    use crate::{
        convert::Target,
        manager::{Input, Manager, Status},
    };
    let work = Work::new();
    let queue = work.0.join("q.json");
    let dest = work.0.join("elsewhere");
    let m = Manager::load(queue.clone())?;
    let mut j = {
        let mut q = m.lock().unwrap();
        q.settings.folder = work.0.clone();
        let pages = ["a", "b"].map(|name| Input {
            url: format!("https://example.org/{name}.png"),
            convert: Target::Merge,
            hold: true,
            ..Default::default()
        });
        assert!(q.add_batch(pages.into(), None)?.is_empty());
        let id = q.jobs[0].id.clone();
        q.recover(&id, None, Some(dest.clone()))?;
        q.jobs[0].status = Status::Running;
        q.jobs[0].clone()
    };
    let original = j.work();
    let second = original.join("0").join(original.file_name().unwrap());
    for dir in [&original, &second] {
        fs::create_dir_all(dir)?;
        let ranges = Ranges::open(dir, 6, "\"test\"".into(), 1, || Ok(()))?;
        ranges.writer(0)?.write_all(b"abc")?;
        ranges.advance(0, 3);
        ranges.checkpoint(&ranges.snapshot())?;
    }
    relocate(&m, &mut j, dest.clone())?;
    let loaded = Manager::load(queue)?;
    let mut q = loaded.lock().unwrap();
    assert_eq!(q.jobs[0].folder, dest);
    assert_eq!(q.jobs[0].work(), original);
    for dir in [&original, &second] {
        assert_eq!(Ranges::saved(dir)?.unwrap().snapshot(), [3]);
    }
    q.remove(&j.id, false)?;
    assert!(!original.exists());
    Ok(())
}

#[test]
fn relocate_partial_ranges_and_resume() -> Result<()> {
    use crate::manager::{Input, Manager, Status};
    let work = Work::new();
    let target = Work(std::env::temp_dir().join(format!("sudm-relocate-{}", uuid::Uuid::new_v4())));
    fs::create_dir(&target.0)?;
    let queue = work.0.join("q.json");
    let m = Manager::load(queue.clone())?;
    let mut j = {
        let mut q = m.lock().unwrap();
        q.settings.folder = work.0.clone();
        q.add(Input {
            url: "https://example.org/big.zip".into(),
            mode: "direct".into(),
            ..Default::default()
        })?;
        q.jobs[0].status = Status::Paused;
        let id = q.jobs[0].id.clone();
        q.recover(&id, None, Some(target.0.clone()))?;
        q.jobs[0].status = Status::Running;
        q.jobs[0].clone()
    };
    let original = j.work();
    fs::create_dir_all(&original)?;
    let size = 2 * 1024 * 1024;
    let r = Ranges::open(&original, size, "\"test\"".into(), 2, || Ok(()))?;
    for (i, data) in [b"abc", b"xyz"].into_iter().enumerate() {
        r.writer(i)?.write_all(data)?;
        r.advance(i, 3);
    }
    r.checkpoint(&r.snapshot())?;
    drop(r);
    let mut candidate = j.clone();
    let dest = target.0.join(original.file_name().unwrap());
    fs::create_dir(&dest)?;
    fs::write(dest.join("extra"), b"keep")?;
    assert!(relocate(&m, &mut candidate, target.0.clone()).is_err());
    assert_eq!(fs::read(dest.join("extra"))?, b"keep");
    assert_eq!(Ranges::saved(&original)?.unwrap().snapshot(), [3, 3]);
    let fresh = target.0.join("elsewhere");
    relocate(&m, &mut j, fresh.clone())?;
    assert!(!original.exists());
    let loaded = Manager::load(queue)?.lock().unwrap().jobs[0].clone();
    assert_eq!(loaded.folder, fresh);
    let r = Ranges::saved(&loaded.work())?.unwrap();
    assert_eq!(r.snapshot(), [3, 3]);
    let data = fs::read(&r.path)?;
    assert_eq!(&data[..3], b"abc");
    assert_eq!(&data[1048576..1048579], b"xyz");
    for remote in [
        None,
        Some((size, "")),
        Some((size, "W/\"test\"")),
        Some((size - 1, "\"test\"")),
        Some((size, "\"another\"")),
    ] {
        assert!(recovery::validate_change(&loaded, Some(&r), remote).is_err());
    }
    recovery::validate_change(&loaded, Some(&r), Some((size, "\"test\"")))?;
    assert_eq!(fs::read(&r.path)?, data);
    Ok(())
}

#[test]
#[ignore = "Real HTTPS range replacement with a public crate"]
fn https_refresh_link() -> Result<()> {
    use crate::manager::{Input, Manager, Status};
    use sha2::{Digest, Sha256};
    let work = Work::new();
    let queue = work.0.join("test.json");
    let url = "https://static.crates.io/crates/windows/windows-0.62.2.crate";
    let expired = format!("{url}?expired");
    let m = Manager::load(queue.clone())?;
    let j = {
        let mut q = m.lock().unwrap();
        q.settings.folder = work.0.clone();
        q.add(Input {
            url: expired.clone(),
            mode: "direct".into(),
            ..Default::default()
        })?;
        q.jobs[0].status = Status::Error;
        q.jobs[0].clone()
    };
    fs::create_dir_all(j.work())?;
    let mut reply = Client::new()
        .get(url)
        .header(RANGE, "bytes=0-131071")
        .send()?;
    let size: u64 = header(reply.headers(), CONTENT_RANGE)
        .split_once('/')
        .unwrap()
        .1
        .parse()?;
    let tag = validator(reply.headers());
    ensure!(tag.starts_with('"'), "Nguồn không trả ETag mạnh");
    let parts = Ranges::open(&j.work(), size, tag, 4, || Ok(()))?;
    let n = std::io::copy(&mut reply, &mut parts.writer(0)?)?;
    assert_eq!(n, 131072);
    parts.advance(0, n);
    parts.checkpoint(&parts.snapshot())?;
    drop(parts);
    let refresh = || -> Result<Job> {
        let mut q = m.lock().unwrap();
        q.jobs[0].bytes = n;
        q.jobs[0].status = Status::Error;
        q.recover(&j.id, Some(url), None)?;
        q.jobs[0].status = Status::Running;
        Ok(q.jobs[0].clone())
    };
    let job = refresh()?;
    let path = job.work().join("payload.part");
    let first = fs::read(&path)?[0];
    fs::OpenOptions::new()
        .write(true)
        .open(&path)?
        .write_all(&[first ^ 1])?;
    let err = download(&m, &job, 4).unwrap_err();
    assert!(err.to_string().contains("không khớp"), "{err}");
    assert_eq!(m.lock().unwrap().jobs[0].url, expired);
    assert_eq!(Ranges::saved(&j.work())?.unwrap().len(0), n);
    fs::OpenOptions::new()
        .write(true)
        .open(&path)?
        .write_all(&[first])?;
    let (path, _) = download(&m, &refresh()?, 4)?;
    assert_eq!(
        format!("{:X}", Sha256::digest(fs::read(path)?)),
        "527FADEE13E0C05939A6A05D5BD6EEC6CD2E3DBD648B9F8E447C6518133D8580"
    );
    assert_eq!(Manager::load(queue)?.lock().unwrap().jobs[0].url, url);
    Ok(())
}

#[test]
fn download_failure_checkpoints_only_written_bytes() -> Result<()> {
    use crate::manager::{Input, Manager};
    let work = Work::new();
    let m = Manager::load(work.0.join("test.json"))?;
    let j = {
        let mut q = m.lock().unwrap();
        q.settings.folder = work.0.clone();
        q.add(Input {
            url: "https://example.org/file.bin".into(),
            mode: "auto".into(),
            ..Default::default()
        })?;
        q.jobs[0].clone()
    };
    fs::create_dir_all(j.work())?;
    let size = 1024 * 1024 + 1;
    let open = || Ranges::open(&j.work(), size, "same".into(), 2, || j.check());
    let result = download_ranges(&m, &j, 1, "file.bin", open()?, |out, i| {
        assert_eq!(i, 0);
        out.writer(i)?.write_all(b"abc")?;
        out.advance(i, 3);
        anyhow::bail!("test disconnect")
    });
    assert!(result.is_err());
    assert_eq!(m.lock().unwrap().jobs[0].bytes, 3);
    let resumed = open()?;
    assert_eq!(resumed.snapshot(), [3, 0]);
    let path = download_ranges(&m, &j, 2, "file.bin", resumed, |out, i| {
        let (a, b) = out.plan.bounds(i);
        let n = b - a - out.len(i);
        out.writer(i)?.write_all(&vec![11; n as usize])?;
        out.advance(i, n);
        Ok(())
    })?;
    let bytes = fs::read(&path)?;
    assert_eq!(&bytes[..3], b"abc");
    assert!(bytes[3..].iter().all(|&b| b == 11));
    assert_eq!(m.lock().unwrap().jobs[0].bytes, size);
    // A publish failure after all ranges were saved must not trigger more requests.
    assert_eq!(
        download_ranges(&m, &j, 2, "file.bin", open()?, |_, _| panic!())?,
        path
    );
    Ok(())
}

#[test]
fn pause_before_first_periodic_checkpoint_saves_progress() -> Result<()> {
    use crate::manager::{Input, Manager, Status};
    let work = Work::new();
    let queue = work.0.join("test.json");
    let m = Manager::load(queue.clone())?;
    let j = {
        let mut q = m.lock().unwrap();
        q.settings.folder = work.0.clone();
        q.add(Input {
            url: "https://example.org/file.bin".into(),
            mode: "direct".into(),
            ..Default::default()
        })?;
        q.jobs[0].status = Status::Running;
        q.jobs[0].clone()
    };
    fs::create_dir_all(j.work())?;
    let size = 1024 * 1024;
    let ranges = Ranges::open(&j.work(), size, "same".into(), 2, || j.check())?;
    let result = download_ranges(&m, &j, 1, "file.bin", ranges, |out, i| {
        out.writer(i)?.write_all(b"hello")?;
        out.advance(i, 5);
        m.lock().unwrap().action("pause", &j.id)?;
        j.check()
    });
    assert!(result.is_err() && j.check().is_err());
    let reloaded = Manager::load(queue)?;
    let resumed = reloaded.lock().unwrap().jobs[0].clone();
    assert_eq!(resumed.status, Status::Paused);
    let ranges = Ranges::open(&resumed.work(), size, "same".into(), 2, || resumed.check())?;
    assert_eq!(ranges.snapshot(), [5, 0]);
    Ok(())
}

#[test]
fn resume_out_of_order_after_incomplete_checkpoint() -> Result<()> {
    let work = Work::new();
    let size = 2 * 1024 * 1024 + 79;
    let open = |lanes| Ranges::open(&work.0, size, "same".into(), lanes, || Ok(()));
    let out = open(4)?;
    let write = |out: &Ranges, i, value, len: u64| -> Result<()> {
        out.writer(i)?.write_all(&vec![value; len as usize])?;
        out.advance(i, len);
        Ok(())
    };
    let (start, end) = out.plan.bounds(3);
    write(&out, 3, 4, end - start)?;
    write(&out, 0, 1, 719)?;
    out.checkpoint(&out.snapshot())?;
    // A crash can leave more bytes in the payload than the last durable snapshot.
    write(&out, 0, 99, 100)?;
    assert!(out.finish().is_err());
    let out = open(2)?;
    assert_eq!(out.snapshot(), [719, 0, 0, end - start]);
    assert!(out.writer(3).is_err());
    transfer::run(
        2,
        vec![2, 0, 1],
        |i| {
            let (a, b) = out.plan.bounds(i);
            write(&out, i, i as u8 + 1, b - a - out.len(i))
        },
        |_| Ok(()),
    )?;
    let plan = out.plan.clone();
    let data = fs::read(out.finish()?)?;
    for i in 0..4 {
        let (a, b) = plan.bounds(i);
        assert!(
            data[a as usize..b as usize]
                .iter()
                .all(|&v| v == i as u8 + 1)
        );
    }
    Ok(())
}

#[test]
fn reject_stale_range_state() -> Result<()> {
    for case in [
        "no-tag",
        "changed",
        "short",
        "bad-count",
        "replaced",
        "broken",
    ] {
        let work = Work::new();
        let tag = if case == "no-tag" { "" } else { "tag" };
        let open = |tag: &str| Ranges::open(&work.0, 8, tag.into(), 1, || Ok(()));
        let out = open(tag)?;
        out.writer(0)?.write_all(b"old")?;
        out.advance(0, 3);
        out.checkpoint(&out.snapshot())?;
        let path = out.path.clone();
        drop(out);
        let state = work.0.join("ranges.json");
        match case {
            "short" => fs::write(path, b"x")?,
            "broken" => fs::write(state, b"{")?,
            "bad-count" | "replaced" => {
                let mut saved: serde_json::Value = serde_json::from_slice(&fs::read(&state)?)?;
                if case == "bad-count" {
                    saved["lengths"][0] = 9.into();
                } else {
                    saved["identity"] = serde_json::json!([42, 42]);
                }
                fs::write(state, serde_json::to_vec(&saved)?)?;
            }
            _ => {}
        }
        let out = open(if case == "changed" { "other" } else { tag })?;
        assert_eq!(out.snapshot(), [0], "{case}");
        assert!(out.finish().is_err());
    }
    Ok(())
}

fn measure(size: u64, limit: usize, legacy: bool, rate: u64) -> Result<()> {
    let work = Work::new();
    let plan = Plan {
        size,
        tag: "test".into(),
        count: part_count(size, limit),
    };
    let start = Instant::now();
    let output = if legacy {
        None
    } else {
        Some(Ranges::open(
            &work.0,
            size,
            plan.tag.clone(),
            limit,
            || Ok(()),
        )?)
    };
    let received = std::sync::atomic::AtomicU64::new(0);
    // Measure actual write completions, independent of the UI's moving average.
    let timing = Mutex::new((start, Duration::ZERO));
    let pending = (0..plan.count).collect();
    let download = |i| -> Result<()> {
        let (a, b) = plan.bounds(i);
        let mut file = if let Some(out) = &output {
            out.writer(i)?
        } else {
            File::create_new(work.0.join(i.to_string()))?
        };
        let data = vec![i as u8 + 1; 128 * 1024];
        let mut left = b - a;
        while left > 0 {
            let n = left.min(data.len() as u64);
            if rate > 0 {
                let end = received.fetch_add(n, std::sync::atomic::Ordering::Relaxed) + n;
                let due = Duration::from_secs_f64(end as f64 / rate as f64);
                thread::sleep(due.saturating_sub(start.elapsed()));
            }
            file.write_all(&data[..n as usize])?;
            {
                let mut times = timing.lock().unwrap();
                let now = Instant::now();
                times.1 = times.1.max(now - times.0);
                times.0 = now;
            }
            if let Some(out) = &output {
                out.advance(i, n);
            }
            left -= n;
        }
        if legacy {
            file.sync_data()?;
        }
        Ok(())
    };
    if let Some(out) = &output {
        out.run(limit, pending, download, |_, _| Ok(()))?;
    } else {
        transfer::run(limit, pending, download, |_| Ok(()))?;
    }
    let path = if let Some(out) = output {
        out.finish()?
    } else {
        let path = work.0.join("0");
        let mut out = fs::OpenOptions::new().append(true).open(&path)?;
        let mut buf = vec![0; 1024 * 1024];
        for i in 1..plan.count {
            let mut input = File::open(work.0.join(i.to_string()))?;
            loop {
                let n = input.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                out.write_all(&buf[..n])?;
            }
        }
        out.sync_all()?;
        path
    };
    let end = Instant::now();
    let (last, longest_gap) = timing.into_inner().unwrap();
    let tail = end.duration_since(last);
    println!(
        "legacy={legacy} size={size} rate={rate} limit={limit} total={:.3}s final={:.3}s max_write_gap={:.1}ms",
        end.duration_since(start).as_secs_f64(),
        tail.as_secs_f64(),
        longest_gap.as_secs_f64() * 1000.
    );
    let mut f = File::open(path)?;
    assert_eq!(f.metadata()?.len(), size);
    let mut buf = vec![0; 1024 * 1024];
    for i in 0..plan.count {
        let (a, b) = plan.bounds(i);
        let mut left = b - a;
        while left > 0 {
            let n = left.min(buf.len() as u64) as usize;
            f.read_exact(&mut buf[..n])?;
            assert!(buf[..n].iter().all(|&v| v == i as u8 + 1));
            left -= n as u64;
        }
    }
    Ok(())
}
#[test]
#[ignore = "Eight workers, paced source, real disk and byte-for-byte verification"]
fn paced_writes() -> Result<()> {
    measure(512 * 1024 * 1024 + 113, 8, false, 32 * 1024 * 1024)
}

#[test]
#[ignore = "Writes temporary files to compare the previous and new layouts"]
fn disk_layouts() -> Result<()> {
    for limit in [8, 16] {
        for legacy in [true, false] {
            measure(512 * 1024 * 1024 + 113, limit, legacy, 32 * 1024 * 1024)?;
        }
    }
    Ok(())
}
#[test]
#[ignore = "Needs 14 GB free in target. Simulated 96 MiB/s, real disk, both layouts"]
fn large_ranges() -> Result<()> {
    for legacy in [true, false] {
        measure(6_900_000_000, 16, legacy, 96 * 1024 * 1024)?;
    }
    Ok(())
}

#[test]
#[ignore = "6.9 GB, 16 lanes, 96 MiB/s simulated, byte-for-byte verification"]
fn large_direct() -> Result<()> {
    measure(6_900_000_000, 16, false, 96 * 1024 * 1024)
}
