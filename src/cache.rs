//! Bounded payload caches for the event thread.
use std::collections::HashMap;

// Evict the least recently used quarter on pressure. A batch amortizes
// selection without a linked list or an allocation on every hit.
pub(crate) struct Cache<K, V> {
    entries: HashMap<K, (V, usize, u64)>,
    bytes: usize,
    tick: u64,
    limit: usize,
    budget: usize,
}

impl<K: Eq + std::hash::Hash, V> Cache<K, V> {
    pub(crate) fn new(limit: usize, budget: usize) -> Self {
        assert!(limit > 0);
        Self {
            entries: HashMap::new(),
            bytes: 0,
            tick: 0,
            limit,
            budget,
        }
    }

    #[cfg(test)]
    pub(crate) fn keys(&self) -> impl Iterator<Item = &K> {
        self.entries.keys()
    }
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }
    pub(crate) fn bytes(&self) -> usize {
        self.bytes
    }
    pub(crate) fn peek(&self, key: &K) -> Option<&V> {
        self.entries.get(key).map(|v| &v.0)
    }
    pub(crate) fn touch(&mut self, key: &K) -> Option<&V> {
        let (value, _, last) = self.entries.get_mut(key)?;
        self.tick += 1;
        *last = self.tick;
        Some(value)
    }
    pub(crate) fn get(&mut self, key: &K) -> &V {
        self.touch(key).expect("cached label or mask")
    }

    // Always draw an oversized value, but never retain it.
    pub(crate) fn insert(&mut self, key: K, value: V, bytes: usize) -> Result<&V, V> {
        if let Some((_, old, _)) = self.entries.remove(&key) {
            self.bytes -= old;
        }
        if bytes > self.budget {
            return Err(value);
        }
        while self.entries.len() >= self.limit || bytes > self.budget - self.bytes {
            let mut stamps: Vec<_> = self.entries.values().map(|v| v.2).collect();
            let index = stamps.len() / 4;
            let oldest = *stamps.select_nth_unstable(index).1;
            self.entries.retain(|_, (_, size, stamp)| {
                if *stamp <= oldest {
                    self.bytes -= *size;
                    false
                } else {
                    true
                }
            });
        }
        self.tick += 1;
        self.bytes += bytes;

        Ok(&self
            .entries
            .entry(key)
            .or_insert((value, bytes, self.tick))
            .0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replacement_releases_the_previous_payload_even_on_rejection() {
        let mut cache = Cache::new(2, 8);
        cache.insert(0, "old", 8).unwrap();
        cache.insert(0, "new", 3).unwrap();
        assert_eq!(cache.bytes(), 3);
        assert_eq!(cache.insert(0, "large", 9), Err("large"));
        assert_eq!((cache.len(), cache.bytes()), (0, 0));
    }

    #[test]
    fn cache_retains_hot_entries_under_count_and_payload_pressure() {
        let mut cache = Cache::new(8, 16);
        for key in 0..8 {
            cache.insert(key, key, 1).unwrap();
        }
        assert_eq!(*cache.get(&0), 0);
        cache.insert(8, 8, 1).unwrap();
        assert!(cache.entries.contains_key(&0));
        assert!(!cache.entries.contains_key(&1));
        cache.insert(9, 9, 13).unwrap();
        assert!(cache.bytes <= 16);
        assert!(cache.entries.contains_key(&0));
        assert_eq!(cache.insert(10, 10, 17), Err(10));
        assert_eq!(
            cache.bytes,
            cache.entries.values().map(|v| v.1).sum::<usize>()
        );
    }
}
