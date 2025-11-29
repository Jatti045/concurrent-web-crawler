mod fetcher;
mod parser;
mod crawler;

use url::Url;

#[tokio::main]
async fn main() {
    println!("=== Concurrent Web Crawler ===\n");

    // Configuration
    let seed_url = "https://google.com";
    let max_pages = 20;
    let num_workers = 5;

    // Parse seed URL
    let seed = match Url::parse(seed_url) {
        Ok(url) => url,
        Err(e) => {
            eprintln!("✗ Invalid seed URL {}: {}", seed_url, e);
            return;
        }
    };

    // Create and run concurrent crawler
    let crawler = crawler::ConcurrentCrawler::new(max_pages, num_workers);
    let results = crawler.run(seed).await;

    // Print summary
    println!("\n=== Crawl Summary ===");
    println!("Successfully crawled {} pages:", results.len());
    for (i, url) in results.iter().take(10).enumerate() {
        println!("{}. {}", i + 1, url);
    }
    if results.len() > 10 {
        println!("...and {} more", results.len() - 10);
    }
}
