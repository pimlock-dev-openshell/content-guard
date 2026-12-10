// SPDX-FileCopyrightText: Copyright (c) 2026 NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Generated OpenShell protocol types, with the middleware package flattened.

#[allow(clippy::all, clippy::pedantic, unused_qualifications)]
pub mod openshell {
    pub mod extension {
        pub mod v1 {
            tonic::include_proto!("openshell.extension.v1");
        }
    }
    pub mod middleware {
        pub mod v1 {
            tonic::include_proto!("openshell.middleware.v1");
        }
    }
}

pub use openshell::extension::v1 as extension;
pub use openshell::middleware::v1::*;
