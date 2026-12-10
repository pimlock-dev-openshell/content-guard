// SPDX-FileCopyrightText: Copyright (c) 2026 NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! The `Describe` handshake: the metadata this service advertises and its
//! check of the gateway's metadata. It follows the negotiation rules in
//! OpenShell's `extension.proto`: protocol majors must match, and each peer
//! must support every capability the other requires.
//!
//! This is a candidate for a shared extension SDK helper.

use crate::proto::extension::{PeerMetadata, ProtocolVersion};

/// Extension protocol version this service implements.
pub(crate) const PROTOCOL_MAJOR: u32 = 1;
pub(crate) const PROTOCOL_MINOR: u32 = 0;

/// Base capability every supervisor middleware service supports.
pub(crate) const MIDDLEWARE_CONTRACT: &str = "openshell.supervisor-middleware.contract";
/// HTTP hooks (`HttpHooks.EvaluateHttpRequestHook` and
/// `HttpHooks.EvaluateHttpResponseHook`).
pub(crate) const MIDDLEWARE_HTTP_HOOKS: &str = "openshell.supervisor-middleware.http-hooks";

/// Metadata for a middleware service that implements and requires HTTP hooks,
/// so peers without HTTP hooks reject it at `Describe`.
pub(crate) fn http_hooks_metadata(name: &str, version: &str) -> PeerMetadata {
    PeerMetadata {
        protocol_version: Some(ProtocolVersion {
            major: PROTOCOL_MAJOR,
            minor: PROTOCOL_MINOR,
        }),
        implementation_name: name.to_string(),
        implementation_version: version.to_string(),
        supported_capabilities: vec![
            MIDDLEWARE_CONTRACT.to_string(),
            MIDDLEWARE_HTTP_HOOKS.to_string(),
        ],
        required_capabilities: vec![
            MIDDLEWARE_CONTRACT.to_string(),
            MIDDLEWARE_HTTP_HOOKS.to_string(),
        ],
    }
}

/// Check the gateway's metadata against this service's metadata.
pub(crate) fn validate_gateway(
    service: &PeerMetadata,
    gateway: Option<&PeerMetadata>,
) -> Result<(), String> {
    let gateway = gateway.ok_or(
        "gateway did not provide protocol metadata; upgrade the gateway to a version that supports extension negotiation",
    )?;
    let gateway_version = gateway
        .protocol_version
        .ok_or("gateway did not provide a protocol version")?;
    if gateway_version.major != PROTOCOL_MAJOR {
        return Err(format!(
            "gateway uses protocol {}.{}; this service supports {PROTOCOL_MAJOR}.{PROTOCOL_MINOR}",
            gateway_version.major, gateway_version.minor
        ));
    }
    let missing_here = missing(
        &gateway.required_capabilities,
        &service.supported_capabilities,
    );
    if !missing_here.is_empty() {
        return Err(format!(
            "gateway requires capabilities this service does not support: {}",
            missing_here.join(", ")
        ));
    }
    let missing_there = missing(
        &service.required_capabilities,
        &gateway.supported_capabilities,
    );
    if !missing_there.is_empty() {
        return Err(format!(
            "gateway is missing capabilities this service requires: {}",
            missing_there.join(", ")
        ));
    }
    Ok(())
}

fn missing<'a>(required: &'a [String], supported: &[String]) -> Vec<&'a str> {
    required
        .iter()
        .filter(|capability| !supported.contains(capability))
        .map(String::as_str)
        .collect()
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::{MIDDLEWARE_CONTRACT, MIDDLEWARE_HTTP_HOOKS, PROTOCOL_MAJOR, PROTOCOL_MINOR};
    use crate::proto::extension::{PeerMetadata, ProtocolVersion};

    /// Metadata a gateway with HTTP hooks sends.
    pub(crate) fn gateway() -> PeerMetadata {
        PeerMetadata {
            protocol_version: Some(ProtocolVersion {
                major: PROTOCOL_MAJOR,
                minor: PROTOCOL_MINOR,
            }),
            implementation_name: "openshell/gateway".to_string(),
            implementation_version: "test".to_string(),
            supported_capabilities: vec![
                MIDDLEWARE_CONTRACT.to_string(),
                MIDDLEWARE_HTTP_HOOKS.to_string(),
            ],
            required_capabilities: vec![MIDDLEWARE_CONTRACT.to_string()],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service() -> PeerMetadata {
        http_hooks_metadata("test", "0.0.0")
    }

    #[test]
    fn accepts_a_gateway_with_http_hooks() {
        assert_eq!(
            validate_gateway(&service(), Some(&test_support::gateway())),
            Ok(())
        );
    }

    #[test]
    fn rejects_a_gateway_without_http_hooks() {
        let mut gateway = test_support::gateway();
        gateway
            .supported_capabilities
            .retain(|capability| capability != MIDDLEWARE_HTTP_HOOKS);
        let error = validate_gateway(&service(), Some(&gateway)).unwrap_err();
        assert!(error.contains(MIDDLEWARE_HTTP_HOOKS), "{error}");
    }

    #[test]
    fn rejects_another_protocol_major() {
        let mut gateway = test_support::gateway();
        gateway.protocol_version = Some(ProtocolVersion { major: 2, minor: 0 });
        let error = validate_gateway(&service(), Some(&gateway)).unwrap_err();
        assert!(error.contains("protocol 2.0"), "{error}");
    }

    #[test]
    fn rejects_a_gateway_requirement_this_service_lacks() {
        let mut gateway = test_support::gateway();
        gateway
            .required_capabilities
            .push("openshell.supervisor-middleware.future".to_string());
        let error = validate_gateway(&service(), Some(&gateway)).unwrap_err();
        assert!(error.contains("future"), "{error}");
    }
}
