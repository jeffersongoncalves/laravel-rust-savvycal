use laravel::Application;
use laravel::config::Env;
use laravel::http::client;
use laravel_rust_savvycal::{SavvyCal, SavvyCalConfig, SavvyCalError};
use serde_json::{Value, json};

fn savvycal() -> SavvyCal {
    SavvyCal::new(SavvyCalConfig {
        token: "pt_secret".into(),
        ..SavvyCalConfig::default()
    })
}

#[tokio::test]
async fn calls_the_api() {
    Application::configure()
        .replace_env(Env::default())
        .create()
        .scope(async || {
            let http = client::fake().with("*", json!({ "id": "link_1" }));
            let cal = savvycal();
            cal.create_link("Intro call", None, Some(30)).await.unwrap();
            cal.update_link("link_1", json!({ "name": "Chat" }))
                .await
                .unwrap();
            cal.link_slots("link_1", Some("2026-12-01T00:00:00Z"), None)
                .await
                .unwrap();
            cal.events(&[("limit", "10".into())]).await.unwrap();
            cal.create_webhook("https://app.test/hook", &["event.created"])
                .await
                .unwrap();
            cal.delete_link("link_1").await.unwrap();

            let sent = http.sent();
            assert_eq!(sent[0].url(), "https://api.savvycal.com/v1/scheduling-links");
            assert_eq!(sent[0].header("authorization"), Some("Bearer pt_secret"));
            let body: Value = sent[0].json().unwrap();
            assert_eq!(body, json!({ "name": "Intro call", "duration_minutes": 30 }));

            assert_eq!(sent[1].method(), "PATCH");
            assert_eq!(
                sent[2].url(),
                "https://api.savvycal.com/v1/scheduling-links/link_1/slots?start_time=2026-12-01T00%3A00%3A00Z"
            );
            assert_eq!(sent[3].url(), "https://api.savvycal.com/v1/events?limit=10");
            let body: Value = sent[4].json().unwrap();
            assert_eq!(body["events"], json!(["event.created"]));
            assert_eq!(sent[5].method(), "DELETE");
        })
        .await;
}

#[tokio::test]
async fn returns_api_errors() {
    Application::configure()
        .replace_env(Env::default())
        .create()
        .scope(async || {
            let _http = client::fake().with(
                "*",
                client::response()
                    .status(404)
                    .json(json!({ "message": "Not found" })),
            );
            let Err(SavvyCalError::Api {
                status, message, ..
            }) = savvycal().event("evt_x").await
            else {
                panic!("expected an API error");
            };
            assert_eq!((status, message.as_str()), (404, "Not found"));
        })
        .await;
}
