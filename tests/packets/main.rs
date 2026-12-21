#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable,
        reason = "tests and their fixture helpers use these to fail on unexpected values"
    )
)]

mod api;
mod blackbox;
mod cli;
mod dispatch;
mod framing;
mod layouts;
mod modes;
mod osd;
mod rx;
mod serial;
mod support;
mod telemetry;
