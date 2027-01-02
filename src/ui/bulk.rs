use super::{preferences::hint, *};
use crate::manager::{Priority, clean_name, parse_url};
use anyhow::{Context as _, Result, ensure};
use std::{
    collections::{HashMap, HashSet},
    io::Read,
    path::Path,
};

#[derive(Default)]
pub(super) struct Options {
    id: String,
    priority: Priority,
    limit: u32,
    lanes: Option<usize>,
}
fn rate(ui: &mut Ui, limit: &mut u32) {
    ui.add(DragValue::new(limit).range(0..=1_048_576).suffix(" KiB/s"))
        .on_hover_text(tr!(
            "Bấm để nhập tốc độ. Đặt 0 để bỏ giới hạn.",
            "Click to enter a speed. Set to 0 for no limit."
        ));
    if ui
        .selectable_label(*limit == 0, tr!("Không giới hạn", "Unlimited"))
        .clicked()
    {
        *limit = 0;
    }
}
impl Options {
    pub(super) fn advanced(&mut self, ui: &mut Ui, default_lanes: usize, c: Palette) {
        let mut lanes = self.lanes.unwrap_or(default_lanes.clamp(1, 16));
        CollapsingHeader::new(tr!("Cài đặt nâng cao", "Advanced settings"))
            .open(self.lanes.is_none().then_some(false))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    download_form::caption(
                        ui,
                        "network",
                        tr!("Số luồng tối đa", "Max connections"),
                        c,
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        for n in [16, 8, 4] {
                            ui.selectable_value(&mut lanes, n, n.to_string());
                        }
                        ui.spacing_mut().slider_width = 161.;
                        ui.add(Slider::new(&mut lanes, 1..=16)).on_hover_text(tr!(
                            "Giới hạn cho mỗi tệp. Số luồng thực tế tùy kích thước tệp và máy chủ.",
                            "Per file. The actual number depends on the file size and server."
                        ));
                    });
                });
                ui.add_space(4.);
                self.fields(ui);
            });
        self.lanes = Some(lanes);
    }
    fn fields(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(tr!("Ưu tiên", "Priority"));
            for (p, t) in [
                (Priority::High, tr!("Cao", "High")),
                (Priority::Normal, tr!("Bình thường", "Normal")),
                (Priority::Low, tr!("Thấp", "Low")),
            ] {
                ui.selectable_value(&mut self.priority, p, t);
            }
        });
        ui.horizontal(|ui| {
            ui.label(tr!("Tốc độ mỗi tệp", "Speed per file"));
            rate(ui, &mut self.limit);
        });
    }
    pub(super) fn apply(&self, input: &mut Input) {
        input.lane_limit = self.lanes;
        input.limit_kib = self.limit;
        input.priority = self.priority;
    }
}
impl Desktop {
    pub(super) fn tuning(&mut self, ui: &mut Ui, j: &Job, c: Palette) {
        if self.options.id != j.id {
            self.options = Options {
                id: j.id.clone(),
                priority: j.priority,
                limit: j.limit_kib,
                lanes: j.lane_limit,
            };
        }
        ui.collapsing(
            tr!("Ưu tiên và tốc độ", "Priority and speed"),
            |ui| {
                self.options.fields(ui);
                if j.media {
                    hint(
                        ui,
                        tr!(
                            "Tạm dừng lượt tải qua yt-dlp trước khi đổi tốc độ.",
                            "Pause yt-dlp downloads before changing the speed."
                        ),
                        c,
                    );
                }
                let changed =
                    (j.priority, j.limit_kib) != (self.options.priority, self.options.limit);
                if ui
                    .add_enabled(changed, Button::new(tr!("Lưu thay đổi", "Save changes")))
                    .clicked()
                {
                    let r = self.manager.lock().unwrap().tune(
                        &j.id,
                        self.options.priority,
                        self.options.limit,
                    );
                    if self.result(r) {
                        self.message.clear();
                    }
                }
            },
        );
    }
}
pub(super) fn global(ui: &mut Ui, limit: &mut u32, c: Palette) {
    ui.horizontal(|ui| {
        ui.label(tr!("Tổng tốc độ tải", "Total download speed"));
        rate(ui, limit);
    });
    ui.horizontal(|ui| {
        for mib in [1, 2, 5, 10, 20] {
            ui.selectable_value(limit, mib * 1024, format!("{mib} MiB/s"));
        }
    });
    hint(
        ui,
        tr!(
            "Các luồng HTTP dùng chung hạn mức. Tốc độ mới áp dụng ngay khi lưu.",
            "HTTP connections share this limit. Changes take effect when saved."
        ),
        c,
    );
    hint(
        ui,
        tr!(
            "yt-dlp nhận một phần theo số lượt tải song song. Tạm dừng các lượt qua yt-dlp trước khi đổi giới hạn chung.",
            "yt-dlp gets a share based on the number of parallel downloads. Pause yt-dlp downloads before changing the global limit."
        ),
        c,
    );
}

