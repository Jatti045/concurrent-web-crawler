use reqwest::Client;
use std::time::Duration;

/// Fetches a URL and returns the HTML body as a String.
///
/// # Arguments
/// * `client` - A reqwest Client for making HTTP requests.
/// * `url` - The URL to fetch
///
/// # Returns
/// * `Ok(string)` - The response body on success
/// * `Err(reqwest::Error)` - On network error, timeouts, or non-success status
pub async fn fetch_url(client: &Client, url: &str) -> Result<String, reqwest::Error> {
    let response = client
        .get(url)
        .timeout(Duration::from_secs(10))
        .send()
        .await?;

    // Check if status is successfull (2xx)
    let response = response.error_for_status()?;

    // Read the response body as text
    let body = response.text().await?;

    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_fetch_url_success() {
        let client = Client::new();
        let result = fetch_url(&client, "https://google.com").await;

        assert!(result.is_ok());
        let html = result.unwrap();
        assert!(html.contains("Google"));
        assert!(html.len() > 100);
    }

    #[tokio::test]
    async fn test_fetch_url_404() {
        let client = Client::new();
        let result = fetch_url(&client, "https://httpbin.org/status/404").await;

        assert!(result.is_err());
    }
}
