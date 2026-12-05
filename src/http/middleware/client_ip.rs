//! The client IP for `clientIpAddress`, the port of PHP `request()->ip()`. See ADR 0014.

use laravel::context::{self, Context};
use laravel::http::{Middleware, Next, Request, Response};

const KEY: &str = "wayforpay.client_ip";

/// Stores the request's IP in the request context, hidden from log lines because it is personal data.
pub struct CaptureClientIp;

impl Middleware for CaptureClientIp {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        context::add_hidden(KEY, request.ip().to_string());

        Ok(next.run(request).await)
    }
}

/// The IP of the current request, or `None` in a command, job, workflow or task without one.
pub fn current_client_ip() -> Option<String> {
    Context::current()?;
    context::get_hidden(KEY)
}
