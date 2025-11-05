#![allow(clippy::float_cmp)]

use prometheus::{
    self, Gauge, Registry,
    core::{AtomicF64, GenericGauge},
};
use std::{
    collections::{HashSet, hash_map::DefaultHasher},
    error::Error,
    hash::{Hash, Hasher},
    sync::{Arc, LazyLock},
};
use tokio::sync::{Mutex, MutexGuard};

// We use LazyLock to initialise a static value ad runtime
pub static UNIQUE_IP_ADDRESSES: LazyLock<Gauge> = LazyLock::new(|| {
    let gauge: GenericGauge<AtomicF64> =
        Gauge::new("unique_ip_addresses", "Number of unique IP addresses seen")
            .expect("gauge creation must succeed");

    REGISTRY
        .register(Box::new(gauge.clone()))
        .expect("metric registration must succeed");

    gauge
});

pub static REGISTRY: LazyLock<Registry> = LazyLock::new(Registry::new);

// Total number of shards that will be initialised
const TOTAL_SHARDS: usize = 32;

/// Shared IP counter that uses sharding to allow for high non-blocking throughput.
///
/// It stores `u64` hashes of IPs to save memory and distributes them
/// across 32 shards to reduce lock contention.
#[derive(Debug)]
pub struct UniqueIpCounterSharded {
    shards: [Arc<Mutex<HashSet<u64>>>; TOTAL_SHARDS],
}

impl UniqueIpCounterSharded {
    /// Creates a new `UniqueIpCounterSharded` with 32 empty shards.
    pub fn new() -> Self {
        Self {
            shards: [(); TOTAL_SHARDS].map(|()| Arc::new(Mutex::new(HashSet::new()))),
        }
    }

    // This function takes an ip and hashes it, saving ram
    fn get_hash_and_index(ip: &str) -> Result<(u64, usize), Box<dyn Error>> {
        let mut hasher: DefaultHasher = DefaultHasher::new();

        ip.hash(&mut hasher);

        let hash_value: u64 = hasher.finish();

        let index: usize = usize::try_from(hash_value)? % TOTAL_SHARDS;

        Ok((hash_value, index))
    }

    /// Adds an IP address to the counter.
    ///
    /// The IP is hashed to a `u66` key. If the key is new, the global
    /// Prometheus gauge is incremented.
    ///
    /// Returns `Ok(true)` if the IP was new, or `Ok(false)` if it was a duplicate.
    pub async fn add_ip(&self, ip: String) -> Result<bool, Box<dyn Error>> {
        let (hash_key, index): (u64, usize) = Self::get_hash_and_index(&ip)?;

        let mut map: MutexGuard<'_, HashSet<u64>> = self.shards[index].lock().await;

        let is_new: bool = map.insert(hash_key);

        if is_new {
            UNIQUE_IP_ADDRESSES.inc();
        }

        Ok(is_new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Import the tokio Mutex
    use tokio::sync::Mutex;

    // Create a static mutex to control test execution
    static TEST_MUTEX: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

    fn setup() {
        UNIQUE_IP_ADDRESSES.set(0.0);
    }

    #[tokio::test]
    async fn test_add_new_ip() {
        let _guard: MutexGuard<'_, ()> = TEST_MUTEX.lock().await;

        setup();

        let counter: UniqueIpCounterSharded = UniqueIpCounterSharded::new();

        let is_new: bool = counter.add_ip("192.168.1.1".to_string()).await.unwrap();

        assert_eq!(is_new, true);
        assert_eq!(UNIQUE_IP_ADDRESSES.get(), 1.0);
    }

    #[tokio::test]
    async fn test_add_duplicate_ip() {
        let _guard: MutexGuard<'_, ()> = TEST_MUTEX.lock().await;

        setup();

        let counter: UniqueIpCounterSharded = UniqueIpCounterSharded::new();

        let is_new_1: bool = counter.add_ip("192.168.1.1".to_string()).await.unwrap();

        assert_eq!(is_new_1, true);
        assert_eq!(UNIQUE_IP_ADDRESSES.get(), 1.0);

        let is_new_2: bool = counter.add_ip("192.168.1.1".to_string()).await.unwrap();

        assert_eq!(is_new_2, false);
        assert_eq!(UNIQUE_IP_ADDRESSES.get(), 1.0);
    }

    #[tokio::test]
    async fn test_add_multiple_different_ips() {
        let _guard: MutexGuard<'_, ()> = TEST_MUTEX.lock().await;

        setup();

        let counter: UniqueIpCounterSharded = UniqueIpCounterSharded::new();

        counter.add_ip("192.168.1.1".to_string()).await.unwrap();
        counter.add_ip("10.0.0.1".to_string()).await.unwrap();
        counter.add_ip("172.16.0.5".to_string()).await.unwrap();

        assert_eq!(UNIQUE_IP_ADDRESSES.get(), 3.0);
    }

    #[tokio::test]
    async fn test_add_mixed_new_and_duplicates() {
        let _guard: MutexGuard<'_, ()> = TEST_MUTEX.lock().await;

        setup();

        let counter: UniqueIpCounterSharded = UniqueIpCounterSharded::new();

        assert_eq!(counter.add_ip("8.8.8.8".to_string()).await.unwrap(), true);
        assert_eq!(UNIQUE_IP_ADDRESSES.get(), 1.0);

        assert_eq!(counter.add_ip("4.4.4.4".to_string()).await.unwrap(), true);
        assert_eq!(UNIQUE_IP_ADDRESSES.get(), 2.0);

        assert_eq!(counter.add_ip("8.8.8.8".to_string()).await.unwrap(), false);
        assert_eq!(UNIQUE_IP_ADDRESSES.get(), 2.0);

        assert_eq!(counter.add_ip("1.1.1.1".to_string()).await.unwrap(), true);
        assert_eq!(UNIQUE_IP_ADDRESSES.get(), 3.0);

        assert_eq!(counter.add_ip("4.4.4.4".to_string()).await.unwrap(), false);
        assert_eq!(UNIQUE_IP_ADDRESSES.get(), 3.0);
    }
}
