//! Emailing the operator when a new callsign is waiting for approval, through an SMTP
//! account (Gmail with an app password, or any other).
//!
//! Configured from the environment; with no `QSOX_CHAT_SMTP_USER` nothing is sent:
//! - `QSOX_CHAT_SMTP_HOST` (default `smtp.gmail.com`), `QSOX_CHAT_SMTP_PORT` (default 587,
//!   STARTTLS; 465 is TLS from the start).
//! - `QSOX_CHAT_SMTP_USER`, `QSOX_CHAT_SMTP_PASSWORD`: the account (for Gmail, the address
//!   and an app password).
//! - `QSOX_CHAT_NOTIFY_TO`: where to send (default the account's own address).
//! - `QSOX_CHAT_NOTIFY_PER_HOUR`: at most this many emails an hour (default 20), so a flood
//!   of made-up callsigns can't flood the inbox.

use lettre::message::{Mailbox, header::ContentType};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct Notifier {
    mailer: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
    to: Mailbox,
    per_hour: usize,
    sent: Mutex<VecDeque<Instant>>,
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

impl Notifier {
    /// The notifier the environment sets up, or None if it doesn't (or the settings are
    /// wrong, which is said in the log).
    pub fn from_env() -> Option<Notifier> {
        let user = env("QSOX_CHAT_SMTP_USER")?;
        let made = (|| -> Result<Notifier, String> {
            let password = env("QSOX_CHAT_SMTP_PASSWORD").ok_or("QSOX_CHAT_SMTP_PASSWORD isn't set")?;
            // Google shows app passwords in groups of four: the spaces aren't part of it.
            let password: String = password.chars().filter(|c| !c.is_whitespace()).collect();
            let host = env("QSOX_CHAT_SMTP_HOST").unwrap_or_else(|| "smtp.gmail.com".into());
            let port: u16 = env("QSOX_CHAT_SMTP_PORT").and_then(|p| p.parse().ok()).unwrap_or(587);
            let builder = if port == 465 {
                AsyncSmtpTransport::<Tokio1Executor>::relay(&host)
            } else {
                AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&host)
            }
            .map_err(|e| format!("{host}: {e}"))?;
            let mailer = builder
                .port(port)
                .credentials(Credentials::new(user.clone(), password))
                .timeout(Some(Duration::from_secs(30)))
                .build();
            let from: Mailbox = format!("QSOXchange chat <{user}>").parse().map_err(|e| format!("QSOX_CHAT_SMTP_USER: {e}"))?;
            let to: Mailbox = env("QSOX_CHAT_NOTIFY_TO")
                .unwrap_or_else(|| user.clone())
                .parse()
                .map_err(|e| format!("QSOX_CHAT_NOTIFY_TO: {e}"))?;
            let per_hour = env("QSOX_CHAT_NOTIFY_PER_HOUR").and_then(|n| n.parse().ok()).unwrap_or(20);
            Ok(Notifier { mailer, from, to, per_hour, sent: Mutex::new(VecDeque::new()) })
        })();
        match made {
            Ok(n) => Some(n),
            Err(e) => {
                eprintln!("email notifications off: {e}");
                None
            }
        }
    }

    pub fn to(&self) -> String {
        self.to.email.to_string()
    }

    /// Whether another email may go now (and count it if so).
    fn may_send(&self) -> bool {
        let now = Instant::now();
        let mut sent = self.sent.lock().unwrap_or_else(|e| e.into_inner());
        while sent.front().is_some_and(|t| now.duration_since(*t) > Duration::from_secs(3600)) {
            sent.pop_front();
        }
        if sent.len() >= self.per_hour {
            return false;
        }
        sent.push_back(now);
        true
    }

    /// Tell the operator `call` (from `ip`) is waiting for approval. Errors go to the log.
    pub async fn pending(&self, call: &str, ip: &str) {
        if !self.may_send() {
            eprintln!("email about {call} not sent: {} already sent in the last hour", self.per_hour);
            return;
        }
        let body = format!(
            "{call} has asked to join the QSOXchange chat, from {ip}.\n\n\
             To let them in, on the server:\n\n    \
             docker exec qsoxchange-chat qsoxchange-chat approve {call}\n\n\
             To keep them out:\n\n    \
             docker exec qsoxchange-chat qsoxchange-chat block {call}\n\n\
             Worth checking the callsign on https://www.qrz.com/db/{call} first. \
             Everyone waiting: docker exec qsoxchange-chat qsoxchange-chat list\n"
        );
        let email = Message::builder()
            .from(self.from.clone())
            .to(self.to.clone())
            .subject(format!("QSOXchange chat: {call} is waiting for approval"))
            .header(ContentType::TEXT_PLAIN)
            .body(body);
        let result = match email {
            Ok(email) => self.mailer.send(email).await.map(|_| ()).map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        };
        match result {
            Ok(()) => eprintln!("emailed {} about {call}", self.to.email),
            Err(e) => eprintln!("email about {call} not sent: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_more_than_the_hourly_limit() {
        let n = Notifier {
            mailer: AsyncSmtpTransport::<Tokio1Executor>::unencrypted_localhost(),
            from: "chat <a@example.org>".parse().unwrap(),
            to: "b@example.org".parse().unwrap(),
            per_hour: 2,
            sent: Mutex::new(VecDeque::new()),
        };
        assert!(n.may_send());
        assert!(n.may_send());
        assert!(!n.may_send());
    }
}
