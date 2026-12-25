use std::{sync::mpsc, thread, time::Duration};

/// Waits at most `limit` for blocking work that has no time limit of its own.
/// After that the work goes on in its thread, but its answer is dropped.
pub fn within<T: Send + 'static>(limit: Duration, work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (answer, answered) = mpsc::channel();
    thread::spawn(move || { let _ = answer.send(work()); });
    answered.recv_timeout(limit).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn returns_the_answer_or_stops_waiting() {
        assert_eq!(within(Duration::from_secs(10), || 7), Some(7));

        let started = Instant::now();
        assert_eq!(within(Duration::from_millis(50), || thread::sleep(Duration::from_secs(10))), None);
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
