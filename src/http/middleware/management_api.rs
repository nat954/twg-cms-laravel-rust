//! Lets code that runs inside a request call the management API without
//! leaving the process, as the signed-in user. The assistant's tools and the
//! MCP server work this way, so they can do what the admin screens can and
//! are held to the same validation and capability checks.

use std::convert::Infallible;
use std::task::{self, Poll};

use laravel::axum::body::{Body, to_bytes};
use laravel::axum::extract::{OriginalUri, Request};
use laravel::axum::http::Extensions;
use laravel::axum::response::Response;
use laravel::context::Context;
use laravel::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use laravel::prelude::*;
use laravel_core::context::Internals;
use serde_json::Value;
use tower::util::BoxCloneSyncService;
use tower::{Layer, Service, ServiceExt};

use crate::cms::access::ActingAs;
use crate::models::User;

const PREFIX: &str = "/api/v1/admin";
const LARGEST_RESPONSE: usize = 8 * 1024 * 1024;

/// The headers that decide which site a request is for.
const ROUTING_HEADERS: [&str; 5] = [
    "host",
    "forwarded",
    "x-forwarded-for",
    "x-forwarded-host",
    "x-forwarded-proto",
];

/// A handle on the application's own routes, left in each request's extensions.
#[derive(Clone)]
pub struct ManagementApi {
    application: BoxCloneSyncService<Request, Response, Infallible>,
    extensions: Extensions,
    headers: HeaderMap,
}

impl ManagementApi {
    /// Sends a request to the management API as `user`. `path` starts after
    /// the API's prefix, such as `/entries?post_type=page`.
    pub async fn send(
        &self,
        user: &User,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> laravel::Result<(StatusCode, Value)> {
        let mut headers = self.headers.clone();
        headers.insert(header::ACCEPT, HeaderValue::from_static("application/json"));

        let body = match body {
            Some(body) => {
                let bytes = serde_json::to_vec(body)?;

                headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
                headers.insert(header::CONTENT_LENGTH, HeaderValue::from(bytes.len()));

                Body::from(bytes)
            }
            None => Body::empty(),
        };

        let mut request = Request::new(body);
        *request.method_mut() = method;
        *request.uri_mut() = format!("{PREFIX}{path}")
            .parse()
            .map_err(|_| laravel::abort_with(400, "The path is not a valid address."))?;
        *request.headers_mut() = headers;
        *request.extensions_mut() = self.extensions.clone();
        request.extensions_mut().insert(ActingAs(user.clone()));

        // The inner request gets a context of its own. In the caller's, routing would find the
        // caller's route already recorded and bind the inner route's models from that.
        let context = Context::current().or_abort(500)?.of_application();
        let application = self.application.clone();

        let (status, bytes) = context
            .run_work(async move {
                let response = match application.oneshot(request).await {
                    Ok(response) => response,
                    Err(never) => match never {},
                };

                (
                    response.status(),
                    to_bytes(response.into_body(), LARGEST_RESPONSE).await,
                )
            })
            .await;
        let bytes = bytes.map_err(|_| laravel::abort_with(500, "The response was too large to read."))?;

        let payload = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes)
                .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
        };

        Ok((status, payload))
    }
}

/// Wraps the whole application, handing each request a [`ManagementApi`].
#[derive(Clone)]
pub struct ProvideManagementApi;

impl<S> Layer<S> for ProvideManagementApi {
    type Service = WithManagementApi<S>;

    fn layer(&self, inner: S) -> Self::Service {
        WithManagementApi(inner)
    }
}

#[derive(Clone)]
pub struct WithManagementApi<S>(S);

impl<S> Service<Request> for WithManagementApi<S>
where
    S: Service<Request, Response = Response, Error = Infallible> + Clone + Send + Sync + 'static,
    S::Future: Send + 'static,
{
    type Response = Response;
    type Error = Infallible;
    type Future = S::Future;

    fn poll_ready(&mut self, context: &mut task::Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.0.poll_ready(context)
    }

    fn call(&mut self, mut request: Request) -> Self::Future {
        let mut headers = HeaderMap::new();

        for name in ROUTING_HEADERS {
            if let Some(value) = request.headers().get(name) {
                headers.insert(name, value.clone());
            }
        }

        // What the kernel attached is kept, but not the address this request came in on,
        // which routing would otherwise read in place of the inner request's own.
        let mut extensions = request.extensions().clone();
        extensions.remove::<OriginalUri>();

        let api = ManagementApi {
            application: BoxCloneSyncService::new(self.0.clone()),
            extensions,
            headers,
        };
        request.extensions_mut().insert(api);

        self.0.call(request)
    }
}
