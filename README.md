![Laravel Rust SavvyCal](banners/laravel-rust-savvycal.png)

# Laravel Rust SavvyCal

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-savvycal?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-savvycal/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-savvycal/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-savvycal/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-savvycal?style=flat-square)](LICENSE.md)

SavvyCal API client for [Laravel for Rust](https://laravel.com/rust). It covers:

- the authenticated account;
- scheduling links: list, show, create, update, delete, duplicate, toggle, open slots;
- events: list, show, book, cancel;
- webhooks: list, create, delete.

Built on the framework's HTTP client — `laravel::http::client::fake()` works in your tests.

Rust port of [jeffersongoncalves/laravel-savvycal](https://github.com/jeffersongoncalves/laravel-savvycal).

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-savvycal = { git = "https://github.com/jeffersongoncalves/laravel-rust-savvycal" }
```

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(laravel_rust_savvycal::SavvyCalServiceProvider);
    })
```

## Configuration

| Env | Default | Meaning |
|---|---|---|
| `SAVVYCAL_API_KEY` | — | Personal access token (sent as a Bearer token) |
| `SAVVYCAL_TIMEOUT` | `8` | Request timeout, in seconds |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_savvycal::{SavvyCal, SavvyCalError};
use serde_json::json;

async fn example(cal: Inject<SavvyCal>) -> Result<(), SavvyCalError> {
    let me = cal.me().await?;

    let link = cal.create_link("Intro call", Some("intro"), Some(30)).await?;
    cal.update_link("link_123", json!({ "name": "Discovery call" })).await?;
    cal.link_slots("link_123", Some("2026-12-01T00:00:00Z"), Some("2026-12-08T00:00:00Z")).await?;
    cal.toggle_link("link_123").await?;

    cal.events(&[("limit", "20".into())]).await?;
    cal.create_event("link_123", "2026-12-03T14:00:00Z", "Taylor", "taylor@example.com").await?;
    cal.cancel_event("evt_123").await?;

    cal.create_webhook("https://example.com/savvycal", &["event.created", "event.canceled"]).await?;
    Ok(())
}
```

Every call returns SavvyCal's JSON as `serde_json::Value`; deletes return `()`. Optional arguments left as `None` are not sent.

Errors (the PHP package returned `null`/`false` instead):

- `Api { status, message, body }`: SavvyCal refused the call. `body` holds the whole JSON.
- `Http`: the request itself failed.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
