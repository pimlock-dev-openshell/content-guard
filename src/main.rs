// SPDX-FileCopyrightText: Copyright (c) 2025-2026 NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! OpenShell supervisor middleware that redacts or denies configured terms.
//!
//! The content guard redacts or denies configured terms in HTTP request and
//! response bodies through HTTP hooks (`HttpHooks.EvaluateHttpRequestHook`
//! and `HttpHooks.EvaluateHttpResponseHook`), and in WebSocket text messages. Its
//! manifest requires the `openshell.supervisor-middleware.http-hooks`
//! capability, which gateways and supervisors that predate HTTP hooks
//! do not support, so they refuse it at Describe.

mod guard;
mod handshake;
mod http;
mod proto;
mod streams;
mod websocket;

use std::net::SocketAddr;

use clap::Parser;
use tonic::transport::Server;
use tonic::{Request, Response, Status};

use crate::guard::{GuardConfig, MAX_PAYLOAD_BYTES};
use crate::proto::http_hooks_server::{HttpHooks, HttpHooksServer};
use crate::proto::supervisor_middleware_server::{
    SupervisorMiddleware, SupervisorMiddlewareServer,
};
use crate::proto::{
    HttpRequestEvaluation, HttpRequestHookEvent, HttpRequestResult, HttpResponseHookEvent,
    MiddlewareBinding, MiddlewareDescribeRequest, MiddlewareManifest,
    SupervisorMiddlewareOperation, SupervisorMiddlewarePhase, ValidateConfigRequest,
    ValidateConfigResponse, WebSocketSessionEvent,
};
use crate::streams::{
    HttpRequestHookResultStream, HttpResponseHookResultStream, WebSocketResponseStream,
};

