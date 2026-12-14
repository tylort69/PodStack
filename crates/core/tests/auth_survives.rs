//! Logins have to survive quitting and updates: a damaged `auth.json` falls back to its backup, and once quitting
//! has begun no refresh starts that could be cut off halfway. One test, as it points the data folder at a temporary
//! one for the whole process.

use chrono::{Duration, Utc};
use podstack_core::auth::{AuthStore, AuthorizedCharacter};
use podstack_core::esi::EsiError;

fn character(id: i64, expires_in: Duration) -> AuthorizedCharacter {
    AuthorizedCharacter {
        id,
        name: format!("Pilot {id}"),
        access_token: "access".into(),
        access_token_expiry: Utc::now() + expires_in,
        refresh_token: format!("refresh-{id}"),
        owner_hash: String::new(),
        scopes: vec![],
        client_id: "client".into(),
        last_refresh: None,
        added: Utc::now(),
    }
}

#[test]
fn logins_survive() {
    let dir = std::env::temp_dir().join(format!("podstack-auth-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // SAFETY: set before anything else in this test process reads the environment
    unsafe { std::env::set_var("PODSTACK_DATA_DIR", &dir) };

    let store = AuthStore::load();
    store.upsert(character(1, Duration::hours(1)));
    store.upsert(character(2, Duration::seconds(-10)));
    drop(store);

    // a damaged auth.json: the logins come back from the backup
    std::fs::write(dir.join("auth.json"), b"{\"characters\": {\"1\": ").unwrap();
    let store = AuthStore::load();
    assert_eq!(store.ids(), vec![1, 2]);
    assert_eq!(store.get(2).unwrap().refresh_token, "refresh-2");

    // once quitting has begun, an expired token isn't refreshed (which could be cut off) and isn't marked dead
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    rt.block_on(async {
        store.finish_refreshes(std::time::Duration::from_secs(1)).await;
        let http = reqwest::Client::new();
        match store.auth(&http, 2, 60).await {
            Err(EsiError::Token { permanent: false, .. }) => {}
            other => panic!("expected a temporary token error, got {:?}", other.map(|a| a.character_id)),
        }
        // a token that's still valid is handed out as before
        assert_eq!(store.auth(&http, 1, 60).await.unwrap().character_id, 1);
    });
    assert!(!store.get(2).unwrap().needs_reauth());
    let _ = std::fs::remove_dir_all(&dir);
}
