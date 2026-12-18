/*
 * chrono-push
 * request.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/18.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The `POST /v1/projects/<id>/messages:send` request.

use serde_json::json;

use super::key::is_project_id;
use super::message::Message;
use super::token::AccessToken;
use crate::error::Error;
use crate::request::{Method, Request, is_header_safe};

const MAX_REGISTRATION_TOKEN_LEN: usize = 4_096;

/// Builds the request for one device.
///
/// * `project_id` is [`crate::fcm::ServiceAccountKey::project_id`].
/// * `access_token` comes from [`crate::fcm::parse_token_response`] or [`crate::fcm::TokenCache`].
/// * `registration_token` is the FCM registration token the app gave the server.
///
/// # Errors
///
/// [`Error::InvalidInput`] when the project id, the registration token or the access token is not usable in the request, the
/// message has neither data nor a notification, a data key is reserved, a notification is empty, the time to live is over four weeks or the
/// collapse key is empty; [`Error::PayloadTooLarge`] when data and notification are over 4096 bytes.
pub fn build_request(
    project_id: &str,
    access_token: &AccessToken,
    registration_token: &str,
    message: &Message,
) -> Result<Request, Error> {
    if !is_project_id(project_id) {
        return Err(Error::InvalidInput("project id is letters, digits and hyphens"));
    }
    if registration_token.is_empty()
        || registration_token.len() > MAX_REGISTRATION_TOKEN_LEN
        || !registration_token.bytes().all(|byte| byte.is_ascii_graphic())
    {
        return Err(Error::InvalidInput(
            "registration token is empty or not printable ASCII",
        ));
    }
    let bearer = access_token.as_str();
    if !is_header_safe(bearer) || bearer.contains(' ') {
        return Err(Error::InvalidInput("access token is not usable in a header"));
    }
    let mut object = message.to_json()?;
    object.insert("token".to_string(), json!(registration_token));
    let body = serde_json::to_vec(&json!({ "message": object }))
        .map_err(|_| Error::InvalidInput("message cannot be written as JSON"))?;
    Ok(Request {
        method: Method::Post,
        url: format!("https://fcm.googleapis.com/v1/projects/{project_id}/messages:send"),
        headers: vec![
            ("authorization".to_string(), format!("Bearer {bearer}")),
            ("content-type".to_string(), "application/json".to_string()),
        ],
        body,
    })
}

#[cfg(test)]
mod tests;
