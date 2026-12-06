use async_trait::async_trait;
use lettre::{
    message::Mailbox, transport::smtp::authentication::Credentials, AsyncSmtpTransport,
    AsyncTransport, Message, Tokio1Executor,
};

use crate::{config::Config, error::ApiError};

/// Sends transactional email. The dev default logs the email instead.
#[async_trait]
pub trait Mailer: Send + Sync {
    async fn send_password_reset(&self, to: &str, link: &str) -> Result<(), ApiError>;
}

/// Local development mailer: the reset link goes to the server log.
pub struct LogMailer;

#[async_trait]
impl Mailer for LogMailer {
    async fn send_password_reset(&self, to: &str, link: &str) -> Result<(), ApiError> {
        tracing::info!(to, link, "password reset link (mailer is in log mode)");
        Ok(())
    }
}

/// Real SMTP mailer, used when SMTP_HOST is configured.
pub struct SmtpMailer {
    from: Mailbox,
    transport: AsyncSmtpTransport<Tokio1Executor>,
}

impl SmtpMailer {
    fn from_config(config: &Config) -> Result<Self, ApiError> {
        let host = config.smtp_host.clone().unwrap_or_default();
        let mut builder = AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&host)
            .map_err(|err| {
                tracing::error!(error = %err, "invalid SMTP relay");
                ApiError::Internal
            })?
            .port(config.smtp_port);
        if let (Some(user), Some(password)) = (&config.smtp_user, &config.smtp_password) {
            builder = builder.credentials(Credentials::new(user.clone(), password.clone()));
        }
        let from: Mailbox = config.smtp_from.parse().map_err(|err| {
            tracing::error!(error = %err, "invalid SMTP_FROM address");
            ApiError::Internal
        })?;
        Ok(Self {
            from,
            transport: builder.build(),
        })
    }
}

#[async_trait]
impl Mailer for SmtpMailer {
    async fn send_password_reset(&self, to: &str, link: &str) -> Result<(), ApiError> {
        let to_mailbox: Mailbox = to.parse().map_err(|err| {
            tracing::error!(error = %err, "invalid recipient address");
            ApiError::Internal
        })?;
        let message = Message::builder()
            .from(self.from.clone())
            .to(to_mailbox)
            .subject("Reset your Hypertube password")
            .body(format!(
                "Follow this link to set a new password. The link works once and expires soon.\n\n{link}\n"
            ))
            .map_err(|err| {
                tracing::error!(error = %err, "could not build email");
                ApiError::Internal
            })?;
        self.transport.send(message).await.map_err(|err| {
            tracing::error!(error = %err, "SMTP send failed");
            ApiError::Internal
        })?;
        Ok(())
    }
}

/// Picks the mailer from config: SMTP when configured, log mode otherwise.
pub fn mailer_from_config(config: &Config) -> Box<dyn Mailer> {
    if config.smtp_host.is_some() {
        match SmtpMailer::from_config(config) {
            Ok(mailer) => Box::new(mailer),
            Err(_) => {
                tracing::warn!("falling back to log mailer because SMTP configuration failed");
                Box::new(LogMailer)
            }
        }
    } else {
        Box::new(LogMailer)
    }
}
