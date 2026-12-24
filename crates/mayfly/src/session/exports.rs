use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex, PoisonError};

use mayfly_channel::{ExportRefusal, FromGuest};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExportPart {
    Start(u64),
    Data(Vec<u8>),
    End,
    Refused(ExportRefusal),
    Broken,
}

#[derive(Debug)]
struct Transfer {
    receiver: Option<SyncSender<ExportPart>>,
    limit: u64,
    left: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct Exports(Arc<Mutex<Option<Transfer>>>);

#[derive(Debug, PartialEq, Eq)]
pub struct Violation;

impl Exports {
    pub fn expect(&self, receiver: SyncSender<ExportPart>, limit: u64) -> bool {
        let mut slot = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if slot.is_some() {
            return false;
        }
        *slot = Some(Transfer {
            receiver: Some(receiver),
            limit,
            left: None,
        });
        true
    }

    pub fn abandon(&self) {
        let transfer = self.take();
        if let Some(receiver) = transfer.and_then(|transfer| transfer.receiver) {
            receiver.send(ExportPart::Broken).ok();
        }
    }

    pub fn route(&self, message: FromGuest) -> Result<Option<FromGuest>, Violation> {
        let part = match message {
            FromGuest::ExportStart { size } => ExportPart::Start(size),
            FromGuest::ExportData(bytes) => ExportPart::Data(bytes),
            FromGuest::ExportEnd => ExportPart::End,
            FromGuest::ExportRefused(reason) => ExportPart::Refused(reason),
            other => return Ok(Some(other)),
        };
        let (receiver, verdict) = {
            let mut slot = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            let transfer = slot.as_mut().ok_or(Violation)?;
            let verdict = transfer.accepts(&part);
            let receiver = transfer.receiver.clone();
            if verdict != Some(false) {
                slot.take();
            }
            (receiver, verdict)
        };
        let part = verdict.map_or(ExportPart::Broken, |_| part);
        let heard = receiver.is_none_or(|receiver| receiver.send(part).is_ok());
        if verdict == Some(false) && !heard {
            self.stop_forwarding();
        }
        verdict.map(|_| None).ok_or(Violation)
    }

    fn stop_forwarding(&self) {
        let mut slot = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(transfer) = slot.as_mut() {
            transfer.receiver = None;
        }
    }

    fn take(&self) -> Option<Transfer> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

impl Transfer {
    fn accepts(&mut self, part: &ExportPart) -> Option<bool> {
        match (part, self.left) {
            (ExportPart::Start(size), None) if *size <= self.limit => {
                self.left = Some(*size);
                Some(false)
            }
            (ExportPart::Data(bytes), Some(left)) => {
                self.left = Some(left.checked_sub(bytes.len() as u64)?);
                Some(false)
            }
            (ExportPart::End, Some(0)) | (ExportPart::Refused(_), _) => Some(true),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, sync_channel};

    use super::*;

    fn expecting(limit: u64) -> (Exports, Receiver<ExportPart>) {
        let (sender, receiver) = sync_channel(16);
        let exports = Exports::default();
        assert!(exports.expect(sender, limit));
        (exports, receiver)
    }

    #[test]
    fn a_whole_file_arrives_in_order() {
        let (exports, parts) = expecting(10);
        for message in [
            FromGuest::ExportStart { size: 3 },
            FromGuest::ExportData(vec![1, 2]),
            FromGuest::ExportData(vec![3]),
            FromGuest::ExportEnd,
        ] {
            assert_eq!(exports.route(message), Ok(None));
        }
        assert_eq!(parts.iter().take(4).last(), Some(ExportPart::End));
        assert_eq!(exports.route(FromGuest::ExportEnd), Err(Violation));
    }

    #[test]
    fn a_file_nobody_asked_for_is_a_violation() {
        let exports = Exports::default();
        assert_eq!(
            exports.route(FromGuest::ExportStart { size: 1 }),
            Err(Violation)
        );
        assert_eq!(
            exports.route(FromGuest::CircuitsRenewed),
            Ok(Some(FromGuest::CircuitsRenewed))
        );
    }

    #[test]
    fn more_or_fewer_bytes_than_announced_are_refused() {
        let (exports, _parts) = expecting(10);
        exports.route(FromGuest::ExportStart { size: 1 }).unwrap();
        assert_eq!(
            exports.route(FromGuest::ExportData(vec![0; 2])),
            Err(Violation)
        );
        let (exports, _parts) = expecting(10);
        exports.route(FromGuest::ExportStart { size: 1 }).unwrap();
        assert_eq!(exports.route(FromGuest::ExportEnd), Err(Violation));
        let (exports, _parts) = expecting(10);
        assert_eq!(
            exports.route(FromGuest::ExportStart { size: 11 }),
            Err(Violation)
        );
    }

    #[test]
    fn a_receiver_that_leaves_does_not_stop_the_channel() {
        let (exports, parts) = expecting(10);
        drop(parts);
        exports.route(FromGuest::ExportStart { size: 1 }).unwrap();
        exports.route(FromGuest::ExportData(vec![1])).unwrap();
        assert_eq!(exports.route(FromGuest::ExportEnd), Ok(None));
        let (sender, _receiver) = sync_channel(1);
        assert!(exports.expect(sender, 1));
    }

    #[test]
    fn a_second_export_is_refused_while_the_first_waits_for_a_slow_reader() {
        let (sender, parts) = sync_channel(1);
        let exports = Exports::default();
        assert!(exports.expect(sender, 10));
        exports.route(FromGuest::ExportStart { size: 1 }).unwrap();
        let waiting = exports.clone();
        let guest = std::thread::spawn(move || waiting.route(FromGuest::ExportData(vec![7])));
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(!guest.is_finished());
        let (second, _refused) = sync_channel(1);
        assert!(!exports.expect(second, 10));
        assert_eq!(parts.recv().unwrap(), ExportPart::Start(1));
        guest.join().unwrap().unwrap();
        assert_eq!(parts.recv().unwrap(), ExportPart::Data(vec![7]));
        exports.route(FromGuest::ExportEnd).unwrap();
        assert_eq!(parts.recv().unwrap(), ExportPart::End);
    }
}
