/*
 * chrono-push
 * mod.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! Sends a built [`chrono_push::Request`] with reqwest and returns the answer. A product does the same with its own client and egress rules.

use chrono_push::{Request, Response, UnixTime};

pub(crate) fn now() -> Result<UnixTime, Box<dyn std::error::Error>> {
    let elapsed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
    Ok(UnixTime::new(i64::try_from(elapsed.as_secs())?))
}

pub(crate) async fn send(request: Request) -> Result<Response, reqwest::Error> {
    let mut builder = reqwest::Client::new().post(&request.url).body(request.body);
    for (name, value) in &request.headers {
        builder = builder.header(name, value);
    }
    let response = builder.send().await?;
    let status = response.status().as_u16();
    let headers = response
        .headers()
        .iter()
        .filter_map(|(name, value)| Some((name.to_string(), value.to_str().ok()?.to_string())))
        .collect();
    let body = response.bytes().await?.to_vec();
    Ok(Response::new(status, headers, body))
}

/// The status and the start of the body, so a try shows what the service said. Error bodies carry a reason, not the token.
#[allow(dead_code, reason = "live_probe prints its own table")]
pub(crate) fn summary(response: &Response) -> String {
    let body = String::from_utf8_lossy(&response.body);
    let body: String = body.chars().take(200).collect();
    format!("status {} {}", response.status, body.trim())
}
