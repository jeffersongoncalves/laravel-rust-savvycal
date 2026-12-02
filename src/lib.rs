//! SavvyCal API client for Laravel for Rust: account, scheduling links (CRUD, duplicate,
//! toggle, slots), events (list, create, cancel) and webhooks.

use std::fmt;
use std::time::Duration;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use serde_json::{Map, Value, json};

/// SavvyCal API base URL.
pub const BASE_URL: &str = "https://api.savvycal.com/v1";

/// Package config, read from `SAVVYCAL_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavvyCalConfig {
    /// Personal access token. `SAVVYCAL_API_KEY`.
    pub token: String,
    /// `SAVVYCAL_TIMEOUT` in seconds, default 8.
    pub timeout: Duration,
}

impl Default for SavvyCalConfig {
    fn default() -> Self {
        Self {
            token: String::new(),
            timeout: Duration::from_secs(8),
        }
    }
}

/// A failed call.
#[derive(Debug)]
pub enum SavvyCalError {
    /// SavvyCal refused the call. `body` holds the whole JSON body (or `null`).
    Api {
        status: u16,
        message: String,
        body: Value,
    },
    Http(client::Error),
}

impl fmt::Display for SavvyCalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Api { message, .. } => f.write_str(message),
            Self::Http(error) => write!(f, "SavvyCal request failed: {error}"),
        }
    }
}

impl std::error::Error for SavvyCalError {}

pub type Result<T> = std::result::Result<T, SavvyCalError>;

