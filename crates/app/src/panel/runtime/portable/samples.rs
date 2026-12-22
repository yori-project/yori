//! Portable releases signed by throwaway publishers.
use super::super::signed::{Envelope, RELEASE};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Value, json};

pub(in super::super) fn release(version: &str) -> Value {
    json!({"id":"garden","name":"Garden","repository":"https://github.com/example/garden",
        "version":version,"target":"wasm32-wasip1","api":4,"asset":"panel-v4.wasm",
        "source":"b".repeat(40),"scopes":["storage"],"digest":"a".repeat(64)})
}

pub(in super::super) fn seal(manifest: &Value, publisher: u8) -> Vec<u8> {
    let key = Ed25519KeyPair::from_seed_unchecked(&[publisher; 32]).unwrap();
    let payload = manifest.to_string();
    let signature = key.sign(format!("{RELEASE}{payload}").as_bytes()).as_ref().to_vec();
    serde_json::to_vec(&Envelope { key: key.public_key().as_ref().try_into().unwrap(), signature, payload }).unwrap()
}
