use super::*;
use std::collections::HashSet;

fn decode(bytes: &[u8]) -> Result<Manager> {
    let queue: Manager = serde_json::from_slice(bytes).context(tr!(
        "Không đọc được lịch sử tải",
        "Could not read download history"
    ))?;
    if let Some(daily) = queue.settings.daily {
        daily.validate()?;
    }
    let mut ids = HashSet::new();
    for job in &queue.jobs {
        let id = Uuid::parse_str(&job.id)
            .context(tr!("ID lượt tải không hợp lệ", "Invalid download ID"))?;
        ensure!(
            ids.insert(id),
            tr!("Trùng ID lượt tải", "Duplicate download ID")
        );
    }
    Ok(queue)
}

fn write_atomic(path: &Path, temp: &Path, bytes: &[u8]) -> Result<()> {
    fs::write(temp, bytes)?;
    fs::rename(temp, path)?;
    Ok(())
}

impl Manager {
    pub(super) fn read_history(path: &Path) -> Result<Option<(Self, bool)>> {
        let backup = path.with_extension("bak");
        let primary = if path.try_exists()? {
            let bytes = fs::read(path)?;
            match decode(&bytes) {
                Ok(queue) => return Ok(Some((queue, false))),
                Err(error) if !backup.try_exists()? => return Err(error),
                Err(_) => Some(bytes),
            }
        } else if !backup.try_exists()? {
            return Ok(None);
        } else {
            None
        };
        let mut queue = decode(&fs::read(&backup)?).context(tr!(
            "Không thể khôi phục hàng đợi từ bản sao. Các tệp vẫn được giữ nguyên.",
            "Could not restore queue from backup. Files preserved."
        ))?;
        if let Some(bytes) = primary {
            let damaged = path.with_extension(format!("corrupt-{}.json", Uuid::new_v4()));
            use std::io::Write;
            let mut file = fs::File::create_new(damaged)?;
            file.write_all(&bytes)?;
            file.sync_all()?;
        }
        // A stale mirror must never reinstate a previously revoked pairing.
        queue.token = Uuid::new_v4().simple().to_string();
        Ok(Some((queue, true)))
    }

    pub fn save(&mut self) -> Result<()> {
        let data = serde_json::to_vec(self)?;
        write_atomic(&self.path, &self.path.with_extension("tmp"), &data)?;
        // The primary has committed. A backup failure must not roll back live jobs.
        if write_atomic(
            &self.path.with_extension("bak"),
            &self.path.with_extension("bak.tmp"),
            &data,
        )
        .is_err()
        {
            let notice = tr!(
                "Đã lưu hàng đợi nhưng chưa cập nhật được bản sao dự phòng.",
                "Queue saved, but the backup could not be updated."
            );
            if !self.warning.contains(notice) {
                if !self.warning.is_empty() {
                    self.warning.push(' ');
                }
                self.warning.push_str(notice);
            }
        }
        Ok(())
    }
}
