// SPDX-FileCopyrightText: Copyright (c) 2025-2026 NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Result stream types for the streaming middleware RPCs.

use std::pin::Pin;

use tokio_stream::Stream;
use tonic::Status;

use crate::proto::{HttpRequestHookResult, HttpResponseHookResult, WebSocketSessionEventResult};

/// Result stream for one `HttpHooks.EvaluateHttpRequestHook` exchange.
pub(crate) type HttpRequestHookResultStream =
    Pin<Box<dyn Stream<Item = Result<HttpRequestHookResult, Status>> + Send + 'static>>;

/// Result stream for one `HttpHooks.EvaluateHttpResponseHook` exchange.
pub(crate) type HttpResponseHookResultStream =
    Pin<Box<dyn Stream<Item = Result<HttpResponseHookResult, Status>> + Send + 'static>>;

/// Result stream for one `EvaluateWebSocketSession` exchange.
pub(crate) type WebSocketResponseStream =
    Pin<Box<dyn Stream<Item = Result<WebSocketSessionEventResult, Status>> + Send + 'static>>;
