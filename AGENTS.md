# Monitoring Development Guidelines

## Language and Tools

- Rust (latest stable)
- sysinfo for system metrics
- bollard for Docker API
- SQLx for PostgreSQL
- tokio for async

## Architecture

- Runs as a Docker container
- Scrapes system and container metrics periodically
- Writes aggregated stats to PostgreSQL
- The API repo serves these stats publicly
- No public Grafana — the frontend dashboard reads from the API

## Commits

- English commit messages
- No Co-Authored-By trailers
- Work on feature branches, PR to main
