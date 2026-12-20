//! HTTP adapters for the same atomic parking operations exposed by troll-core.
use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{State, rejection::JsonRejection},
    http::StatusCode,
    middleware,
    response::Response,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use troll_core::{
    ParkingAction, ParkingEntry, ParkingPreview, ParkingScope, ParkingTarget, Protocol,
    SavedComponent, SystemClock,
};

use super::api::{ApiError, blocking, json_body, reply, require_json};
use crate::{commands::Context, error::CliError, json_object::JsonObject, output::SCHEMA};

pub(super) fn routes() -> Router<Arc<Context>> {
    Router::new()
        .route("/api/v1/parking", get(saved))
        .route(
            "/api/v1/parking/preview",
            post(preview).route_layer(middleware::from_fn(require_json)),
        )
        .route(
            "/api/v1/parking/park",
            post(park).route_layer(middleware::from_fn(require_json)),
        )
        .route(
            "/api/v1/parking/reactivate",
            post(reactivate).route_layer(middleware::from_fn(require_json)),
        )
        .route(
            "/api/v1/parking/release",
            post(release).route_layer(middleware::from_fn(require_json)),
        )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    app: String,
    #[serde(default)]
    scope: ParkingScope,
    port: Option<u16>,
    #[serde(default)]
    protocol: Protocol,
    id: Option<String>,
    #[serde(default)]
    action: ParkingAction,
    expected_tag: Option<String>,
    entries: Option<Vec<ParkingEntry>>,
    #[serde(default)]
    confirm_replacements: bool,
    confirm: Option<String>,
}
impl Body {
    fn target(&self) -> ParkingTarget {
        ParkingTarget {
            app: self.app.clone(),
            scope: self.scope,
            port: self.port,
            protocol: self.protocol,
            id: self.id.clone(),
        }
    }
    fn expected(&self) -> Result<&str, ApiError> {
        self.expected_tag
            .as_deref()
            .filter(|v| !v.is_empty())
            .ok_or_else(|| ApiError::bad_request("expected_tag from the preview is required"))
    }
}
#[derive(Serialize)]
struct PreviewOutput {
    schema: u32,
    #[serde(flatten)]
    preview: ParkingPreview,
}
#[derive(Serialize)]
struct SavedRow<'a> {
    #[serde(flatten)]
    saved: &'a SavedComponent,
    project: &'a str,
    port: u16,
    protocol: Protocol,
    component: Option<&'a str>,
    kind: &'static str,
}
impl<'a> From<&'a SavedComponent> for SavedRow<'a> {
    fn from(saved: &'a SavedComponent) -> Self {
        Self {
            saved,
            project: saved.project(),
            port: saved.port(),
            protocol: saved.protocol(),
            component: saved.component(),
            kind: saved.kind(),
        }
    }
}
#[derive(Serialize)]
struct SavedOutput<'a> {
    schema: u32,
    saved: Vec<SavedRow<'a>>,
}

async fn saved(State(context): State<Arc<Context>>) -> Result<Response, ApiError> {
    let entries = blocking(context, |context| Ok(context.store.load()?.saved)).await?;
    reply(
        StatusCode::OK,
        SavedOutput {
            schema: SCHEMA,
            saved: entries.iter().map(SavedRow::from).collect(),
        },
    )
}
async fn preview(
    State(context): State<Arc<Context>>,
    body: Result<Json<JsonObject<Body>>, JsonRejection>,
) -> Result<Response, ApiError> {
    let body = json_body(body)?;
    let preview = blocking(context, move |context| {
        if body.action == ParkingAction::Reactivate {
            context.require_ephemeral_range()?;
        }
        Ok(troll_core::parking_preview(
            &context.store,
            &context.config.policy,
            &context.config.pools,
            &|protocol| context.probe()?.listening_ports_proto(protocol),
            &body.target(),
            body.action,
        )?)
    })
    .await?;
    reply(
        StatusCode::OK,
        PreviewOutput {
            schema: SCHEMA,
            preview,
        },
    )
}
async fn park(
    State(context): State<Arc<Context>>,
    body: Result<Json<JsonObject<Body>>, JsonRejection>,
) -> Result<Response, ApiError> {
    let body = json_body(body)?;
    body.expected()?;
    let entries = blocking(context, move |context| {
        context.ensure_registry_home()?;
        Ok(troll_core::park_components(
            &context.store,
            &context.config.pools,
            &body.target(),
            body.expected_tag.as_deref().unwrap_or_default(),
        )?)
    })
    .await?;
    reply(
        StatusCode::OK,
        SavedOutput {
            schema: SCHEMA,
            saved: entries.iter().map(SavedRow::from).collect(),
        },
    )
}
async fn reactivate(
    State(context): State<Arc<Context>>,
    body: Result<Json<JsonObject<Body>>, JsonRejection>,
) -> Result<Response, ApiError> {
    let body = json_body(body)?;
    body.expected()?;
    if body.entries.is_none() {
        return Err(ApiError::bad_request(
            "entries from the accepted preview are required",
        ));
    }
    let preview = blocking(context, move |context| {
        context.require_ephemeral_range()?;
        context.ensure_registry_home()?;
        let probe = context.probe()?;
        Ok(troll_core::reactivate_components(
            &context.store,
            &context.config.policy,
            &context.config.pools,
            &|protocol| probe.listening_ports_proto(protocol),
            &SystemClock,
            &body.target(),
            body.expected_tag.as_deref().unwrap_or_default(),
            body.entries.as_deref().unwrap_or_default(),
            body.confirm_replacements,
        )?)
    })
    .await?;
    reply(
        StatusCode::OK,
        PreviewOutput {
            schema: SCHEMA,
            preview,
        },
    )
}
async fn release(
    State(context): State<Arc<Context>>,
    body: Result<Json<JsonObject<Body>>, JsonRejection>,
) -> Result<Response, ApiError> {
    let body = json_body(body)?;
    body.expected()?;
    if body.confirm.is_none() {
        return Err(ApiError::bad_request(
            "confirm must contain the exact app name",
        ));
    }
    let entries = blocking(context, move |context| {
        context.ensure_registry_home()?;
        troll_core::release_components(
            &context.store,
            &SystemClock,
            &body.target(),
            body.expected_tag.as_deref().unwrap_or_default(),
            body.confirm.as_deref().unwrap_or_default(),
        )
        .map_err(CliError::from)
    })
    .await?;
    #[derive(Serialize)]
    struct Output<'a> {
        schema: u32,
        released: Vec<SavedRow<'a>>,
    }
    reply(
        StatusCode::OK,
        Output {
            schema: SCHEMA,
            released: entries.iter().map(SavedRow::from).collect(),
        },
    )
}
