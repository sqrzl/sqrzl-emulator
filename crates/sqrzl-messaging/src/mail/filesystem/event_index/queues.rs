use super::{error, EventIndex, Query, Transaction, TransactionMode, WriteOptions};
use crate::error::{Error, Result};
use crate::mail::queues::{validate_name, QueueMessage, QueueStore, ReceivePage};
use crate::mail::ses_events::SesEventRecord;
use std::collections::HashSet;
use uuid::Uuid;

const QUEUES: &str = "queue/";
const MESSAGES: &str = "queue-message/";

fn marker(queue: &str) -> String {
    format!("{QUEUES}{queue}")
}

fn prefix(queue: &str) -> String {
    format!("{MESSAGES}{queue}/")
}

fn key(queue: &str, id: Uuid) -> String {
    format!("{}{id}", prefix(queue))
}

fn query(queue: &str) -> Result<Query> {
    validate_name(queue)?;
    Ok(Query::new().prefix(prefix(queue).into()))
}

fn require_queue(tx: &Transaction, queue: &str) -> Result<()> {
    validate_name(queue)?;
    if tx.get(marker(queue).as_bytes()).map_err(error)?.is_none() {
        return Err(Error::MessageNotFound);
    }
    Ok(())
}

fn decode(bytes: &[u8]) -> Result<QueueMessage> {
    serde_json::from_slice(bytes).map_err(error)
}

fn put(tx: &mut Transaction, queue: &str, message: &QueueMessage) -> Result<()> {
    let bytes = serde_json::to_vec(message).map_err(error)?;
    tx.put(key(queue, message.id).into_bytes(), bytes, None)
        .map_err(error)
}

pub(super) fn enqueue(tx: &mut Transaction, event: &SesEventRecord) -> Result<bool> {
    let Some(delivery) = &event.queue else {
        return Ok(false);
    };
    require_queue(tx, &delivery.name)?;
    let body = if delivery.raw_delivery {
        &event.record
    } else {
        &event.notification
    };
    let now = chrono::Utc::now().timestamp_millis();
    put(
        tx,
        &delivery.name,
        &QueueMessage {
            id: Uuid::new_v4(),
            body: body.to_string(),
            sent_at_ms: now,
            visible_at_ms: now,
            receipt_handle: None,
            receive_count: 0,
            first_received_at_ms: None,
        },
    )?;
    Ok(true)
}

impl QueueStore for EventIndex {
    fn ensure(&self, queue: &str) -> Result<()> {
        validate_name(queue)?;
        let _writer = self.writer.lock().map_err(error)?;
        let mut tx = self.transaction(TransactionMode::ReadWrite)?;
        let marker = marker(queue).into_bytes();
        if tx.get(&marker).map_err(error)?.is_none() {
            tx.put(marker, vec![1], None).map_err(error)?;
            tx.commit(WriteOptions::sync()).map_err(error)?;
        }
        Ok(())
    }