const MANIFEST_NAME: &str = "openshell/content-guard";
/// Version reported in the manifest. Release builds set it from the tag.
const VERSION: &str = match option_env!("CONTENT_GUARD_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};
/// gRPC message limit for a 4 MiB payload plus the rest of its event or
/// result. A `whole_body` event or `replacement` at the 4 MiB platform
/// limit exceeds tonic's 4 MiB default once encoded.
const MAX_GRPC_MESSAGE_BYTES: usize = 4 * 1024 * 1024 + 512 * 1024;

#[derive(Debug, Parser)]
#[command(about = "Run the example OpenShell supervisor middleware service")]
struct Cli {
    /// Address on which to serve plaintext gRPC.
    #[arg(long, default_value = "127.0.0.1:50051")]
    bind: SocketAddr,
}

#[derive(Debug, Default)]
struct ContentGuard;

fn http_binding(
    operation: SupervisorMiddlewareOperation,
    phase: SupervisorMiddlewarePhase,
) -> MiddlewareBinding {
    MiddlewareBinding {
        operation: operation as i32,
        phase: phase as i32,
        max_payload_bytes: MAX_PAYLOAD_BYTES,
        ..Default::default()
    }
}

#[tonic::async_trait]
impl SupervisorMiddleware for ContentGuard {
    type EvaluateWebSocketSessionStream = WebSocketResponseStream;

    async fn describe(
        &self,
        request: Request<MiddlewareDescribeRequest>,
    ) -> Result<Response<MiddlewareManifest>, Status> {
        let extension = handshake::http_hooks_metadata(MANIFEST_NAME, VERSION);
        handshake::validate_gateway(&extension, request.into_inner().gateway.as_ref())
            .map_err(Status::failed_precondition)?;
        let manifest = MiddlewareManifest {
            name: MANIFEST_NAME.into(),
            service_version: VERSION.into(),
            bindings: vec![
                http_binding(
                    SupervisorMiddlewareOperation::HttpRequest,
                    SupervisorMiddlewarePhase::PreCredentials,
                ),
                http_binding(
                    SupervisorMiddlewareOperation::HttpResponse,
                    SupervisorMiddlewarePhase::PreReturn,
                ),
                MiddlewareBinding {
                    operation: SupervisorMiddlewareOperation::WebsocketMessage as i32,
                    phase: websocket::PHASE as i32,
                    max_payload_bytes: MAX_PAYLOAD_BYTES,
                    ..Default::default()
                },
            ],
            expected_audience: String::new(),
            extension: Some(extension),
        };
        Ok(Response::new(manifest))
    }

    async fn validate_config(
        &self,
        request: Request<ValidateConfigRequest>,
    ) -> Result<Response<ValidateConfigResponse>, Status> {
        let request = request.into_inner();
        Ok(Response::new(
            match GuardConfig::parse(request.config.as_ref()) {
                Ok(_) => ValidateConfigResponse {
                    valid: true,
                    reason: String::new(),
                },
                Err(reason) => ValidateConfigResponse {
                    valid: false,
                    reason,
                },
            },
        ))
    }

    async fn evaluate_http_request(
        &self,
        _request: Request<HttpRequestEvaluation>,
    ) -> Result<Response<HttpRequestResult>, Status> {
        // Legacy HTTP hooks. This service implements HTTP hooks only.
        Err(Status::unimplemented(
            "content guard implements HTTP hooks only",
        ))
    }

    async fn evaluate_web_socket_session(
        &self,
        request: Request<tonic::Streaming<WebSocketSessionEvent>>,
    ) -> Result<Response<Self::EvaluateWebSocketSessionStream>, Status> {
        Ok(Response::new(websocket::websocket_stream(
            request.into_inner(),
        )))
    }
}

#[tonic::async_trait]
impl HttpHooks for ContentGuard {
    type EvaluateHttpRequestHookStream = HttpRequestHookResultStream;
    type EvaluateHttpResponseHookStream = HttpResponseHookResultStream;

    async fn evaluate_http_request_hook(
        &self,
        request: Request<tonic::Streaming<HttpRequestHookEvent>>,
    ) -> Result<Response<Self::EvaluateHttpRequestHookStream>, Status> {
        Ok(Response::new(http::request_stream(request.into_inner())))
    }

    async fn evaluate_http_response_hook(
        &self,
        request: Request<tonic::Streaming<HttpResponseHookEvent>>,
    ) -> Result<Response<Self::EvaluateHttpResponseHookStream>, Status> {
        Ok(Response::new(http::response_stream(request.into_inner())))
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    println!("serving {MANIFEST_NAME} on http://{}", cli.bind);
    Server::builder()
        .add_service(
            SupervisorMiddlewareServer::new(ContentGuard)
                .max_decoding_message_size(MAX_GRPC_MESSAGE_BYTES)
                .max_encoding_message_size(MAX_GRPC_MESSAGE_BYTES),
        )
        .add_service(
            HttpHooksServer::new(ContentGuard)
                .max_decoding_message_size(MAX_GRPC_MESSAGE_BYTES)
                .max_encoding_message_size(MAX_GRPC_MESSAGE_BYTES),
        )
        .serve(cli.bind)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handshake::MIDDLEWARE_HTTP_HOOKS;

    #[tokio::test]
    async fn manifest_advertises_http_hook_and_websocket_bindings() {
        let manifest = SupervisorMiddleware::describe(
            &ContentGuard,
            Request::new(MiddlewareDescribeRequest {
                gateway: Some(handshake::test_support::gateway()),
            }),
        )
        .await
        .expect("describe")
        .into_inner();

        let operations: Vec<_> = manifest
            .bindings
            .iter()
            .map(|binding| binding.operation)
            .collect();
        assert_eq!(
            operations,
            [
                SupervisorMiddlewareOperation::HttpRequest as i32,
                SupervisorMiddlewareOperation::HttpResponse as i32,
                SupervisorMiddlewareOperation::WebsocketMessage as i32,
            ]
        );
        let extension = manifest.extension.expect("extension metadata");
        assert!(
            extension
                .required_capabilities
                .iter()
                .any(|capability| capability == MIDDLEWARE_HTTP_HOOKS)
        );
    }

    #[tokio::test]
    async fn describe_rejects_missing_gateway_metadata() {
        let error = SupervisorMiddleware::describe(
            &ContentGuard,
            Request::new(MiddlewareDescribeRequest::default()),
        )
        .await
        .unwrap_err();
        assert!(
            error
                .message()
                .contains("gateway did not provide protocol metadata")
        );
    }
}
