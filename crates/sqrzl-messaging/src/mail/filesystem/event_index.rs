//! Transactional SES intent ownership and secondary indexes with bounded page reads.
use super::{
    fs, io_err, ses_event_bytes, validate_segment, Digest, Error, FilesystemMailStore, Mutex,
    PathBuf, Result, SesEventRecord, Sha256, SES_EVENTS_DIR,
};
use crate::mail::ses_events::{EventCursor, SesEventPage};
use midge::{
    Bytes, Engine, MemoryBudget, MidgeError, OpenOptions, Query, Transaction, TransactionMode,
    WriteOptions,
};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock, Weak};
use std::time::{Duration, Instant};

mod queues;

const RECORDS: &str = "record/";
const RECORD_TAILS: &str = "tail/";
const ORDER: &str = "order/";
const MESSAGES: &str = "message/";
const MAX_RECORD_BYTES: usize = 64 * 1024 * 1024;
// Leave room for keys and framing in both the log and table entries.
const RECORD_PART_BYTES: usize = MAX_RECORD_BYTES / 2;
const PAGE_BYTES: usize = 8 * 1024 * 1024;
const LEASE_TTL: Duration = Duration::from_secs(10);
const LEASE_RECOVERY_TIMEOUT: Duration = Duration::from_secs(20);
type Databases = Mutex<HashMap<PathBuf, Weak<EventIndex>>>;
static DATABASES: OnceLock<Databases> = OnceLock::new();

pub(super) struct EventIndex {
    database: Engine,
    writer: Mutex<()>,
    changed: tokio::sync::Notify,
    #[cfg(test)]
    root: PathBuf,
}
impl Drop for EventIndex {
    fn drop(&mut self) {
        if let Err(failure) = self.database.shutdown(std::time::Duration::from_secs(5)) {
            tracing::warn!(%failure, "failed to close SES event index");
        }
    }
}

fn error(error: impl std::fmt::Display) -> Error {
    tracing::warn!(detail = %error, "SES event storage operation failed");
    Error::InternalError("SES event storage operation failed".into())
}
fn order_key(event: &SesEventRecord) -> String {
    format!(
        "{}/{}",
        event.created_at.format("%Y%m%dT%H%M%S%.9fZ"),
        event.event_id
    )
}
fn message_prefix(message_id: &str) -> String {
    format!("{}/", hex::encode(Sha256::digest(message_id.as_bytes())))
}
fn message_key(event: &SesEventRecord) -> String {
    message_prefix(&event.message_id) + &order_key(event)
}

fn payload(tx: &Transaction, id: &[u8]) -> Result<Option<Bytes>> {
    let key = [RECORDS.as_bytes(), id].concat();
    let Some(head) = tx.get(&key).map_err(error)? else {
        return Ok(None);
    };
    if head.len() == RECORD_PART_BYTES {
        let tail_key = [RECORD_TAILS.as_bytes(), id].concat();
        if let Some(tail) = tx.get(&tail_key).map_err(error)? {
            return Ok(Some([head.as_ref(), tail.as_ref()].concat().into()));
        }
    }
    Ok(Some(head))
}

impl FilesystemMailStore {
    pub(super) fn event_index(&self) -> Result<Arc<EventIndex>> {
        if let Some(index) = self.event_index.get() {
            return Ok(index.clone());
        }
        let root = fs::canonicalize(&self.root).map_err(|failure| io_err(&failure))?;
        let mut databases = DATABASES
            .get_or_init(Mutex::default)
            .lock()
            .map_err(error)?;
        databases.retain(|_, index| index.strong_count() != 0);
        let index = if let Some(index) = databases.get(&root).and_then(Weak::upgrade) {
            index
        } else {
            let options = OpenOptions::local(root.join(SES_EVENTS_DIR))
                .memory_budget(MemoryBudget::Bytes(320 * 1024 * 1024))
                .transaction_memory_pool_size(MAX_RECORD_BYTES + PAGE_BYTES)
                .lease_ttl(LEASE_TTL)
                .lease_clock_skew_tolerance(Duration::from_secs(1))
                .build()
                .map_err(error)?;
            let index = Arc::new(EventIndex {
                database: open_engine(&options, LEASE_RECOVERY_TIMEOUT).map_err(error)?,
                writer: Mutex::new(()),
                changed: tokio::sync::Notify::new(),
                #[cfg(test)]
                root: root.clone(),
            });
            fs::File::open(&root)
                .and_then(|file| file.sync_all())
                .map_err(|failure| io_err(&failure))?;
            databases.insert(root, Arc::downgrade(&index));
            index
        };
        let _ = self.event_index.set(index.clone());
        Ok(index)
    }
}

