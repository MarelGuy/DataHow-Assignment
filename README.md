# Unique IP Counter Microservice

## Features

- **High Concurrency**: Built with actix_web and tokio, capable of handling thousands of concurrent requests.
- **Minimal Lock Contention**: Uses a sharded HashSet (32 shards) to distribute write locks, preventing a single global lock bottleneck.
- **Memory Efficient**: Stores u64 hashes of IP addresses instead of the full strings, dramatically reducing memory consumption.
- **Prometheus Metrics**: Exposes a unique_ip_addresses gauge metric on a separate port, ready for scraping.

## Endpoints

- **http://localhost:5000/logs**:
  - Request: 
    ```
    {
        "ip": "83.150.59.250",
        "timestamp": "2020-06-24T15:27:00.123456Z",
        "url": "www.website.com"
    }
    ```

- **http://localhost:9102/metrics**:
  - Response:
    ```
    # HELP unique_ip_addresses Number of unique IP addresses seen
    # TYPE unique_ip_addresses gauge
    unique_ip_addresses 12345
    ```
