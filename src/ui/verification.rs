use super::*;
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

#[derive(Default)]
pub(super) struct Verification {
    expected: String,
    pending: Option<mpsc::Receiver<anyhow::Result<String>>>,
    cancel: Arc<AtomicBool>,
    result: Option<anyhow::Result<String>>,
}

impl Drop for Verification {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Verification {
    pub(super) fn form(&mut self, ui: &mut Ui, j: &Job, c: Palette) {
        ui.label(RichText::new(&j.name).font(bold(16.)));
        preferences::hint(
            ui,
            tr!(
                "Dùng mã do nhà phát hành cung cấp để đối chiếu với tệp đã lưu.",
                "Compare the saved file with the hash provided by the publisher."
            ),
            c,
        );
        ui.add(
            TextEdit::singleline(&mut self.expected)
                .desired_width(f32::INFINITY)
                .hint_text(tr!(
                    "Dán mã SHA-256 để đối chiếu (tùy chọn)",
                    "Paste expected SHA-256 (optional)"
                )),
        );
        let expected = self.expected.trim();
        let valid = expected.len() == 64 && expected.bytes().all(|b| b.is_ascii_hexdigit());
        if !expected.is_empty() && !valid {
            ui.colored_label(
                c.red,
                tr!(
                    "Mã SHA-256 cần đúng 64 ký tự từ 0–9 và a–f.",
                    "Enter exactly 64 hexadecimal digits (0–9, a–f)."
                ),
            );
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr!("Đang đọc tệp…", "Reading file…"));
                        if ui.button(tr!("Dừng", "Stop")).clicked() {
                            self.cancel.store(true, Ordering::Relaxed);
                        }
                    });
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                    return;
                }
                result => {
                    self.pending = None;
                    self.result = Some(result.unwrap_or_else(|_| {
                        Err(anyhow::anyhow!(tr!(
                            "Không nhận được kết quả.",
                            "No result received."
                        )))
                    }));
                }
            }
        }
        if let Some(result) = &self.result {
            match result {
                Ok(digest) => {
                    ui.add(
                        Label::new(RichText::new(digest).monospace())
                            .wrap()
                            .selectable(true),
                    );
                    if valid {
                        if expected.eq_ignore_ascii_case(digest) {
                            ui.colored_label(
                                c.success,
                                tr!("Mã SHA-256 khớp.", "SHA-256 matches."),
                            );
                        } else {
                            ui.colored_label(
                                c.red,
                                tr!(
                                    "Mã SHA-256 không khớp. Hãy kiểm tra nguồn trước khi mở tệp.",
                                    "SHA-256 mismatch. Check the source before opening this file."
                                ),
                            );
                        }
                    }
                }
                Err(e) => {
                    ui.colored_label(c.red, format!("{e:#}"));
                }
            }
        }
        ui.horizontal(|ui| {
            let (area, _) = ui.allocate_exact_size(vec2(155., 34.), Sense::hover());
            if chip(
                ui,
                area,
                "",
                tr!("Tính SHA-256", "Calculate SHA-256"),
                true,
                c,
            )
            .clicked()
            {
                let job = j.clone();
                self.cancel = Arc::default();
                let cancel = self.cancel.clone();
                let (tx, rx) = mpsc::channel();
                self.pending = Some(rx);
                self.result = None;
                std::thread::spawn(move || {
                    let _ = tx.send(job.sha256(&cancel));
                });
            }
            if let Some(Ok(digest)) = &self.result
                && ui.button(tr!("Sao chép", "Copy")).clicked()
            {
                ui.ctx().copy_text(digest.clone());
            }
        });
    }
}

#[derive(Clone)]
struct FreeSpace {
    path: PathBuf,
    checked: std::time::Instant,
    value: Arc<OnceLock<Option<u64>>>,
}

pub(super) fn free_space(ui: &mut Ui, folder: &std::path::Path, c: Palette) {
    if folder.as_os_str().is_empty() {
        return;
    }
    let id = ui.next_auto_id().with("free-space");
    let cache = ui
        .data_mut(|d| d.get_temp::<FreeSpace>(id))
        .filter(|s| {
            s.path == folder
                && (s.value.get().is_none() || s.checked.elapsed() < Duration::from_secs(15))
        })
        .unwrap_or_else(|| {
            let entry = FreeSpace {
                path: folder.into(),
                checked: std::time::Instant::now(),
                value: Arc::default(),
            };
            ui.data_mut(|d| d.insert_temp(id, entry.clone()));
            let task = entry.clone();
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                let _ = task.value.set(crate::space::available(&task.path).ok());
                ctx.request_repaint();
            });
            entry
        });
    let label = match cache.value.get() {
        Some(Some(n)) => tr_format!("Còn trống {}", "{} free", bytes(*n)),
        Some(None) => tr!("Chưa xác định được dung lượng trống", "Free space unknown").into(),
        None => tr!("Đang kiểm tra dung lượng…", "Checking free space…").into(),
    };
    preferences::hint(ui, &label, c);
}
