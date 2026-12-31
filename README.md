# RomanEcho Monitoring

Infrastructure and pipeline metrics aggregation for RomanEcho.

## Overview

Collects system metrics (CPU, RAM, disk, network), container status, pipeline progress, and backup health. Exposes aggregated data through the RomanEcho API for the public dashboard.

## Metrics

- System: CPU, RAM, swap, disk, network, uptime
- Containers: status, restarts, resource usage
- Pipeline: jobs queued/processing/completed/failed, throughput
- Data: observations count, sources detected, anomalies found
- Backups: last success, age, size

## Development

```bash
cargo build
cargo test
cargo run
```

## License

MIT
