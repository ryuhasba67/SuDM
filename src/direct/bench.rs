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
