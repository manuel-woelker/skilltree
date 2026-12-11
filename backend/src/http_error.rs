use std::{
    borrow::Cow,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    Json,
    extract::{MatchedPath, Request},
    http::{HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde::Serialize;

use crate::report::Report;

pub struct ApiError {
    status: StatusCode,
    message: Cow<'static, str>,
    report: Option<Report>,
}

impl ApiError {
    pub fn not_found() -> Self {
        Self::client(StatusCode::NOT_FOUND, "This skill tree doesn’t exist.")
    }

    pub fn client(status: StatusCode, message: &'static str) -> Self {
        Self {
            status,
            message: message.into(),
            report: None,
        }
    }

    pub fn internal(report: Report) -> Self {
        Self::internal_with_message(report, "We couldn’t load the skill tree. Please try again.")
    }

    pub fn internal_with_message(report: Report, message: impl Into<Cow<'static, str>>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: message.into(),
            report: Some(report),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut response = self.status.into_response();
        response.extensions_mut().insert(Arc::new(self));
        response
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ErrorBody<'a> {
    error: &'a str,
    request_id: &'a str,
}

fn request_id() -> String {
    static PREFIX: OnceLock<String> = OnceLock::new();
    static NEXT: AtomicU64 = AtomicU64::new(1);

    let prefix = PREFIX.get_or_init(|| {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        format!("{:x}-{:x}", std::process::id(), timestamp.as_nanos())
    });
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{sequence:x}")
}

fn framework_message(status: StatusCode) -> &'static str {
    match status {
        StatusCode::NOT_FOUND => "This API endpoint doesn’t exist.",
        StatusCode::METHOD_NOT_ALLOWED => "This HTTP method is not supported here.",
        StatusCode::BAD_REQUEST => "The request was invalid. Check the URL and try again.",
        _ => "The request could not be processed.",
    }
}

pub async fn error_boundary(request: Request, next: Next) -> Response {
    let id = request_id();
    let method = request.method().clone();
    let route = request.extensions().get::<MatchedPath>().cloned();
    let mut response = next.run(request).await;
    response.headers_mut().insert(
        "x-request-id",
        HeaderValue::from_str(&id).expect("generated request IDs are valid header values"),
    );

    let status = response.status();
    if !status.is_client_error() && !status.is_server_error() {
        return response;
    }

    let error = response.extensions_mut().remove::<Arc<ApiError>>();
    let route = route.as_ref().map_or("<unmatched>", MatchedPath::as_str);
    let level = if status.is_server_error() {
        "ERROR"
    } else {
        "WARN"
    };
    let summary = format!(
        "{level} request_id={id} method={method} route={route} status={}",
        status.as_u16()
    );
    if let Some(report) = error.as_ref().and_then(|error| error.report.as_ref()) {
        eprintln!("{summary}\n{}", report.diagnostic());
    } else {
        eprintln!("{summary}");
    }

    let message = error
        .as_ref()
        .map_or_else(|| framework_message(status), |error| error.message.as_ref());
    let json = Json(ErrorBody {
        error: message,
        request_id: &id,
    })
    .into_response();
    let (mut parts, _) = response.into_parts();
    parts.headers.remove(header::CONTENT_LENGTH);
    parts.headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    Response::from_parts(parts, json.into_body())
}
