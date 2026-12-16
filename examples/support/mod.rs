/*
 * chrono-push
 * mod.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd. All Rights Reserved.
 */

//! Sends a built [`chrono_push::Request`] with reqwest and returns the answer. A product does the same with its own client and egress rules.

use chrono_push::{Request, Response};

pub fn now_unix() -> i64 {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("the clock is after 1970");
    i64::try_from(elapsed.as_secs()).expect("the time fits in i64")
}

pub async fn send(request: Request) -> Result<Response, reqwest::Error> {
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
