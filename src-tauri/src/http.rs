//! What went wrong with a web request, as a sentence. reqwest's own message is often only
//! "error decoding response body" or "error sending request", with the reason (a timeout, a
//! dropped connection) underneath it; and its URL can carry a password (LoTW's does), so it's
//! never shown.

/// `service` and what went wrong: the reason, not just reqwest's outer message.
pub fn describe(service: &str, e: reqwest::Error) -> String {
    if e.is_timeout() {
        return format!("{service} took too long: it stopped sending, and the request timed out");
    }
    if e.is_connect() {
        return format!("Couldn't reach {service}: check the internet connection");
    }
    let e = e.without_url();
    let mut text = e.to_string();
    // The reasons underneath, without repeating one.
    let mut source = std::error::Error::source(&e);
    while let Some(s) = source {
        let line = s.to_string();
        if !line.is_empty() && !text.contains(&line) {
            text.push_str(": ");
            text.push_str(&line);
        }
        source = s.source();
    }
    format!("{service}: {text}")
}