    fn exists(&self, queue: &str) -> Result<bool> {
        let read = self.transaction(TransactionMode::ReadOnly)?;
        match require_queue(&read, queue) {
            Ok(()) => Ok(true),
            Err(Error::MessageNotFound) => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn receive(&self, queue: &str, limit: usize, visibility_secs: u32) -> Result<ReceivePage> {
        let _writer = self.writer.lock().map_err(error)?;
        let mut tx = self.transaction(TransactionMode::ReadWrite)?;
        require_queue(&tx, queue)?;
        let now = chrono::Utc::now().timestamp_millis();
        let mut page = ReceivePage {
            messages: Vec::new(),
            next_visible_at_ms: None,
        };
        for row in tx.scan(&query(queue)?).map_err(error)? {
            let (_, value) = row.map_err(error)?;
            let mut message = decode(&value)?;
            if message.visible_at_ms > now {
                let visibility = message.visible_at_ms;
                page.next_visible_at_ms = Some(
                    page.next_visible_at_ms
                        .map_or(visibility, |previous| previous.min(visibility)),
                );
                continue;
            }
            message.visible_at_ms = now + i64::from(visibility_secs) * 1_000;
            message.receipt_handle = Some(format!("{}:{}", message.id, Uuid::new_v4()));
            message.receive_count = message.receive_count.saturating_add(1);
            message.first_received_at_ms.get_or_insert(now);
            page.messages.push(message);
            if page.messages.len() == limit {
                break;
            }
        }
        if !page.messages.is_empty() {
            for message in &page.messages {
                put(&mut tx, queue, message)?;
            }
            tx.commit(WriteOptions::sync()).map_err(error)?;
        }
        Ok(page)
    }

    fn delete_batch(&self, queue: &str, receipts: &[&str]) -> Result<Vec<bool>> {
        let _writer = self.writer.lock().map_err(error)?;
        let mut tx = self.transaction(TransactionMode::ReadWrite)?;
        require_queue(&tx, queue)?;
        let mut deleted = HashSet::new();
        let mut results = Vec::with_capacity(receipts.len());
        for &receipt in receipts {
            if deleted.contains(receipt) {
                results.push(true);
                continue;
            }
            let Some(message) = current_receipt(&tx, queue, receipt)? else {
                results.push(false);
                continue;
            };
            tx.delete(key(queue, message.id).into_bytes())
                .map_err(error)?;
            deleted.insert(receipt);
            results.push(true);
        }
        if !deleted.is_empty() {
            tx.commit(WriteOptions::sync()).map_err(error)?;
        }
        Ok(results)
    }

    fn change_visibility(&self, queue: &str, receipt: &str, seconds: u32) -> Result<bool> {
        let _writer = self.writer.lock().map_err(error)?;
        let mut tx = self.transaction(TransactionMode::ReadWrite)?;
        require_queue(&tx, queue)?;
        let Some(mut message) = current_receipt(&tx, queue, receipt)? else {
            return Ok(false);
        };
        let now = chrono::Utc::now().timestamp_millis();
        if now >= message.visible_at_ms {
            return Ok(false);
        }
        let new_deadline = now + i64::from(seconds) * 1_000;
        if new_deadline != message.visible_at_ms {
            message.visible_at_ms = new_deadline;
            put(&mut tx, queue, &message)?;
            tx.commit(WriteOptions::sync()).map_err(error)?;
            self.changed.notify_waiters();
        }
        Ok(true)
    }

    fn inspect(&self, queue: &str, after: Option<Uuid>, limit: usize) -> Result<Vec<QueueMessage>> {
        let tx = self.transaction(TransactionMode::ReadOnly)?;
        require_queue(&tx, queue)?;
        let mut query = query(queue)?.limit(limit);
        if let Some(id) = after {
            query = query.start_key(format!("{}\0", key(queue, id)).into());
        }
        let rows = tx.scan(&query).map_err(error)?;
        rows.map(|row| {
            let (_, bytes) = row.map_err(error)?;
            decode(&bytes)
        })
        .collect()
    }

    fn purge(&self, queue: &str) -> Result<()> {
        let _writer = self.writer.lock().map_err(error)?;
        let scan = query(queue)?.limit(256);
        loop {
            let mut tx = self.transaction(TransactionMode::ReadWrite)?;
            require_queue(&tx, queue)?;
            let batch = tx
                .scan(&scan)
                .map_err(error)?
                .map(|row| row.map(|(key, _)| key).map_err(error))
                .collect::<Result<Vec<_>>>()?;
            if batch.is_empty() {
                return Ok(());
            }
            for key in batch {
                tx.delete(key.to_vec()).map_err(error)?;
            }
            tx.commit(WriteOptions::sync()).map_err(error)?;
        }
    }

    fn changed(&self) -> &tokio::sync::Notify {
        &self.changed
    }
}

fn current_receipt(tx: &Transaction, queue: &str, receipt: &str) -> Result<Option<QueueMessage>> {
    let Some(id) = receipt
        .split_once(':')
        .and_then(|(id, _)| Uuid::parse_str(id).ok())
    else {
        return Ok(None);
    };
    let Some(bytes) = tx.get(key(queue, id).as_bytes()).map_err(error)? else {
        return Ok(None);
    };
    let message = decode(&bytes)?;
    Ok((message.receipt_handle.as_deref() == Some(receipt)).then_some(message))
}
