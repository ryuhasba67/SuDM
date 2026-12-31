use super::*;

const FILE: &str = r#"{"url":"https://example.org/private.zip","mode":"direct","size":6}"#;

fn call(
    m: &Shared,
    path: &str,
    id: &str,
    attempt: &str,
    offset: &str,
    body: &'static str,
) -> (u16, String) {
    let token = m.lock().unwrap().token.clone();
    let mut req = tiny_http::TestRequest::new()
        .with_method(Method::Post)
        .with_path(&format!("/browser/{path}"))
        .with_body(body);
    for (name, value) in [
        ("Host", ADDRESS),
        ("Origin", "chrome-extension://test"),
        ("X-SuDM-Token", token.as_str()),
        ("X-SuDM-Session", id),
        ("X-SuDM-Attempt", attempt),
        ("X-SuDM-Offset", offset),
    ] {
        req = req.with_header(tiny_http::Header::from_bytes(name, value).unwrap());
    }
    request(&mut req.into(), m)
}

#[test]
fn rejects_unsupported_sources_and_releases_cancelled_dialog() {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    for body in [
        r#"{"url":"http://example.org/a","mode":"direct","size":6}"#,
        r#"{"url":"https://example.org/a?q=1","mode":"direct","size":6}"#,
        r#"{"url":"https://example.org/a","mode":"media","size":6}"#,
        r#"{"url":"https://example.org/a","mode":"direct","size":0}"#,
    ] {
        assert_eq!(call(&m, "prompt", "", "", "", body).0, 400);
    }
    let (status, id) = call(&m, "prompt", "", "", "", FILE);
    assert_eq!(status, 202);
    assert_eq!(call(&m, "poll", &id, "", "", "").0, 202);
    assert_eq!(call(&m, "data", &id, "", "0", "abc").0, 410);
    assert_eq!(call(&m, "poll", "wrong", "", "", "").0, 410);
    m.lock().unwrap().prompts.clear();
    assert_eq!(call(&m, "poll", &id, "", "", "").0, 410);
}

#[test]
fn confirmed_file_requires_correct_attempt_length_and_end() -> Result<()> {
    use std::time::{Duration, Instant};
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let (_, id) = call(&m, "prompt", "", "", "", FILE);
    let job = {
        let mut q = m.lock().unwrap();
        let input = q.prompts.pop_front().unwrap().pop().unwrap();
        q.add(input)?;
        assert!(!serde_json::to_string(&*q)?.contains(&id));
        q.jobs[0].status = Status::Running;
        q.jobs[0].clone()
    };
    let run = || {
        let m = m.clone();
        let job = job.clone();
        thread::spawn(move || manager::run(&m, &job, 8))
    };
    let wait = || {
        let start = Instant::now();
        loop {
            let (code, attempt) = call(&m, "poll", &id, "", "", "");
            if code == 200 {
                return attempt;
            }
            assert!(start.elapsed() < Duration::from_secs(5));
            thread::sleep(Duration::from_millis(5));
        }
    };
    let first = run();
    let old = wait();
    assert_eq!(call(&m, "data", &id, &old, "0", "abc").0, 200);
    assert_eq!(call(&m, "end", &id, &old, "3", "").0, 409);
    assert_eq!(call(&m, "fail", &id, &old, "", "").0, 200);
    assert!(first.join().unwrap().is_err());
    assert!(!job.folder.join("private.zip").exists());
    let second = run();
    let attempt = wait();
    assert_ne!(old, attempt);
    assert_eq!(call(&m, "data", &id, &old, "0", "abc").0, 410);
    assert_eq!(call(&m, "data", &id, &attempt, "0", "abc").0, 200);
    assert_eq!(call(&m, "data", &id, &attempt, "0", "abc").0, 409);
    assert_eq!(call(&m, "data", &id, &attempt, "3", "defg").0, 409);
    assert_eq!(call(&m, "data", &id, &attempt, "3", "def").0, 200);
    while call(&m, "end", &id, &attempt, "6", "").0 == 429 {
        thread::sleep(Duration::from_millis(5));
    }
    let (name, len, folder, _) = second.join().unwrap()?;
    assert_eq!(len, 6);
    assert_eq!(name, "private.zip");
    assert_eq!(fs::read(folder.join(name))?, b"abcdef");
    assert_eq!(m.lock().unwrap().jobs[0].bytes, 6);
    Ok(())
}

#[test]
fn pause_interrupts_waiting_for_the_browser() -> Result<()> {
    let tmp = Sandbox::new();
    let m = tmp.queue();
    let (_, id) = call(&m, "prompt", "", "", "", FILE);
    let job = {
        let mut q = m.lock().unwrap();
        let input = q.prompts.pop_front().unwrap().pop().unwrap();
        q.add(input)?;
        q.jobs[0].status = Status::Running;
        q.jobs[0].clone()
    };
    let shared = m.clone();
    let handle = thread::spawn(move || manager::run(&shared, &job, 8));
    let start = std::time::Instant::now();
    while call(&m, "poll", &id, "", "", "").0 != 200 {
        assert!(start.elapsed().as_secs() < 5);
        thread::sleep(std::time::Duration::from_millis(5));
    }
    m.lock().unwrap().action("pause", "")?;
    assert!(handle.join().unwrap().is_err());
    assert_eq!(call(&m, "poll", &id, "", "", "").0, 202);
    m.lock().unwrap().action("rotate", "")?;
    assert_eq!(call(&m, "poll", &id, "", "", "").0, 410);
    Ok(())
}
