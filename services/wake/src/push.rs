//! Sending one wake to a push address, whatever its platform. Nothing here logs: a push is on a ring's path.

use homefellow_wake_client::PushAddress;
use worker::Env;

use crate::apns::{self, Outcome};
use crate::config::Config;

/// Sends one empty background push to `push`.
pub async fn deliver(env: &Env, config: &Config, push: &PushAddress) -> Outcome {
    match push {
        PushAddress::Apns {
            token,
            environment,
            topic,
        } => apns::send(env, config, token, *environment, topic).await,
        PushAddress::Fcm { token } => fcm::send(token),
    }
}

/// Firebase Cloud Messaging, for Android. NOT BUILT YET: the relay refuses FCM registrations
/// (`Refusal::PlatformNotServed`), so nothing reaches here. Everything around it (the shapes, storage, rings,
/// the rate limit, removal) is the same as for APNs and is tested with APNs. To build it: a service account's
/// key as a secret, an OAuth token from it (RS256, cached like APNs' token), and a `POST` to
/// `https://fcm.googleapis.com/v1/projects/<project>/messages:send` with
/// `{"message": {"token": ..., "android": {"priority": "normal", "collapse_key": "wake"}, "data": {}}}`;
/// an answer of 404 `UNREGISTERED` (or 400 `INVALID_ARGUMENT` on the token) means the registration is dead.
mod fcm {
    use super::Outcome;

    pub fn send(_token: &str) -> Outcome {
        Outcome::NotServed
    }
}
