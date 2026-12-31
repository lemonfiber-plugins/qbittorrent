use std::sync::Arc;

use axum::http::StatusCode;
use axum::Router;
use lemonfiber_adapter_kit::credential::Account;
use lemonfiber_adapter_kit::testing::{answers_under_its_key_alone, asked, unborne, KEY};
use lemonfiber_adapter_kit::Kit;
use lemonfiber_contract::adapter::ready_path;
use lemonfiber_fixtures::http::{Answer, Fake};

use super::{about, kit, ADDRESS, DIGEST, RELEASE, UPSTREAM};
use crate::qbittorrent::Qbittorrent;

fn in_front_of(fake: &Arc<Fake>) -> Kit {
    let qbittorrent = Qbittorrent::new(
        fake.clone(),
        ADDRESS,
        Arc::new(Account {
            username: "admin".to_owned(),
            password: ('a'..='p').collect(),
        }),
    );
    kit(KEY.to_owned(), Arc::new(qbittorrent))
}

fn served(fake: &Arc<Fake>) -> Router {
    in_front_of(fake).router()
}

async fn answered_by(fake: &Arc<Fake>, method: &str, path: &str) -> (StatusCode, Vec<u8>) {
    asked(served(fake), method, path, Some(KEY), "{}").await
}

#[test]
fn it_speaks_the_torrent_contract_and_names_the_release_its_recordings_were_taken_from() {
    let said = about();
    assert_eq!(said.speaks, ["download.torrent@1.2"]);
    assert_eq!(said.upstream, UPSTREAM);
    assert_eq!(
        said.releases
            .iter()
            .map(|release| (release.version.as_str(), release.digest.as_str()))
            .collect::<Vec<_>>(),
        [(RELEASE, DIGEST)]
    );
}

#[tokio::test]
async fn it_answers_every_operation_it_says_it_offers_and_no_other() {
    assert_eq!(
        unborne(&in_front_of(&Fake::silent()), &[]).await,
        Vec::<String>::new()
    );
}

#[tokio::test]
async fn it_answers_under_the_plugin_s_key_alone() {
    answers_under_its_key_alone(|| served(&Fake::silent()), &about()).await;
}

#[tokio::test]
async fn an_unreachable_qbittorrent_is_answered_as_the_refusal_the_contract_declares() {
    let (status, body) = answered_by(
        &Fake::silent(),
        "POST",
        "/lemonfiber/download.torrent/v1/transfers",
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let refusal: Option<serde_json::Value> = serde_json::from_slice(&body).ok();
    assert_eq!(
        refusal.and_then(|refusal| refusal.get("type").cloned()),
        Some(serde_json::json!("unavailable"))
    );
}

#[tokio::test]
async fn an_operation_is_answered_from_what_qbittorrent_says() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, "Ok."),
        Answer::reply(200, r#"{"listen_port":51413}"#),
    ]);
    let (status, body) =
        answered_by(&fake, "POST", "/lemonfiber/download.torrent/v1/peer_port").await;
    assert_eq!(
        (status, body.as_slice()),
        (StatusCode::OK, b"51413".as_slice())
    );
}

#[tokio::test]
async fn it_is_ready_while_qbittorrent_answers_its_web_ui() {
    let up = Fake::always(Answer::reply(403, "Forbidden"));
    let (status, body) = answered_by(&up, "GET", &ready_path()).await;
    assert_eq!(
        (status, body.as_slice()),
        (StatusCode::OK, b"true".as_slice())
    );
    assert!(up
        .requests()
        .iter()
        .all(|asked| asked.url == format!("{ADDRESS}/api/v2/app/version")));
    for down in [Fake::silent(), Fake::always(Answer::reply(503, ""))] {
        let (status, body) = answered_by(&down, "GET", &ready_path()).await;
        assert_eq!(
            (status, body.as_slice()),
            (StatusCode::OK, b"false".as_slice())
        );
    }
}
