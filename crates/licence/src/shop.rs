//! The payment provider, Dodo Payments. To change provider, change only this file.
//! https://docs.dodopayments.com/features/license-keys
use platform::http::post;
use serde_json::{Value, json};
use shell_core::licence::Reply;
use shell_core::product::Shop;

/// Slow: asks over the internet. The device name is random, so nothing here says whose PC this is.
pub fn activate(shop: &Shop, key: &str, device: &str) -> Reply {
    let Some((status, body)) = ask(shop, "activate", json!({ "license_key": key, "name": device })) else { return Reply::Unreachable };
    let reply = activated(shop, key, status, &body);
    // Someone else's product must not lose one of its activations to us.
    if reply == Reply::Foreign && let Some(id) = body["id"].as_str() { deactivate(shop, key, id); }
    reply
}

pub fn check(shop: &Shop, key: &str, instance: &str) -> Reply {
    match ask(shop, "validate", json!({ "license_key": key, "license_key_instance_id": instance })) { Some((status, body)) => checked(status, &body), None => Reply::Unreachable }
}

pub fn deactivate(shop: &Shop, key: &str, instance: &str) -> Reply {
    match ask(shop, "deactivate", json!({ "license_key": key, "license_key_instance_id": instance })) { Some((status, body)) => deactivated(status, &body), None => Reply::Unreachable }
}

fn ask(shop: &Shop, what: &str, question: Value) -> Option<(u32, Value)> {
    let (status, body) = post(&format!("{}/licenses/{what}", shop.server), &question.to_string()).ok()?;
    Some((status, serde_json::from_str(&body).unwrap_or(Value::Null)))
}

/// A page from a hotel's sign-in or a proxy can have any status. The shop's own errors always carry a code.
fn ours(body: &Value) -> bool { body["code"].is_string() }

fn activated(shop: &Shop, key: &str, status: u32, body: &Value) -> Reply {
    match status {
        // Every seller's keys are known to the same address, so make sure that it is for this product.
        200 | 201 => match body["id"].as_str() {
            Some(id) if body["business_id"] == shop.business.as_str() && body["product"]["product_id"] == shop.product.as_str() => Reply::Activated { key: key.into(), instance: id.into() },
            Some(_) => Reply::Foreign,
            None => Reply::Unreachable,
        },
        403 if ours(body) => Reply::Refused,
        404 if ours(body) => Reply::Unknown,
        // Also used for a question it can't read, which a key in the right form never is.
        422 if ours(body) => if body["code"] == "INVALID_REQUEST_BODY" { Reply::Unknown } else { Reply::InUse },
        _ => Reply::Unreachable,
    }
}
fn checked(status: u32, body: &Value) -> Reply {
    match (status, body["valid"].as_bool()) { (200, Some(true)) => Reply::Valid, (200, Some(false)) => Reply::Refused, _ => Reply::Unreachable }
}
fn deactivated(status: u32, body: &Value) -> Reply {
    match status { 200 | 204 if !body.is_string() => Reply::Deactivated, 403 | 404 if ours(body) => Reply::Unknown, _ => Reply::Unreachable }
}
