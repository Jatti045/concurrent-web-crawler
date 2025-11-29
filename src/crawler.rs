use crate::{fetcher, parser};
use reqwest::Client;
use url::Url;
use std::collections::{HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use dashmap::DashSet;
use tokio::sync::mpsc;


/// A simple sequential crawler that follows links breadth-first
pub struct SequentialCrawler {
    client: Client,
    visited: HashSet<Url>,
    queue: VecDeque<Url>,
    max_pages: usize,
    pages_crawled: usize,
}

impl SequentialCrawler {
    /// Creates a new sequential crawler
    /// 
    /// # Arguments
    /// * `max_pages` - Maximum number of pages to crawl before stopping
    pub fn new(max_pages: usize) -> Self {
        Self {
            client: Client::new(),
            visited: HashSet::new(),
            queue: VecDeque::new(),
            max_pages,
            pages_crawled: 0,
        }
    }

    /// Adds a seed URL to start crawling from
    pub fn add_seed(&mut self, url: Url) {
        if !self.visited.contains(&url) {
            self.queue.push_back(url);
        }
    }

    /// Runs the crawler until max_pages is reached or queue is empty
    /// 
    /// # Returns
    /// A vector of all successfully crawled URLs
    pub async fn run(&mut self) -> Vec<Url> {
        let mut results = Vec::new();

        while let Some(url) = self.queue.pop_front() {
            // Stop if we've reached the limit
            if self.pages_crawled >= self.max_pages {
                break;
            }

            // Skip if already visited
            if self.visited.contains(&url) {
                continue;
            }

            // Mark as visited
            self.visited.insert(url.clone());
            println!("[{}] crawling: {}", self.pages_crawled + 1, url);

            // Fetch the page
            let html = match fetcher::fetch_url(&self.client, url.as_str()).await {
                Ok(html) => html,
                Err(e) => {
                    eprintln!("✗ Failed to fetch {}: {}", url, e);
                    continue;
                }
            };

            self.pages_crawled += 1;
            results.push(url.clone());

            // Extract and enqueue new links
            let links = parser::extract_links(&html, &url);
            println!("  → Found {} links", links.len());

            for link in links {
                if !self.visited.contains(&link) && !self.queue.contains(&link) {
                    self.queue.push_back(link);
                }
            }

            println!("  → Queue size: {}", self.queue.len());
        }

        println!("Crawling complete!");
        println!("Total pages crawled: {}", self.pages_crawled);
        println!("Total unique URLs visited: {}", self.visited.len());

        results
    }
}

/// A concurrent crawler that uses multiple worker tasks 
pub struct ConcurrentCrawler {
    max_pages: usize,
    num_workers: usize,
}

impl ConcurrentCrawler {
    /// Creates a new concurrent crawler
    /// 
    /// # Arguments
    /// * `max_pages` - Maximum number of pages to crawl
    /// * `num_workers` - Number of concurrent worker tasks
    pub fn new(max_pages: usize, num_workers: usize) -> Self {
        Self {
            max_pages,
            num_workers,
        }
    }

    /// Runs the concurrent crawler
    /// 
    /// # Arguments
    /// * `seed` - The starting URL
    /// 
    /// # Returns
    /// A vector of all successfully crawled URLs
    pub async fn run(&self, seed: Url) -> Vec<Url> {
        // Shared state
        let visited = Arc::new(DashSet::new());
        let results = Arc::new(DashSet::new());
        let pages_crawled = Arc::new(AtomicUsize::new(0));
        let client = Arc::new(Client::new());

        // Channel for distributing work to workers
        let (tx, rx) = mpsc::unbounded_channel::<Url>();
        let rx = Arc::new(tokio::sync::Mutex::new(rx));

        // Mark seed as visited and send it 
        visited.insert(seed.clone());
        tx.send(seed).expect("Failed to send seed");

        // Spawn worker tasks
        let mut handles = Vec::new();
        for worker_id in 0..self.num_workers {
            let rx = Arc::clone(&rx);
            let tx = tx.clone();
            let visited = Arc::clone(&visited);
            let results = Arc::clone(&results);
            let client = Arc::clone(&client);
            let pages_crawled = Arc::clone(&pages_crawled);
            let max_pages = self.max_pages;

            let handle = tokio::spawn(async move {
                loop {
                    // Try to get work from queue
                    let url = {
                        let mut rx_guard = rx.lock().await;
                        rx_guard.recv().await
                    };

                    let url = match url {
                        Some(url) => url,
                        None => break, // Channel closed, no more work
                    };

                    // Check if we've reached the limit
                    let count = pages_crawled.load(Ordering::Relaxed);
                    if count >= max_pages {
                        break;
                    }

                    // Process this URL
                    let new_count = pages_crawled.fetch_add(1, Ordering::Relaxed) + 1;
                    println!("[Worker {}][{}] crawling: {}", worker_id, new_count, url);

                    // Fetch page
                    let html = match fetcher::fetch_url(&client, url.as_str()).await {
                        Ok(html) => html,
                        Err(e) => {
                            eprintln!("✗ Failed to fetch {}: {}", url, e);
                            continue;
                        }
                    };

                    results.insert(url.clone());

                    // Extract and enqueue new links
                    let links = parser::extract_links(&html, &url);
                    println!("  → Found {} links", links.len());

                    for link in links {
                        if visited.insert(link.clone()) {
                            // Only send if not already visited
                            let _ = tx.send(link);
                        }
                    }
                }

                println!("[Worker {}] Exiting", worker_id);
            });
            handles.push(handle);
        }

        // Drop the original sender so workers know when to stop
        drop(tx);

        // Wait for all workers to complete
        for handle in handles {
            handle.await.expect("Worker panicked");
        }

        // Collect results
        let final_results: Vec<Url> = results.iter().map(|r| r.clone()).collect();

        println!("\n=== Concurrent Crawl Complete ===");
        println!("Pages crawled: {}", final_results.len());
        println!("Unique URLs visited: {}", visited.len());

        final_results
    }
}



#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_sequential_crawler_single_page() {
        let mut crawler = SequentialCrawler::new(1);
        let seed = Url::parse("https://google.com").unwrap();
        crawler.add_seed(seed);

        let results = crawler.run().await;
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].as_str(), "https://google.com/");
    }

/*     #[tokio::test]
    async fn test_sequential_crawler_deduplication() {
        let mut crawler = SequentialCrawler::new(5);
        let seed = Url::parse("htts://google.com").unwrap();

        // Add same URL multiple times
        crawler.add_seed(seed.clone());
        crawler.add_seed(seed.clone());
        crawler.add_seed(seed.clone());

        let results = crawler.run().await;

        // Should only crawl once
        assert_eq!(results.len(), 1);
    } */
}