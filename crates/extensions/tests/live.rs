//! Asks the real services of the marketplace, which needs the internet: cargo test -p fuku-extensions -- --ignored

use std::sync::Arc;

use fuku_extensions::{Access, Service, ServiceError, SignIn, Vault};

struct Nowhere;

impl Vault for Nowhere {
    fn load(&self) -> Result<Option<String>, String> {
        Ok(None)
    }
    fn save(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn clear(&self) -> Result<(), String> {
        Ok(())
    }
}

/// The addresses in the catalogue, which say themselves whether they need an account.
fn listed(sign_in: bool) -> Vec<String> {
    let text = include_str!("../../../marketplace/catalogue.json");
    let catalogue: serde_json::Value = serde_json::from_str(text).unwrap();
    let services = catalogue["services"].as_array().unwrap();
    services
        .iter()
        // Those that want a client have their own test.
        .filter(|one| one["client"].is_null())
        .filter(|one| one["sign_in"].as_bool().unwrap_or_default() == sign_in)
        .map(|one| one["url"].as_str().unwrap().into())
        .collect()
}

#[tokio::test]
#[ignore = "needs the internet"]
async fn open_services_can_do_something() {
    for url in listed(false) {
        let service = Service::connect(&url, Access::Open).await;
        let service = service.unwrap_or_else(|error| panic!("{url}: {error}"));
        assert!(!service.abilities().is_empty(), "{url}");
        for one in service.abilities() {
            println!("{url} {}: {} ({})", one.name, one.title, one.reads);
        }
    }
}

#[tokio::test]
#[ignore = "needs the internet"]
async fn services_with_accounts_have_a_page_to_sign_in() {
    for url in listed(true) {
        let refused = Service::connect(&url, Access::Open).await.err();
        assert_eq!(refused, Some(ServiceError::NotSignedIn), "{url}");
        let page = SignIn::start(&url, Arc::new(Nowhere), None, &[]).await;
        assert!(page.is_ok(), "{url}: {:?}", page.err());
    }
}