fn open_engine(
    options: &OpenOptions,
    timeout: Duration,
) -> std::result::Result<Engine, MidgeError> {
    let deadline = Instant::now() + timeout;
    loop {
        match Engine::open(options.clone()) {
            Err(MidgeError::LeaseHeld(_)) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(100));
            }
            result => return result,
        }
    }
}

impl EventIndex {
    fn transaction(&self, mode: TransactionMode) -> Result<Transaction> {
        let family = self
            .database
            .get_column_family("default")
            .ok_or_else(|| error("missing default column family"))?;
        self.database.begin_tx(family.id(), mode).map_err(error)
    }

    pub(super) fn check_ready(&self) -> Result<()> {
        self.transaction(TransactionMode::ReadOnly)?;
        Ok(())
    }

    pub(super) fn get(&self, id: &str) -> Result<SesEventRecord> {
        let read = self.transaction(TransactionMode::ReadOnly)?;
        let bytes = payload(&read, id.as_bytes())?.ok_or(Error::MessageNotFound)?;
        serde_json::from_slice(&bytes).map_err(error)
    }

    pub(super) fn put(
        &self,
        event: &SesEventRecord,
        create_only: bool,
    ) -> Result<Option<SesEventRecord>> {
        validate_segment(&event.event_id)?;
        let mut bytes = ses_event_bytes(event)?;
        if bytes.len() > MAX_RECORD_BYTES {
            return Err(Error::CaptureTooLarge);
        }
        let _writer = self.writer.lock().map_err(error)?;
        let mut write = self.transaction(TransactionMode::ReadWrite)?;
        let key = format!("{RECORDS}{}", event.event_id).into_bytes();
        let prior_payload = payload(&write, event.event_id.as_bytes())?;
        let prior: Option<SesEventRecord> = prior_payload
            .as_ref()
            .map(|bytes| serde_json::from_slice(bytes).map_err(error))
            .transpose()?;
        if create_only && prior.is_some() {
            return Ok(prior);
        }
        let enqueue = event.state == crate::mail::ses_events::SesEventState::Completed
            && prior.as_ref().is_some_and(|prior| {
                prior.state == crate::mail::ses_events::SesEventState::Pending
            })
            && queues::enqueue(&mut write, event)?;
        if let Some(prior) = prior {
            write
                .delete(format!("{ORDER}{}", order_key(&prior)).into_bytes())
                .map_err(error)?;
            write
                .delete(format!("{MESSAGES}{}", message_key(&prior)).into_bytes())
                .map_err(error)?;
        }
        let tail_key = format!("{RECORD_TAILS}{}", event.event_id).into_bytes();
        if bytes.len() > RECORD_PART_BYTES {
            let tail = bytes.split_off(RECORD_PART_BYTES);
            write.put(tail_key, tail, None).map_err(error)?;
        } else if prior_payload.is_some_and(|payload| payload.len() > RECORD_PART_BYTES) {
            write.delete(tail_key).map_err(error)?;
        }
        write.put(key, bytes, None).map_err(error)?;
        write
            .put(
                format!("{ORDER}{}", order_key(event)).into_bytes(),
                event.event_id.as_bytes().to_vec(),
                None,
            )
            .map_err(error)?;
        write
            .put(
                format!("{MESSAGES}{}", message_key(event)).into_bytes(),
                event.event_id.as_bytes().to_vec(),
                None,
            )
            .map_err(error)?;
        #[cfg(test)]
        {
            if self.root.join(".ses-writes-fail").is_file() {
                return Err(error("injected SES index persistence failure"));
            }
            crash_point("before_commit");
        }
        write.commit(WriteOptions::sync()).map_err(error)?;
        if enqueue {
            self.changed.notify_waiters();
        }
        #[cfg(test)]
        crash_point("after_commit");
        Ok(None)
    }
    pub(super) fn page(
        &self,
        message_id: Option<&str>,
        after: Option<&str>,
        limit: usize,
    ) -> Result<SesEventPage> {
        if !(1..=500).contains(&limit) {
            return Err(Error::InvalidRequest(
                "limit must be between 1 and 500".into(),
            ));
        }
        let cursor = after
            .map(serde_json::from_str::<EventCursor>)
            .transpose()
            .map_err(|_| Error::InvalidRequest("invalid SES event cursor".into()))?;
        if cursor
            .as_ref()
            .is_some_and(|cursor| cursor.message_id.as_deref() != message_id)
        {
            return Err(Error::InvalidRequest(
                "SES event cursor does not match message filter".into(),
            ));
        }
        let prefix = message_id.map_or_else(
            || ORDER.to_owned(),
            |id| format!("{MESSAGES}{}", message_prefix(id)),
        );
        let mut query = Query::new().prefix(prefix.clone().into()).limit(limit + 1);
        if let Some(cursor) = cursor {
            let start = format!(
                "{}{}/{}\0",
                prefix,
                cursor.created_at.format("%Y%m%dT%H%M%S%.9fZ"),
                cursor.event_id
            );
            query = query.start_key(start.into());
        }
        let read = self.transaction(TransactionMode::ReadOnly)?;
        let mut items = Vec::new();
        let mut bytes = 0;
        let mut more = false;
        for row in read.scan(&query).map_err(error)? {
            let (_, id) = row.map_err(error)?;
            if items.len() == limit {
                more = true;
                break;
            }
            let payload = payload(&read, &id)?.ok_or_else(|| {
                Error::InternalError("SES index references a missing event".into())
            })?;
            if !items.is_empty() && bytes + payload.len() > PAGE_BYTES {
                more = true;
                break;
            }
            bytes += payload.len();
            let event: SesEventRecord = serde_json::from_slice(&payload).map_err(error)?;
            if message_id.is_some_and(|id| id != event.message_id) {
                return Err(Error::InternalError(
                    "SES message index identity mismatch".into(),
                ));
            }
            items.push(event);
        }
        let next = if more {
            items
                .last()
                .map(|event| {
                    serde_json::to_string(&EventCursor {
                        message_id: message_id.map(str::to_owned),
                        created_at: event.created_at,
                        event_id: event.event_id.clone(),
                    })
                    .map_err(error)
                })
                .transpose()?
        } else {
            None
        };
        Ok(SesEventPage { items, next })
    }
    #[cfg(test)]
    pub(super) fn remove_for_test(&self, id: &str) -> Result<()> {
        let _writer = self.writer.lock().map_err(error)?;
        let event = self.get(id)?;
        let mut write = self.transaction(TransactionMode::ReadWrite)?;
        write
            .delete(format!("{RECORDS}{id}").into_bytes())
            .map_err(error)?;
        write
            .delete(format!("{RECORD_TAILS}{id}").into_bytes())
            .map_err(error)?;
        write
            .delete(format!("{ORDER}{}", order_key(&event)).into_bytes())
            .map_err(error)?;
        write
            .delete(format!("{MESSAGES}{}", message_key(&event)).into_bytes())
            .map_err(error)?;
        write.commit(WriteOptions::sync()).map_err(error)
    }
}
#[cfg(test)]
fn crash_point(phase: &str) {
    if std::env::var("SQRZL_TEST_SES_INDEX_PHASE").as_deref() == Ok(phase) {
        std::process::exit(73);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::MailStore;
    use chrono::Utc;
    fn sample(id: &str) -> SesEventRecord {
        serde_json::from_value(serde_json::json!({"event_id":id,"message_id":"message","event_type":"Delivery","created_at":Utc::now(),"state":"pending","record":{},"notification":{}})).unwrap()
    }
    #[test]
    fn should_recover_in_flight_queue_messages_after_reopening_the_store() {
        // Arrange
        let root = std::env::temp_dir().join(format!("sqrzl-ses-queue-{}", uuid::Uuid::new_v4()));
        let store = FilesystemMailStore::open(&root).unwrap();
        let queues = store.ses_queues().unwrap();
        queues.ensure("mail-events").unwrap();
        let mut event = sample("queue-event");
        event.queue = Some(crate::mail::ses_events::SesQueueDelivery {
            name: "mail-events".into(),
            raw_delivery: false,
        });
        store.claim_ses_event(&event).unwrap();
        event.state = crate::mail::ses_events::SesEventState::Completed;
        store.record_ses_event(&event).unwrap();
        let received = queues
            .receive("mail-events", 1, 30)
            .unwrap()
            .messages
            .pop()
            .unwrap();
        let receipt = received.receipt_handle.unwrap();
        drop(queues);
        drop(store);
        // Act
        let reopened = FilesystemMailStore::open(&root).unwrap();
        let queues = reopened.ses_queues().unwrap();
        let hidden = queues.receive("mail-events", 1, 30).unwrap();
        let deleted = queues.delete_batch("mail-events", &[&receipt]).unwrap();
        let empty = queues.inspect("mail-events", None, 1).unwrap();
        // Assert
        assert!(hidden.messages.is_empty());
        assert!(hidden.next_visible_at_ms.is_some());
        assert_eq!(deleted, [true]);
        assert!(empty.is_empty());
        drop(queues);
        drop(reopened);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "subprocess worker invoked by event index crash qualification"]
    fn should_exit_at_event_index_commit_boundary() {
        // Arrange
        let root = std::env::var("SQRZL_TEST_SES_INDEX_ROOT").unwrap();
        let store = FilesystemMailStore::open(root).unwrap();
        // Act
        store.claim_ses_event(&sample("new-event")).unwrap();
        // Assert
        panic!("crash boundary was not reached");
    }
    #[test]
    fn should_publish_event_payload_with_its_indexes_at_every_commit_boundary() {
        // Arrange
        for phase in ["before_commit", "after_commit"] {
            let root =
                std::env::temp_dir().join(format!("sqrzl-ses-crash-{}", uuid::Uuid::new_v4()));
            let store = FilesystemMailStore::open(&root).unwrap();
            store.record_ses_event(&sample("previous-event")).unwrap();
            drop(store);
            // Act
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "mail::filesystem::event_index::tests::should_exit_at_event_index_commit_boundary", "--ignored"])
                .env("SQRZL_TEST_SES_INDEX_ROOT", &root).env("SQRZL_TEST_SES_INDEX_PHASE", phase)
                .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().unwrap();
            let recovered = FilesystemMailStore::open(&root).unwrap();
            let page = recovered
                .list_ses_event_page(Some("message"), None, 10)
                .unwrap();
            // Assert
            assert_eq!(status.code(), Some(73));
            assert!(recovered.get_ses_event("previous-event").is_ok());
            assert_eq!(
                recovered.get_ses_event("new-event").is_ok(),
                phase == "after_commit"
            );
            assert_eq!(
                page.items.len(),
                if phase == "after_commit" { 2 } else { 1 }
            );
            drop(recovered);
            fs::remove_dir_all(root).unwrap();
        }
    }
}
