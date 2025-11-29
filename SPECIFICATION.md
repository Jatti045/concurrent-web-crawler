# Concurrent Web Crawler in Rust - Complete Specification

**Version:** 1.0  
**Target Audience:** Intermediate Rust developers new to async/Tokio  
**Estimated Time:** 2-4 weeks (MVP), 4-6 weeks (with stretch features)

---

## Table of Contents

1. [Project Overview](#project-overview)
2. [Goals & Success Criteria](#goals--success-criteria)
3. [Tech Stack](#tech-stack)
4. [High-Level Architecture](#high-level-architecture)
5. [Data Structures](#data-structures)
6. [Step-by-Step Implementation Plan](#step-by-step-implementation-plan)
7. [Concurrency Design Decisions](#concurrency-design-decisions)
8. [Error Handling & Robustness](#error-handling--robustness)
9. [Testing Plan](#testing-plan)
10. [Performance & Measurement](#performance--measurement)
11. [Security & Politeness](#security--politeness)
12. [Deliverables](#deliverables)
13. [File Layout](#file-layout)
14. [Commands & Runbook](#commands--runbook)
15. [Estimated Timeline & Milestones](#estimated-timeline--milestones)
16. [Appendix](#appendix)
17. [QA Checklist](#qa-checklist)

---

## Project Overview

This project implements a **concurrent web crawler** in Rust that fetches web pages, extracts links, and explores websites breadth-first while respecting concurrency limits and politeness rules. The crawler uses Tokio for async I/O, coordinates multiple worker tasks via channels, deduplicates URLs, and exports results to structured formats (JSON/SQLite).

**MVP Scope:**

- Crawl from a seed URL with configurable depth and max-pages limits
- Concurrent fetching with per-host and global concurrency controls
- URL deduplication and normalization
- Politeness: respect `robots.txt` (basic) and crawl delays
- Export crawled data (URLs, status codes, metadata) to JSON or SQLite
- CLI interface with logging

**Optional Advanced Features:**

- Distributed crawling (multiple machines sharing a queue)
- Sitemap generation
- Content indexing and full-text search
- Incremental crawling (resume from checkpoint)
- Prometheus metrics endpoint

---

## Goals & Success Criteria

### MVP Completion Criteria

- **Functional:** Crawl 1000+ pages from a seed URL without crashes
- **Correctness:** No duplicate fetches, correct link extraction, proper URL normalization
- **Performance:** Process ≥50 pages/sec on localhost test server with 20 workers
- **Politeness:** Obey basic `robots.txt` disallow rules, limit per-host concurrency to 2-5
- **Robustness:** Handle timeouts, retries (3x with backoff), and graceful shutdown
- **Usability:** CLI works with `--help`, outputs structured logs, saves results

### Acceptance Tests

- Crawl a local HTTP server with 100 interconnected pages, verify all discovered
- Restart crawler mid-run and ensure no URL re-fetching (if persistence enabled)
- Run with invalid URLs, network errors, and verify graceful degradation

---

## Tech Stack

| Crate                            | Version    | Purpose                   | Justification                                               |
| -------------------------------- | ---------- | ------------------------- | ----------------------------------------------------------- |
| `tokio`                          | 1.35+      | Async runtime             | Industry standard, mature, excellent docs. Features: `full` |
| `reqwest`                        | 0.11+      | HTTP client               | Async-first, built on hyper, handles redirects and timeouts |
| `scraper`                        | 0.18+      | HTML parsing              | Uses `html5ever`, provides CSS selectors (jQuery-like)      |
| `url`                            | 2.5+       | URL parsing/normalization | Robust URL handling, RFC-compliant                          |
| `tokio::sync`                    | (included) | Channels, semaphores      | For mpsc queue and concurrency limits                       |
| `dashmap`                        | 5.5+       | Concurrent HashMap        | Lock-free shared state for visited set                      |
| `serde` + `serde_json`           | 1.0+       | Serialization             | Export results to JSON                                      |
| `clap`                           | 4.4+       | CLI parsing               | Type-safe, derive API, auto-generates help                  |
| `tracing` + `tracing-subscriber` | 0.1+       | Structured logging        | Better than `log`, integrates with tokio, filterable        |
| `robotstxt`                      | 0.3+       | robots.txt parsing        | Lightweight, parses robots rules                            |
| `sqlx` (optional)                | 0.7+       | SQLite async driver       | Persist crawl state, query results                          |

**Cargo.toml snippet:**

```toml
[dependencies]
tokio = { version = "1.35", features = ["full"] }
reqwest = { version = "0.11", features = ["json"] }
scraper = "0.18"
url = "2.5"
dashmap = "5.5"
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
clap = { version = "4.4", features = ["derive"] }
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
robotstxt = "0.3"

[dev-dependencies]
tokio-test = "0.4"
wiremock = "0.5"
```

---

## High-Level Architecture

```
                     ┌──────────────────┐
                     │   CLI / main.rs  │
                     └────────┬─────────┘
                              │
                              ▼
                     ┌──────────────────┐
                     │  Crawler Struct  │
                     │  (orchestrator)  │
                     └────────┬─────────┘
                              │
          ┌───────────────────┼───────────────────┐
          ▼                   ▼                   ▼
    ┌──────────┐      ┌─────────────┐    ┌──────────────┐
    │  Queue   │      │ Visited Set │    │ Rate Limiter │
    │ (mpsc)   │      │ (DashMap)   │    │ (Semaphore)  │
    └─────┬────┘      └─────────────┘    └──────────────┘
          │
          │  (WorkItem: URL, depth, parent)
          │
          ├──────────┬──────────┬──────────┐
          ▼          ▼          ▼          ▼
     ┌────────┐ ┌────────┐ ┌────────┐ ┌────────┐
     │Worker 1│ │Worker 2│ │Worker N│ │ ...    │
     └────┬───┘ └────┬───┘ └────┬───┘ └────────┘
          │          │          │
          └──────────┴──────────┴────► Fetcher (reqwest)
                                              │
                                              ▼
                                         HTML Parser
                                         (scraper)
                                              │
                                              ▼
                                    Extract Links → Queue
                                              │
                                              ▼
                                         Storage
                                     (JSON / SQLite)
```

**Components:**

- **Queue (mpsc channel):** Unbounded channel holding URLs to crawl (sender cloned to workers)
- **Visited Set (DashMap):** Concurrent HashSet to prevent re-crawling
- **Workers (tokio tasks):** N async tasks that pull from queue, fetch, parse, and enqueue new links
- **Semaphore:** Global + per-host limits to control concurrency
- **Fetcher:** Wraps `reqwest::Client`, adds retries, timeouts
- **Parser:** Uses `scraper` to extract `<a href>` links and normalize URLs
- **Storage:** Buffers results in memory, periodically flushes to disk

---

## Data Structures

### WorkItem

```rust
#[derive(Debug, Clone)]
struct WorkItem {
    url: Url,
    depth: usize,
    parent: Option<Url>,
}
```

### CrawlResult

```rust
#[derive(Debug, Serialize)]
struct CrawlResult {
    url: String,
    status: u16,
    depth: usize,
    links_found: usize,
    fetch_time_ms: u64,
    timestamp: i64,
}
```

### Visited Set

Use `DashMap<Url, ()>` for lock-free concurrent access. Alternative: `Arc<Mutex<HashSet<Url>>>` (simpler but slower).

**Trade-off:** `DashMap` shards locks internally (better for high concurrency), `Mutex` is easier to reason about. For MVP, `DashMap` is preferred.

### Queue Design

Use `tokio::sync::mpsc::unbounded_channel`. Bounded channel requires backpressure handling. Unbounded simplifies MVP (add bounds later if memory is an issue).

### Rate Limiting

- **Global semaphore:** `Arc<Semaphore>` with N permits = max concurrent requests
- **Per-host semaphore:** `DashMap<String, Arc<Semaphore>>` mapping domain → semaphore with 2-5 permits

---

## Step-by-Step Implementation Plan

### Step 1: Repo and Tooling Setup

**Goal:** Initialize project with CI-ready tooling.

**Tasks:**

- Run `cargo new --bin concurrent-web-crawler`
- Add `.gitignore` for Rust (target/, Cargo.lock optional)
- Configure `rustfmt` and `clippy`:
  ```bash
  rustup component add rustfmt clippy
  cargo fmt --check
  cargo clippy -- -D warnings
  ```
- Create `.github/workflows/ci.yml` (placeholder for step 14)

**Files:** `Cargo.toml`, `.gitignore`, `rustfmt.toml` (optional)

**Tests:** N/A

---

### Step 2: Single-Request Async Fetcher

**Goal:** Fetch one URL using `reqwest` and print status.

**Implementation:**

```rust
// src/fetcher.rs
use reqwest::Client;
use std::time::Duration;

pub async fn fetch_url(client: &Client, url: &str) -> Result<String, reqwest::Error> {
    let response = client
        .get(url)
        .timeout(Duration::from_secs(10))
        .send()
        .await?;
    let body = response.text().await?;
    Ok(body)
}
```

```rust
// src/main.rs
use reqwest::Client;
mod fetcher;

#[tokio::main]
async fn main() {
    let client = Client::new();
    let html = fetcher::fetch_url(&client, "https://example.com").await.unwrap();
    println!("Fetched {} bytes", html.len());
}
```

**Tests:**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_fetch_success() {
        let client = Client::new();
        let result = fetch_url(&client, "https://httpbin.org/html").await;
        assert!(result.is_ok());
    }
}
```

**Commands:**

```bash
cargo run
cargo test
```

---

### Step 3: HTML Parser and Link Extractor

**Goal:** Parse HTML, extract all `<a href>` links, normalize and resolve relative URLs.

**Implementation:**

```rust
// src/parser.rs
use scraper::{Html, Selector};
use url::Url;

pub fn extract_links(html: &str, base_url: &Url) -> Vec<Url> {
    let document = Html::parse_document(html);
    let selector = Selector::parse("a[href]").unwrap();

    document
        .select(&selector)
        .filter_map(|el| el.value().attr("href"))
        .filter_map(|href| base_url.join(href).ok())
        .filter(|url| url.scheme() == "http" || url.scheme() == "https")
        .collect()
}
```

**Tests:**

```rust
#[test]
fn test_extract_links() {
    let html = r#"<a href="/page">Link</a><a href="https://example.com">Abs</a>"#;
    let base = Url::parse("https://example.com").unwrap();
    let links = extract_links(html, &base);
    assert_eq!(links.len(), 2);
    assert_eq!(links[0].as_str(), "https://example.com/page");
}
```

---

### Step 4: Simple Sequential Crawler

**Goal:** Crawl 10 pages sequentially to validate fetch + parse logic.

**Implementation:**

```rust
// src/crawler.rs
use crate::{fetcher, parser};
use reqwest::Client;
use std::collections::{HashSet, VecDeque};
use url::Url;

pub async fn crawl_sequential(seed: Url, max_pages: usize) {
    let client = Client::new();
    let mut queue = VecDeque::from([seed.clone()]);
    let mut visited = HashSet::new();

    while let Some(url) = queue.pop_front() {
        if visited.len() >= max_pages || visited.contains(&url) {
            continue;
        }

        visited.insert(url.clone());
        println!("Crawling: {}", url);

        if let Ok(html) = fetcher::fetch_url(&client, url.as_str()).await {
            let links = parser::extract_links(&html, &url);
            queue.extend(links);
        }
    }
}
```

**Tests:** Integration test in step 13.

---

### Step 5: Tokio Runtime + Multiple Workers

**Goal:** Spawn N worker tasks consuming from an mpsc channel.

**Implementation:**

```rust
// src/crawler.rs (refactored)
use tokio::sync::mpsc;
use std::sync::Arc;
use dashmap::DashMap;

pub async fn crawl_concurrent(seed: Url, max_pages: usize, workers: usize) {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let visited = Arc::new(DashMap::new());
    let client = Arc::new(Client::new());

    // Seed the queue
    tx.send(WorkItem { url: seed, depth: 0, parent: None }).unwrap();

    // Spawn workers
    let mut handles = vec![];
    for _ in 0..workers {
        let mut rx = rx.clone();
        let tx = tx.clone();
        let visited = Arc::clone(&visited);
        let client = Arc::clone(&client);

        let handle = tokio::spawn(async move {
            while let Some(item) = rx.recv().await {
                if visited.contains_key(&item.url) {
                    continue;
                }
                visited.insert(item.url.clone(), ());

                // Fetch and parse
                if let Ok(html) = fetcher::fetch_url(&client, item.url.as_str()).await {
                    let links = parser::extract_links(&html, &item.url);
                    for link in links {
                        let _ = tx.send(WorkItem {
                            url: link,
                            depth: item.depth + 1,
                            parent: Some(item.url.clone()),
                        });
                    }
                }
            }
        });
        handles.push(handle);
    }

    // Wait for completion (add shutdown signal in step 8)
    drop(tx); // Close sender
    for handle in handles {
        handle.await.unwrap();
    }
}
```

---

### Step 6: Deduplication and Depth Control

**Goal:** Prevent re-crawling and limit depth.

**Changes:**

- Check `visited` before inserting into queue
- Add depth check: `if item.depth < max_depth { enqueue }`

**Implementation:** Add to worker loop:

```rust
if item.depth >= max_depth {
    continue;
}
```

**Tests:** Unit test to verify depth limiting:

```rust
#[tokio::test]
async fn test_depth_limit() {
    // Mock crawler, assert no URLs beyond depth 2
}
```

---

### Step 7: Concurrency Limits (Semaphore)

**Goal:** Limit global concurrency to N and per-host to M.

**Implementation:**

```rust
use tokio::sync::Semaphore;

let global_sem = Arc::new(Semaphore::new(20)); // 20 concurrent requests
let host_sems: Arc<DashMap<String, Arc<Semaphore>>> = Arc::new(DashMap::new());

// In worker:
let permit = global_sem.acquire().await.unwrap();
let host = item.url.host_str().unwrap().to_string();
let host_sem = host_sems
    .entry(host)
    .or_insert_with(|| Arc::new(Semaphore::new(2)));
let _host_permit = host_sem.acquire().await.unwrap();

// Fetch...
drop(permit);
```

---

### Step 8: Politeness (Robots.txt + Crawl Delay)

**Goal:** Basic robots.txt support, skip disallowed paths.

**Implementation:**

```rust
// src/robots.rs
use robotstxt::Robots;
use reqwest::Client;
use url::Url;

pub async fn fetch_robots(client: &Client, base_url: &Url) -> Option<Robots> {
    let robots_url = base_url.join("/robots.txt").ok()?;
    let text = client.get(robots_url).send().await.ok()?.text().await.ok()?;
    Some(Robots::from_str_lossy(&text))
}

pub fn is_allowed(robots: &Robots, url: &Url) -> bool {
    robots.is_allowed("*", url.path())
}
```

**Integration:** Cache robots.txt per domain in a `DashMap`, check before fetching.

---

### Step 9: Retries and Exponential Backoff

**Goal:** Retry failed requests up to 3 times with backoff.

**Implementation:**

```rust
use tokio::time::{sleep, Duration};

async fn fetch_with_retry(client: &Client, url: &str, max_retries: u32) -> Result<String, reqwest::Error> {
    let mut attempt = 0;
    loop {
        match fetch_url(client, url).await {
            Ok(body) => return Ok(body),
            Err(e) if attempt < max_retries => {
                attempt += 1;
                let delay = Duration::from_millis(100 * 2u64.pow(attempt));
                sleep(delay).await;
            }
            Err(e) => return Err(e),
        }
    }
}
```

**Tests:** Mock flaky server, assert retries occur.

---

### Step 10: Structured Logging (Tracing)

**Goal:** Replace println! with tracing spans and events.

**Implementation:**

```rust
// src/main.rs
use tracing::{info, warn, error};
use tracing_subscriber;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter("concurrent_web_crawler=info")
        .init();

    info!("Starting crawler");
    // ...
}

// In worker:
info!(url = %item.url, depth = item.depth, "Fetching");
```

**Commands:**

```bash
RUST_LOG=concurrent_web_crawler=debug cargo run
```

---

### Step 11: Persistent Storage (Optional SQLite)

**Goal:** Save results to SQLite for querying.

**Schema:**

```sql
CREATE TABLE crawl_results (
    id INTEGER PRIMARY KEY,
    url TEXT NOT NULL,
    status INTEGER,
    depth INTEGER,
    links_found INTEGER,
    fetch_time_ms INTEGER,
    timestamp INTEGER
);
```

**Implementation:**

```rust
// src/storage.rs
use sqlx::SqlitePool;

pub async fn save_result(pool: &SqlitePool, result: &CrawlResult) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO crawl_results (url, status, depth, links_found, fetch_time_ms, timestamp) VALUES (?, ?, ?, ?, ?, ?)",
        result.url, result.status, result.depth, result.links_found, result.fetch_time_ms, result.timestamp
    )
    .execute(pool)
    .await?;
    Ok(())
}
```

**Alternative:** Write JSON lines to file:

```rust
use serde_json;
let file = std::fs::File::create("results.jsonl")?;
writeln!(file, "{}", serde_json::to_string(&result)?)?;
```

---

### Step 12: CLI with Clap

**Goal:** Parse arguments: seed URL, max-pages, workers, output path.

**Implementation:**

```rust
use clap::Parser;

#[derive(Parser)]
#[command(author, version, about)]
struct Cli {
    /// Seed URL to start crawling
    #[arg(short, long)]
    url: String,

    /// Maximum pages to crawl
    #[arg(short = 'n', long, default_value = "100")]
    max_pages: usize,

    /// Number of concurrent workers
    #[arg(short, long, default_value = "10")]
    workers: usize,

    /// Output file (JSON lines)
    #[arg(short, long, default_value = "results.jsonl")]
    output: String,

    /// Maximum crawl depth
    #[arg(short, long, default_value = "3")]
    depth: usize,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    // Run crawler with cli.url, cli.max_pages, etc.
}
```

**Commands:**

```bash
cargo run -- --url https://example.com --max-pages 50 --workers 5
cargo run -- --help
```

---

### Step 13: Integration Tests

**Goal:** Test crawler against local HTTP server.

**Implementation:**

```rust
// tests/integration_test.rs
use wiremock::{MockServer, Mock, ResponseTemplate};
use wiremock::matchers::*;

#[tokio::test]
async fn test_crawl_local_server() {
    let mock_server = MockServer::start().await;

    Mock::given(path("/"))
        .respond_with(ResponseTemplate::new(200).set_body_string(
            r#"<a href="/page1">Page 1</a>"#
        ))
        .mount(&mock_server)
        .await;

    Mock::given(path("/page1"))
        .respond_with(ResponseTemplate::new(200).set_body_string("Content"))
        .mount(&mock_server)
        .await;

    let seed = url::Url::parse(&mock_server.uri()).unwrap();
    // Run crawler, assert 2 URLs visited
}
```

**Commands:**

```bash
cargo test --test integration_test
```

---

### Step 14: CI Pipeline

**Goal:** Automate formatting, linting, and tests on GitHub Actions.

**`.github/workflows/ci.yml`:**

```yaml
name: CI

on: [push, pull_request]

jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v3
      - uses: actions-rs/toolchain@v1
        with:
          toolchain: stable
      - run: cargo fmt --check
      - run: cargo clippy -- -D warnings
      - run: cargo test --all
```

---

### Step 15: Polish

**Goal:** Write README, add license, document architecture.

**README.md outline:**

```markdown
# Concurrent Web Crawler

High-performance async web crawler in Rust using Tokio.

## Features

- Concurrent fetching with configurable workers
- URL deduplication and depth control
- Politeness: robots.txt, per-host limits
- Structured logging and retries

## Usage

\`\`\`bash
cargo run -- --url https://example.com --max-pages 100 --workers 10
\`\`\`

## Architecture

(Include ASCII diagram from Section 4)

## Testing

\`\`\`bash
cargo test
\`\`\`

## License

MIT
```

---

## Concurrency Design Decisions

### Why Tokio + mpsc?

- **Tokio:** De facto standard for async Rust, mature ecosystem, excellent performance.
- **mpsc channel:** Simple producer-consumer pattern. Workers pull from shared queue, no contention on popping (Tokio handles it).
- **Alternative:** `FuturesUnordered` for dynamic task sets, but mpsc is more explicit for work queue pattern.

### Work Queue vs. Work Stealing

For a resume project, a centralized queue is simpler and sufficient. Work-stealing (like Rayon) is for CPU-bound tasks. Network I/O benefits more from async than parallelism.

### Spawning Workers Snippet

```rust
let mut handles = vec![];
for worker_id in 0..num_workers {
    let rx = rx.clone();
    let tx = tx.clone();
    let handle = tokio::spawn(async move {
        while let Some(item) = rx.recv().await {
            // Process item
        }
    });
    handles.push(handle);
}
// Close channel and await
drop(tx);
for handle in handles {
    handle.await.unwrap();
}
```

### Semaphore for Concurrency

Semaphore limits active tasks without blocking task spawning. Acquire permit before fetch, release after. Per-host semaphores prevent hammering single domains.

---

## Error Handling & Robustness

### Retry Strategy

- Transient errors (timeouts, 5xx): retry up to 3 times with exponential backoff (100ms, 200ms, 400ms).
- Permanent errors (4xx, DNS failure): log and skip.

### Timeouts

Set per-request timeout (10s) and overall crawl timeout (optional).

### Graceful Shutdown

Handle Ctrl+C:

```rust
use tokio::signal;

tokio::select! {
    _ = signal::ctrl_c() => {
        info!("Shutdown signal received");
        drop(tx); // Close queue
    }
}
```

### Task Cancellation

Tokio tasks are cancellable. Drop `JoinHandle` or use `CancellationToken` for cooperative cancellation.

---

## Testing Plan

### Unit Tests

- **Link extraction:** Parse various HTML snippets, assert correct URLs.
- **URL normalization:** Test relative/absolute, fragments, query params.
- **Robots.txt parsing:** Mock robots.txt, assert allowed/disallowed paths.

### Integration Tests

- Spin up `wiremock` server with 10 interconnected pages.
- Run crawler, assert all pages visited, no duplicates.
- Test depth limiting: seed → 2 levels deep, verify no 3rd level.

### Property Tests (Optional)

Use `proptest` to generate random HTML, assert no panics.

### Commands

```bash
cargo test                     # All tests
cargo test --test integration  # Integration only
cargo test -- --nocapture      # Show println! output
```

---

## Performance & Measurement

### Metrics to Track

- **Pages/second:** Count fetched URLs / elapsed time.
- **Memory usage:** Monitor RSS with `htop` or `/proc/self/status`.
- **Concurrency utilization:** Log semaphore permits acquired.

### Tuning Parameters

- Increase workers (10 → 50) for I/O-bound workloads.
- Adjust per-host limit (2 → 5) based on politeness vs. speed tradeoff.
- Use bounded channel if memory grows unbounded.

### Minimal Benchmark

Crawl localhost server with 1000 static pages:

```bash
time cargo run --release -- --url http://localhost:8000 --max-pages 1000 --workers 20
```

Target: <20 seconds on modern hardware.

---

## Security & Politeness

### Robots.txt

Fetch `/robots.txt` once per domain, cache in memory. Check `Disallow` rules before fetching paths. Use `robotstxt` crate for parsing.

### Per-Host Limits

Limit concurrent requests per domain (2-5) to avoid overwhelming servers. Use `DashMap<String, Arc<Semaphore>>` keyed by hostname.

### Crawl Delay

Respect `Crawl-delay` directive in robots.txt. Insert `tokio::time::sleep` between requests to same host.

### Untrusted HTML

`scraper` uses `html5ever`, which is memory-safe. No risk of XSS (not rendering). Beware of zip bombs in compressed responses (add size limit).

### DNS Amplification

Limit total requests per domain to prevent accidental DDoS. Track request counts per host.

---

## Deliverables

### MVP Checklist

- [ ] Fetch and parse HTML from seed URL
- [ ] Extract and normalize links
- [ ] Concurrent crawling with 10+ workers
- [ ] URL deduplication (no re-fetches)
- [ ] Depth limiting (configurable)
- [ ] Global and per-host concurrency limits
- [ ] Basic robots.txt support (disallow rules)
- [ ] Retry logic with exponential backoff
- [ ] Structured logging (tracing)
- [ ] CLI with help and args (clap)
- [ ] Export results to JSON or SQLite
- [ ] Integration test with local server
- [ ] CI: fmt, clippy, tests
- [ ] README with usage examples

### Stretch Goals

- [ ] Incremental crawling (resume from checkpoint)
- [ ] Distributed crawling (Redis queue, multiple workers)
- [ ] Sitemap generation (`sitemap.xml`)
- [ ] Full-text indexing (Tantivy or Meilisearch)
- [ ] Prometheus metrics endpoint
- [ ] Docker image for deployment
- [ ] Web UI dashboard (Axum + HTMX)

### Resume Bullet Example

> **Concurrent Web Crawler** (Rust, Tokio, SQLite)  
> Built high-performance async web crawler processing 1000+ pages with 20 concurrent workers, featuring URL deduplication, robots.txt compliance, exponential backoff retries, and structured logging. Achieved 50+ pages/sec throughput on localhost benchmarks.

---

## File Layout

```
concurrent-web-crawler/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── SPECIFICATION.md          # This document
├── LICENSE
├── .gitignore
├── .github/
│   └── workflows/
│       └── ci.yml
├── src/
│   ├── main.rs               # CLI entry point, Tokio runtime
│   ├── crawler.rs            # Orchestrator, worker loop
│   ├── fetcher.rs            # HTTP client, retries, timeouts
│   ├── parser.rs             # Link extraction, scraper
│   ├── robots.rs             # robots.txt parsing and caching
│   ├── storage.rs            # SQLite/JSON output
│   └── config.rs             # CLI args struct (Clap)
├── tests/
│   └── integration_test.rs   # wiremock-based tests
└── examples/
    └── simple_crawl.rs       # Minimal usage example
```

---

## Commands & Runbook

### Build & Run

```bash
# Development build
cargo build

# Release build (optimized)
cargo build --release

# Run with default args
cargo run --release

# Run with custom args
cargo run --release -- --url https://example.com --max-pages 50 --workers 10 --depth 2 --output results.jsonl

# Show help
cargo run -- --help
```

### Testing

```bash
# Run all tests
cargo test

# Run with output
cargo test -- --nocapture

# Run specific test
cargo test test_extract_links

# Integration tests only
cargo test --test integration_test
```

### Linting & Formatting

```bash
# Check formatting
cargo fmt --check

# Auto-format
cargo fmt

# Run clippy
cargo clippy -- -D warnings
```

### Example Local Crawl

```bash
# Start simple HTTP server (Python)
python3 -m http.server 8000

# In another terminal, crawl localhost
cargo run --release -- --url http://localhost:8000 --max-pages 100 --workers 5 --output crawl.jsonl

# View results
cat crawl.jsonl | jq .
```

### Expected Output

```
2024-11-23T12:00:00Z INFO concurrent_web_crawler: Starting crawler seed=http://localhost:8000 workers=5
2024-11-23T12:00:01Z INFO concurrent_web_crawler: Fetching url=http://localhost:8000 depth=0
2024-11-23T12:00:01Z INFO concurrent_web_crawler: Found 10 links
...
2024-11-23T12:00:10Z INFO concurrent_web_crawler: Crawl complete pages=100 duration=10s
```

---

## Estimated Timeline & Milestones

### Week 1: Foundation (MVP Core)

- [ ] Day 1: Setup repo, cargo, CI skeleton
- [ ] Day 2: Implement fetcher + parser (steps 2-3)
- [ ] Day 3: Sequential crawler (step 4)
- [ ] Day 4: Concurrent workers + mpsc (step 5)
- [ ] Day 5: Deduplication + depth control (step 6)
- [ ] Weekend: Concurrency limits (step 7)

### Week 2: Robustness & Polish

- [ ] Day 1: Robots.txt support (step 8)
- [ ] Day 2: Retries + backoff (step 9)
- [ ] Day 3: Structured logging (step 10)
- [ ] Day 4: CLI + storage (steps 11-12)
- [ ] Day 5: Integration tests (step 13)
- [ ] Weekend: CI, README, polish (steps 14-15)

### Week 3-4: Stretch Goals (Optional)

- [ ] Incremental crawling (checkpointing)
- [ ] SQLite persistence + query interface
- [ ] Docker image
- [ ] Web dashboard

**Weekend Project Variant:** Focus on MVP only (steps 1-12), skip SQLite and advanced tests. Target 2-3 full days of work.

---

## Appendix

### References

- **Tokio Tutorial:** https://tokio.rs/tokio/tutorial
- **Reqwest Docs:** https://docs.rs/reqwest
- **Scraper Docs:** https://docs.rs/scraper
- **Clap Docs:** https://docs.rs/clap
- **Tracing Docs:** https://docs.rs/tracing
- **Robotstxt Spec:** https://www.robotstxt.org/

### Similar Projects

- **spider-rs:** https://github.com/spider-rs/spider
- **crawl:** https://github.com/rust-lang/crates.io-crawler

### Troubleshooting Tips

- **Worker tasks hang:** Check if channel sender is dropped to close queue.
- **Memory grows unbounded:** Switch to bounded channel or add max-queue-size limit.
- **Slow crawling:** Increase workers, check per-host semaphore limits, profile with `tokio-console`.
- **SSL errors:** Update `reqwest` and system CA certs.
- **Robots.txt not working:** Log fetched robots.txt, verify parsing logic.

---

## QA Checklist

Before adding this project to your resume, verify:

### Functionality

- [ ] Crawls at least 100 pages without crashes
- [ ] No duplicate URLs fetched (check logs or DB)
- [ ] Respects depth limit (max depth = 3, verify no depth 4 URLs)
- [ ] Obeys robots.txt disallow rules (test with known disallowed path)
- [ ] Handles network errors gracefully (test with invalid URL)

### Performance

- [ ] Processes ≥20 pages/sec on localhost test server (1000 pages in <50s)
- [ ] Memory usage stable (<500MB for 1000 pages)
- [ ] CPU usage scales with worker count

### Code Quality

- [ ] `cargo fmt --check` passes
- [ ] `cargo clippy -- -D warnings` passes with no warnings
- [ ] All tests pass (`cargo test`)
- [ ] No `unwrap()` in production code paths (use proper error handling)

### Documentation

- [ ] README has clear usage instructions and examples
- [ ] Code has doc comments on public functions (`///`)
- [ ] Architecture diagram in README or SPECIFICATION
- [ ] Example output shown in README

### CI/CD

- [ ] GitHub Actions runs on push and PR
- [ ] CI includes fmt, clippy, and test jobs
- [ ] All CI jobs passing on main branch

### Professionalism

- [ ] LICENSE file present (MIT or Apache-2.0)
- [ ] `.gitignore` excludes target/ and build artifacts
- [ ] Meaningful commit messages (not "fix", "update")
- [ ] No hardcoded credentials or API keys

### Resume Readiness

- [ ] GitHub repo is public and well-organized
- [ ] README has demo GIF or screenshot (optional but impactful)
- [ ] Repo has at least one release tag (v1.0.0)
- [ ] Resume bullet highlights: concurrency, performance metrics, tech stack
- [ ] Can demo the project live in 2 minutes (important for interviews)

---

**End of Specification Document**

_Version 1.0 — Ready for implementation. Good luck building your crawler!_