/// Query string pairs.
pub type Query<'a> = &'a [(&'a str, String)];

/// Builds a JSON object, leaving out `None` values (SavvyCal treats a present `null` as a value).
fn compact<const N: usize>(pairs: [(&str, Option<Value>); N]) -> Value {
    Value::Object(
        pairs
            .into_iter()
            .filter_map(|(key, value)| value.map(|value| (key.to_owned(), value)))
            .collect::<Map<_, _>>(),
    )
}

/// SavvyCal API client.
#[derive(Debug, Clone, Default)]
pub struct SavvyCal {
    config: SavvyCalConfig,
}

#[allow(clippy::missing_errors_doc)]
impl SavvyCal {
    #[must_use]
    pub fn new(config: SavvyCalConfig) -> Self {
        Self { config }
    }

    fn http(&self) -> PendingRequest {
        let request = PendingRequest::new()
            .base_url(BASE_URL)
            .timeout(self.config.timeout)
            .accept_json();
        if self.config.token.is_empty() {
            request
        } else {
            request.token(&self.config.token)
        }
    }

    async fn send(request: PendingRequest) -> Result<Value> {
        let response = request.send().await.map_err(SavvyCalError::Http)?;
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let status = response.status().as_u16();
            let message = body["message"]
                .as_str()
                .or_else(|| body["error"].as_str())
                .map_or_else(
                    || format!("SavvyCal API error (HTTP {status})."),
                    str::to_owned,
                );
            return Err(SavvyCalError::Api {
                status,
                message,
                body,
            });
        }
        Ok(body)
    }

    pub async fn get(&self, path: &str, query: Query<'_>) -> Result<Value> {
        Self::send(self.http().get(path).query(query.to_vec())).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<Value> {
        Self::send(self.http().post(path).json(body)).await
    }

    pub async fn patch(&self, path: &str, body: Value) -> Result<Value> {
        Self::send(self.http().patch(path).json(body)).await
    }

    pub async fn delete(&self, path: &str) -> Result<()> {
        Self::send(self.http().delete(path)).await.map(drop)
    }

    /// The authenticated user.
    pub async fn me(&self) -> Result<Value> {
        self.get("/me", &[]).await
    }

    /// Scheduling links. `query`: SavvyCal's filters/pagination (`limit`, `after`, ...).
    pub async fn links(&self, query: Query<'_>) -> Result<Value> {
        self.get("/scheduling-links", query).await
    }

    pub async fn link(&self, id: &str) -> Result<Value> {
        self.get(&format!("/scheduling-links/{id}"), &[]).await
    }

    pub async fn create_link(
        &self,
        name: &str,
        slug: Option<&str>,
        duration_minutes: Option<u32>,
    ) -> Result<Value> {
        let body = compact([
            ("name", Some(json!(name))),
            ("slug", slug.map(|slug| json!(slug))),
            ("duration_minutes", duration_minutes.map(|m| json!(m))),
        ]);
        self.post("/scheduling-links", body).await
    }

    /// `attributes`: any fields of the link to change.
    pub async fn update_link(&self, id: &str, attributes: Value) -> Result<Value> {
        self.patch(&format!("/scheduling-links/{id}"), attributes)
            .await
    }

    pub async fn delete_link(&self, id: &str) -> Result<()> {
        self.delete(&format!("/scheduling-links/{id}")).await
    }

    pub async fn duplicate_link(&self, id: &str) -> Result<Value> {
        self.post(&format!("/scheduling-links/{id}/duplicate"), json!({}))
            .await
    }

    /// Enables a disabled link, disables an enabled one.
    pub async fn toggle_link(&self, id: &str) -> Result<Value> {
        self.post(&format!("/scheduling-links/{id}/toggle"), json!({}))
            .await
    }

    /// Open slots of a link. Times are ISO 8601 strings.
    pub async fn link_slots(
        &self,
        id: &str,
        start_time: Option<&str>,
        end_time: Option<&str>,
    ) -> Result<Value> {
        let query: Vec<(&str, String)> = [("start_time", start_time), ("end_time", end_time)]
            .into_iter()
            .filter_map(|(key, value)| value.map(|value| (key, value.to_owned())))
            .collect();
        self.get(&format!("/scheduling-links/{id}/slots"), &query)
            .await
    }

    /// Events. `query`: SavvyCal's filters/pagination.
    pub async fn events(&self, query: Query<'_>) -> Result<Value> {
        self.get("/events", query).await
    }

    pub async fn event(&self, id: &str) -> Result<Value> {
        self.get(&format!("/events/{id}"), &[]).await
    }

    /// Books an event on a link. `start_at` is an ISO 8601 timestamp.
    pub async fn create_event(
        &self,
        scheduling_link_id: &str,
        start_at: &str,
        name: &str,
        email: &str,
    ) -> Result<Value> {
        let body = json!({
            "scheduling_link_id": scheduling_link_id,
            "start_at": start_at,
            "name": name,
            "email": email,
        });
        self.post("/events", body).await
    }

    pub async fn cancel_event(&self, id: &str) -> Result<Value> {
        self.post(&format!("/events/{id}/cancel"), json!({})).await
    }

    pub async fn webhooks(&self, query: Query<'_>) -> Result<Value> {
        self.get("/webhooks", query).await
    }

    /// `events`: the event types to deliver (`event.created`, `event.canceled`, ...).
    pub async fn create_webhook(&self, url: &str, events: &[&str]) -> Result<Value> {
        self.post("/webhooks", json!({ "url": url, "events": events }))
            .await
    }

    pub async fn delete_webhook(&self, id: &str) -> Result<()> {
        self.delete(&format!("/webhooks/{id}")).await
    }
}

/// Reads `SAVVYCAL_*` env vars and registers a shared [`SavvyCal`].
pub struct SavvyCalServiceProvider;

impl ServiceProvider for SavvyCalServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = SavvyCalConfig::default();
        config.set(SavvyCalConfig {
            token: env.get::<String>("SAVVYCAL_API_KEY").unwrap_or_default(),
            timeout: env
                .get::<u64>("SAVVYCAL_TIMEOUT")
                .map_or(defaults.timeout, Duration::from_secs),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<SavvyCalConfig>().clone();
        app.instance(SavvyCal::new(config));
    }
}
