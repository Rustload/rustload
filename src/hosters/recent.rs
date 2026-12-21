//! Answers of a hoster kept for a few minutes: the files of a folder are resolved one by one, each
//! from the same description of the folder.

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use tokio::sync::OnceCell;

use super::HosterError;

const TTL: Duration = Duration::from_secs(10 * 60);
const MAX_ENTRIES: usize = 8;

struct Entry<T> {
    key: String,
    asked: Instant,
    value: Arc<OnceCell<Arc<T>>>,
}

pub struct Recent<T> {
    entries: Mutex<Vec<Entry<T>>>,
}

impl<T> Default for Recent<T> {
    fn default() -> Self {
        Self { entries: Mutex::new(Vec::new()) }
    }
}

impl<T> Recent<T> {
    /// The answer kept for `key`, else the one of `fetch`. Failures are not kept.
    pub async fn get<F>(&self, key: &str, fetch: F) -> Result<Arc<T>, HosterError>
    where
        F: Future<Output = Result<T, HosterError>>,
    {
        // Files resolved at the same time wait for a single request, those of other folders do not.
        let value = self.entry(key);
        value.get_or_try_init(|| async { fetch.await.map(Arc::new) }).await.cloned()
    }

    fn entry(&self, key: &str) -> Arc<OnceCell<Arc<T>>> {
        let mut entries = self.entries.lock().expect("poisoned");
        entries.retain(|entry| entry.asked.elapsed() < TTL);
        if let Some(entry) = entries.iter().find(|entry| entry.key == key) {
            return entry.value.clone();
        }
        if entries.len() == MAX_ENTRIES {
            entries.remove(0);
        }
        let value = Arc::default();
        entries.push(Entry { key: key.to_owned(), asked: Instant::now(), value: Arc::clone(&value) });
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn fetches_each_key_once_and_retries_failures() {
        let recent = Recent::default();
        assert!(recent.get("a", async { Err(HosterError::Failed("busy".into())) }).await.is_err());
        assert_eq!(*recent.get("a", async { Ok(1) }).await.unwrap(), 1);
        assert_eq!(*recent.get("a", async { Ok(2) }).await.unwrap(), 1);
        assert_eq!(*recent.get("b", async { Ok(3) }).await.unwrap(), 3);
        for key in 0..MAX_ENTRIES {
            recent.get(&key.to_string(), async { Ok(0) }).await.unwrap();
        }
        assert_eq!(*recent.get("a", async { Ok(4) }).await.unwrap(), 4);
    }
}