const MAX_TEXT: usize = 256 * 1024;
#[test]
fn bulk_txt_limits_and_duplicates() -> Result<()> {
    use std::fs;
    let base = std::env::temp_dir().join(format!("sudm-txt-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&base)?;
    let file = base.join("list.txt");
    let mut form = Bulk {
        numbered: true,
        prefix: "Bài".into(),
        folder: Some(base.clone()),
        ..Default::default()
    };
    fs::write(
        &file,
        "\u{feff}https://example.org/old.zip\r\nhttps://example.org/new?id=1\r\nhttps://example.org/new?id=2\r\nhttps://example.org/new?id=2#part\nftp://example.org\n",
    )?;
    form.import(&file)?;
    form.parse();
    let manager = crate::manager::Manager::load(base.join("queue.json"))?;
    let mut q = manager.lock().unwrap();
    q.add(Input {
        url: "https://example.org/old.zip".into(),
        ..Default::default()
    })?;
    let opts = Options {
        limit: 99,
        priority: Priority::Low,
        ..Default::default()
    };
    let items = form.inputs(form.fresh(&q.jobs), &opts)?;
    assert_eq!((items.len(), form.invalid, form.duplicates), (2, 1, 1));
    assert!(q.add_batch(items, None)?.is_empty());
    assert!(form.fresh(&q.jobs).is_empty());
    let j = &mut q.jobs[1];
    j.set_name("pic.jpg".into());
    assert_eq!(j.name, "Bài 001.jpg");
    assert_eq!(j.folder, base);
    assert_eq!((j.priority, j.limit_kib), (Priority::Low, 99));
    let mut merge = Bulk {
        text: "https://example.org/a.png\nhttps://example.org/b.png".into(),
        ..Default::default()
    };
    merge.parse();
    let mut pages = merge.inputs(merge.fresh(&q.jobs), &opts)?;
    for page in &mut pages {
        page.convert = crate::convert::Target::Merge;
    }
    assert!(q.add_batch(pages, None)?.is_empty());
    assert!(merge.fresh(&q.jobs).is_empty());
    q.jobs[0].status = Done;
    assert_eq!(merge.fresh(&q.jobs).len(), 2);
    fs::write(&file, [0xff, 0xfe])?;
    assert!(form.import(&file).is_err());
    fs::write(&file, vec![0; MAX_TEXT + 1])?;
    assert!(form.import(&file).is_err());
    form.text = (0..129)
        .map(|n| format!("https://example.org/{n}\n"))
        .collect();
    form.parse();
    assert!(form.inputs(form.fresh(&[]), &opts).is_err());
    form.parsed.pop();
    assert_eq!(form.inputs(form.fresh(&[]), &opts)?.len(), 128);
    form.prefix = "../".into();
    assert!(form.inputs(form.fresh(&[]), &opts).is_err());
    fs::remove_dir_all(base)?;
    Ok(())
}
#[derive(Default)]
pub(super) struct Bulk {
    pub(super) list: batch::List,
    names: HashMap<String, String>,
    pub(super) targets: [crate::convert::Target; 5],
    text: String,
    prefix: String,
    numbered: bool,
    pub(super) hold: bool,
    folder: Option<PathBuf>,
    focus_set: bool,
    issue: String,
    parsed: Vec<(String, bool)>,
    duplicates: usize,
    invalid: usize,
}
impl Bulk {
    fn import(&mut self, path: &Path) -> Result<()> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .context(tr!("Không mở được tệp TXT", "Could not open the TXT file"))?
            .take(MAX_TEXT as u64 + 1)
            .read_to_end(&mut bytes)?;
        let sep = if self.text.is_empty() { "" } else { "\n" };
        ensure!(
            bytes.len() + self.text.len() + sep.len() <= MAX_TEXT,
            tr!("Danh sách vượt 256 KiB.", "The list exceeds 256 KiB.")
        );
        let s = std::str::from_utf8(&bytes).context(tr!(
            "Hãy lưu tệp TXT dưới dạng UTF-8.",
            "Save the TXT file as UTF-8."
        ))?;
        self.text.push_str(sep);
        self.text.push_str(s.trim_start_matches('\u{feff}'));
        Ok(())
    }
    fn parse(&mut self) {
        self.parsed.clear();
        self.invalid = 0;
        self.duplicates = 0;
        if self.text.len() > MAX_TEXT {
            return;
        }
        self.list = Default::default();
        let mut seen = HashSet::new();
        for raw in self.text.trim_start_matches('\u{feff}').split_whitespace() {
            let Ok(url) = parse_url(raw) else {
                self.invalid += 1;
                continue;
            };
            if !seen.insert(url.to_string()) {
                self.duplicates += 1;
                continue;
            }
            self.parsed
                .push((url.to_string(), crate::manager::is_media(&url)));
        }
        self.names.retain(|url, _| seen.contains(url));
    }
    fn fresh<'a>(&'a self, jobs: &[Job]) -> Vec<&'a str> {
        let mut pending = HashSet::new();
        for job in jobs
            .iter()
            .filter(|j| j.status != Done && j.output == Default::default())
        {
            pending.extend(job.source_urls().map(|url| (url, job.media)));
        }
        self.parsed
            .iter()
            .filter(|(url, media)| !pending.contains(&(url.as_str(), *media)))
            .map(|(url, _)| url.as_str())
            .collect()
    }
    fn inputs(&self, urls: Vec<&str>, opts: &Options) -> Result<Vec<Input>> {
        ensure!(
            self.text.len() <= MAX_TEXT,
            tr!("Danh sách vượt 256 KiB.", "The list exceeds 256 KiB.")
        );
        ensure!(
            (1..=128).contains(&urls.len()),
            tr!(
                "Cần từ 1 đến 128 liên kết mới hợp lệ.",
                "Enter 1 to 128 new valid links."
            )
        );
        let prefix = self.prefix.trim();
        if self.numbered {
            ensure!(
                !prefix.contains('.')
                    && prefix.chars().count() <= 100
                    && (prefix.is_empty() || clean_name(prefix) == prefix),
                tr!(
                    "Tiền tố tối đa 100 ký tự, không có dấu chấm hoặc ký tự cấm trong tên tệp.",
                    "Use up to 100 characters without periods or invalid file name characters."
                )
            );
        }
        Ok(urls
            .into_iter()
            .enumerate()
            .map(|(i, url)| {
                let mut item = Input {
                    url: url.into(),
                    mode: "auto".into(),
                    hold: self.hold,
                    custom_folder: self.folder.clone(),
                    custom_name: self.numbered.then(|| {
                        format!(
                            "{}{:03}",
                            if prefix.is_empty() {
                                String::new()
                            } else {
                                format!("{prefix} ")
                            },
                            i + 1
                        )
                    }),
                    ..Default::default()
                };
                opts.apply(&mut item);
                item
            })
            .collect())
    }
    pub(super) fn form(
        &mut self,
        ui: &mut Ui,
        manager: &Shared,
        opts: &mut Options,
        c: Palette,
    ) -> Result<Vec<Input>> {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label(tr!(
                "Dán liên kết HTTP/HTTPS, mỗi dòng một liên kết",
                "Paste HTTP/HTTPS links, one per line"
            ));
            if ui.button(tr!("Nhập TXT…", "Import TXT…")).clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("TXT", &["txt"])
                    .pick_file()
            {
                match self.import(&path) {
                    Ok(()) => changed = true,
                    Err(e) => self.issue = format!("{e:#}"),
                }
            }
        });
        ScrollArea::vertical()
            .id_salt("links")
            .max_height(105.)
            .show(ui, |ui| {
                let response = ui.add(
                    TextEdit::multiline(&mut self.text)
                        .desired_width(f32::INFINITY)
                        .desired_rows(4)
                        .hint_text(tr!(
                            "Tối đa 128 liên kết mới · TXT UTF-8 · 256 KiB",
                            "Up to 128 new links · UTF-8 TXT · 256 KiB"
                        )),
                );
                if !self.focus_set {
                    response.request_focus();
                    self.focus_set = true;
                }
                changed |= response.changed();
            });
        if changed {
            self.issue.clear();
            self.parse();
        }
        if !self.issue.is_empty() {
            ui.colored_label(c.red, &self.issue);
        }
        let (default, lanes) = {
            let q = manager.lock().unwrap();
            (q.settings.folder.clone(), q.settings.lanes)
        };
        conversion::folder(ui, manager, &mut self.folder, &default, true, c);
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.numbered, tr!("Đánh số từ 001", "Number from 001"));
            if self.numbered {
                ui.add(
                    TextEdit::singleline(&mut self.prefix)
                        .hint_text(tr!("Tiền tố tùy chọn", "Optional prefix"))
                        .char_limit(100),
                );
            }
        });
        opts.advanced(ui, lanes, c);
        ui.checkbox(
            &mut self.hold,
            tr!(
                "Xếp hàng để tải sau · Chờ bấm Tiếp tục",
                "Queue for later · Wait for Resume"
            ),
        );
        let fresh = self.fresh(&manager.lock().unwrap().jobs);
        hint(
            ui,
            &tr_format!(
                "{} mới  ·  {} trùng  ·  {} không hợp lệ",
                "{} new  ·  {} duplicates  ·  {} invalid",
                fresh.len(),
                self.duplicates + self.parsed.len() - fresh.len(),
                self.invalid
            ),
            c,
        );
        let mut items = self.inputs(fresh, opts)?;
        conversion::groups(ui, &mut items, &mut self.targets, c);
        if self.numbered {
            self.list = Default::default();
        } else {
            for item in &mut items {
                item.custom_name = self.names.get(&item.url).cloned();
            }
            self.list.show(ui, &mut items, false, c);
            for item in &items {
                if let Some(name) = &item.custom_name {
                    self.names.insert(item.url.clone(), name.clone());
                }
            }
            ensure!(
                !self.list.invalid(),
                tr!("Hãy kiểm tra tên tệp.", "Check the file name.")
            );
        }
        conversion::requirements(ui, &items, c);
        Ok(items)
    }
}
