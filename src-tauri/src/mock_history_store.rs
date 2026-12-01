//! Bounded, versioned, display-only storage for the development mock.
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const LIMIT: usize = 32;
const MAX_BYTES: u64 = 256 * 1024;
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u64::MAX as u128) as u64
}
pub(crate) struct MockHistoryStore {
    path: PathBuf,
    run: String,
    records: Vec<Value>,
    _lock: fs::File,
    warning: Option<String>,
    marker: Option<PathBuf>,
}
impl MockHistoryStore {
    pub(crate) fn open(dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(dir).map_err(|e| format!("모의 기록 경로 오류: {e}"))?;
        let mut lock_options = fs::OpenOptions::new();
        lock_options.read(true).write(true).create(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            lock_options.mode(0o600);
        }
        let lock = lock_options
            .open(dir.join("mock-command-history-v1.lock"))
            .map_err(|e| format!("모의 기록 잠금 오류: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;
            if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
                return Err("다른 앱이 모의 기록을 사용 중".into());
            }
        }
        let interrupted = fs::read_dir(dir)
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .filter(|entry| {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                name.starts_with("mock-command-history-v1.") && name.ends_with(".tmp")
            })
            .count();
        if interrupted >= 4 {
            return Err("중단된 모의 기록 임시 파일 한도 초과 · 원본 확인 필요".into());
        }
        let mut warning = (interrupted > 0).then(|| "이전 기록 저장이 중단되어 일부 결과를 복구하지 못했을 수 있습니다. 임시 파일을 보존했습니다.".to_string());
        let path = dir.join("mock-command-history-v1.json");
        let mut records = if path.exists() {
            let metadata = fs::metadata(&path).map_err(|e| e.to_string())?;
            if !metadata.is_file() || metadata.len() > MAX_BYTES {
                return Err("모의 기록 파일 크기 또는 유형 오류".into());
            }
            let doc: Value = serde_json::from_slice(&fs::read(&path).map_err(|e| e.to_string())?)
                .map_err(|_| "모의 기록 손상".to_string())?;
            if doc.get("version").and_then(Value::as_u64) != Some(1) {
                return Err("모의 기록 버전 미지원".into());
            }
            let values = doc
                .get("records")
                .and_then(Value::as_array)
                .ok_or("모의 기록 형식 오류")?;
            if values.len() > LIMIT {
                return Err("모의 기록 개수 오류".into());
            }
            values.clone()
        } else {
            Vec::new()
        };
        for row in &mut records {
            let item = row.as_object_mut().ok_or("모의 기록 항목 손상")?;
            if item.get("run_id").and_then(Value::as_str).is_none()
                || item.get("session").and_then(Value::as_u64).is_none()
                || item.get("request_id").and_then(Value::as_u64).is_none()
                || !matches!(
                    item.get("status").and_then(Value::as_str),
                    Some(
                        "REQUESTED"
                            | "VALIDATING"
                            | "PENDING"
                            | "ACKNOWLEDGED"
                            | "COMPLETED"
                            | "REJECTED"
                            | "FAILED"
                            | "TIMEOUT"
                            | "CANCELLED"
                            | "OUTCOME_UNKNOWN"
                    )
                )
                || item.get("environment").and_then(Value::as_str) != Some("MOCK_SITL_NO_TRANSPORT")
                || item.get("system").and_then(Value::as_u64).is_none()
                || item.get("component").and_then(Value::as_u64).is_none()
                || item.get("kind").and_then(Value::as_str).is_none()
                || item.get("reason").and_then(Value::as_str).is_none()
                || item
                    .get("requested_at_ms")
                    .and_then(Value::as_u64)
                    .is_none()
                || item.get("updated_at_ms").and_then(Value::as_u64).is_none()
                || item.get("confirmed").and_then(Value::as_bool).is_none()
            {
                return Err("모의 기록 필수 항목 손상".into());
            }
            item.insert("previous_run".into(), json!(true));
            if matches!(
                item.get("status").and_then(Value::as_str),
                Some("REQUESTED" | "VALIDATING" | "PENDING" | "ACKNOWLEDGED")
            ) {
                let previous_status = item.get("status").cloned().unwrap_or(Value::Null);
                item.insert("recovered_from_status".into(), previous_status);
                item.insert("status".into(), json!("OUTCOME_UNKNOWN"));
                item.insert("updated_at_ms".into(), json!(now_ms()));
                item.insert(
                    "reason".into(),
                    json!("이전 앱 실행이 완료 전 종료되어 결과 확인 불가"),
                );
                item.insert("confirmed".into(), json!(false));
            }
        }
        let run = format!(
            "{}-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos(),
            std::process::id()
        );
        let marker_path = dir.join("mock-command-history-v1.incomplete");
        let marker = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&marker_path)
        {
            Ok(mut f) => {
                f.write_all(b"mock history run may be incomplete\n")
                    .and_then(|_| f.sync_all())
                    .map_err(|e| format!("모의 기록 실행 표식 오류: {e}"))?;
                Some(marker_path)
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                warning = Some("이전 실행의 기록 저장이 완료되었는지 확인할 수 없습니다. 일부 결과를 복구하지 못했을 수 있습니다.".into());
                None
            }
            Err(e) => return Err(format!("모의 기록 실행 표식 오류: {e}")),
        };
        Ok(Self {
            path,
            run,
            records,
            _lock: lock,
            warning,
            marker,
        })
    }
    pub(crate) fn finish(&mut self) -> Result<(), String> {
        if let Some(path) = &self.marker {
            fs::remove_file(path).map_err(|e| format!("모의 기록 종료 표식 오류: {e}"))?;
            self.marker = None;
        }
        Ok(())
    }
    pub(crate) fn warning(&self) -> Option<String> {
        self.warning.clone()
    }
    pub(crate) fn previous(&self) -> Vec<Value> {
        self.records.clone()
    }
    pub(crate) fn update(&mut self, rows: &[Value]) -> Result<(), String> {
        for row in rows {
            let session = row
                .get("session")
                .and_then(Value::as_u64)
                .ok_or("모의 세션 누락")?;
            let id = row
                .get("request_id")
                .and_then(Value::as_u64)
                .ok_or("모의 요청 누락")?;
            let idx = self.records.iter().position(|v| {
                v.get("run_id").and_then(Value::as_str) == Some(&self.run)
                    && v.get("session").and_then(Value::as_u64) == Some(session)
                    && v.get("request_id").and_then(Value::as_u64) == Some(id)
            });
            let time = now_ms();
            let mut record = row.clone();
            let obj = record.as_object_mut().ok_or("모의 기록 오류")?;
            let requested = idx
                .and_then(|i| {
                    self.records[i]
                        .get("requested_at_ms")
                        .and_then(Value::as_u64)
                })
                .or_else(|| obj.get("requested_at_ms").and_then(Value::as_u64))
                .unwrap_or(time);
            let old = idx
                .and_then(|i| self.records[i].get("status"))
                .and_then(Value::as_str);
            let new = obj
                .get("status")
                .and_then(Value::as_str)
                .ok_or("모의 상태 누락")?;
            let updated = if old == Some(new) {
                idx.and_then(|i| self.records[i].get("updated_at_ms").and_then(Value::as_u64))
                    .unwrap_or(time)
            } else {
                time
            };
            let confirmed = new == "COMPLETED";
            obj.insert("run_id".into(), json!(self.run));
            obj.insert("previous_run".into(), json!(false));
            obj.insert("requested_at_ms".into(), json!(requested));
            obj.insert("updated_at_ms".into(), json!(updated));
            obj.insert("confirmed".into(), json!(confirmed));
            if let Some(i) = idx {
                self.records[i] = record;
            } else {
                self.records.push(record);
            }
        }
        if self.records.len() > LIMIT {
            self.records.drain(..self.records.len() - LIMIT);
        }
        let bytes = serde_json::to_vec(&json!({"version":1,"records":self.records}))
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err("모의 기록 크기 초과".into());
        }
        let temp = self.path.with_extension(format!("{}.tmp", self.run));
        let mut opt = fs::OpenOptions::new();
        opt.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opt.mode(0o600);
        }
        let result = (|| -> Result<(), String> {
            let mut f = opt.open(&temp).map_err(|e| e.to_string())?;
            f.write_all(&bytes)
                .and_then(|_| f.sync_all())
                .map_err(|e| e.to_string())?;
            // Isolated GUI QA can stop this process after fsync and before rename.
            if std::env::var_os("FIRESCENE_QA_MOCK_WRITE_PAUSE").as_deref()
                == Some(std::ffi::OsStr::new("1"))
                && rows.iter().any(|row| {
                    row.get("status").and_then(Value::as_str) == Some("ACKNOWLEDGED")
                        && row.get("request_id").and_then(Value::as_u64) == Some(2)
                })
            {
                std::thread::sleep(std::time::Duration::from_secs(5));
            }
            fs::rename(&temp, &self.path).map_err(|e| e.to_string())?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incomplete_run_marker_survives_restart_until_explicit_review() {
        let path = dir("incomplete-marker");
        {
            let _store = MockHistoryStore::open(&path).unwrap();
        }
        {
            let mut store = MockHistoryStore::open(&path).unwrap();
            assert!(store.warning().is_some());
            store.finish().unwrap();
        }
        assert!(path.join("mock-command-history-v1.incomplete").exists());
        let _ = fs::remove_dir_all(path);
    }
    fn dir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "firescene-mock-store-{}-{}-{}",
            name,
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&p).unwrap();
        p
    }
    fn row(id: u64, status: &str) -> Value {
        json!({"environment":"MOCK_SITL_NO_TRANSPORT","session":1,"system":42,"component":1,"request_id":id,"kind":"ARM","status":status,"reason":"mock","recorded_at_ms":0})
    }
    #[test]
    fn completed_and_pending_recover_as_display_only() {
        let p = dir("recover");
        let mut s = MockHistoryStore::open(&p).unwrap();
        s.update(&[
            row(1, "COMPLETED"),
            row(2, "ACKNOWLEDGED"),
            row(3, "PENDING"),
        ])
        .unwrap();
        drop(s);
        let recovered = MockHistoryStore::open(&p).unwrap().previous();
        assert_eq!(recovered[0]["status"], "COMPLETED");
        assert_eq!(recovered[0]["confirmed"], true);
        for x in &recovered[1..] {
            assert_eq!(x["status"], "OUTCOME_UNKNOWN");
            assert_eq!(x["confirmed"], false);
            assert_eq!(x["previous_run"], true);
        }
        fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn every_lifecycle_state_recovers_conservatively() {
        let p = dir("states");
        let mut store = MockHistoryStore::open(&p).unwrap();
        let states = [
            "REQUESTED",
            "VALIDATING",
            "PENDING",
            "ACKNOWLEDGED",
            "REJECTED",
            "TIMEOUT",
            "CANCELLED",
            "COMPLETED",
            "OUTCOME_UNKNOWN",
        ];
        let records: Vec<Value> = states
            .iter()
            .enumerate()
            .map(|(i, state)| row(i as u64, state))
            .collect();
        store.update(&records).unwrap();
        drop(store);
        let recovered = MockHistoryStore::open(&p).unwrap().previous();
        for (i, original) in states.iter().enumerate() {
            let expected = if i < 4 { "OUTCOME_UNKNOWN" } else { original };
            assert_eq!(recovered[i]["status"], expected);
            if i < 4 {
                assert_eq!(recovered[i]["recovered_from_status"], *original);
            }
        }
        fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn bounded_history_keeps_newest_and_previous_file_survives_interrupted_temp() {
        let p = dir("bounded");
        let mut s = MockHistoryStore::open(&p).unwrap();
        for i in 0..40 {
            s.update(&[row(i, "REJECTED")]).unwrap();
        }
        fs::write(p.join("mock-command-history-v1.crashed.tmp"), b"partial").unwrap();
        drop(s);
        let reopened = MockHistoryStore::open(&p).unwrap();
        assert!(reopened.warning().is_some());
        let rows = reopened.previous();
        assert_eq!(rows.len(), 32);
        assert_eq!(rows[0]["request_id"], 8);
        drop(reopened);
        fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn corrupted_or_old_version_is_not_overwritten() {
        for data in ["{bad", "{\"version\":0,\"records\":[]}"] {
            let p = dir("corrupt");
            let file = p.join("mock-command-history-v1.json");
            fs::write(&file, data).unwrap();
            assert!(MockHistoryStore::open(&p).is_err());
            assert_eq!(fs::read_to_string(&file).unwrap(), data);
            fs::remove_dir_all(p).unwrap();
        }
    }
    #[test]
    fn failed_atomic_write_preserves_last_valid_snapshot() {
        let p = dir("write-failure");
        let mut store = MockHistoryStore::open(&p).unwrap();
        store.update(&[row(1, "COMPLETED")]).unwrap();
        let before = fs::read(&store.path).unwrap();
        let temp = store.path.with_extension(format!("{}.tmp", store.run));
        fs::create_dir(&temp).unwrap();
        assert!(store.update(&[row(2, "PENDING")]).is_err());
        assert_eq!(fs::read(&store.path).unwrap(), before);
        drop(store);
        assert_eq!(MockHistoryStore::open(&p).unwrap().previous().len(), 1);
        fs::remove_dir_all(p).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn concurrent_instances_cannot_overwrite_one_another() {
        let p = dir("lock");
        let first = MockHistoryStore::open(&p).unwrap();
        assert!(MockHistoryStore::open(&p).is_err());
        drop(first);
        assert!(MockHistoryStore::open(&p).is_ok());
        fs::remove_dir_all(p).unwrap();
    }
    #[test]
    fn inaccessible_storage_fails_closed() {
        let p = dir("inaccessible");
        let file = p.join("file");
        fs::write(&file, b"x").unwrap();
        assert!(MockHistoryStore::open(&file).is_err());
        fs::remove_dir_all(p).unwrap();
    }
}
