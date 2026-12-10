# SPDX-FileCopyrightText: Copyright (c) 2026 NVIDIA CORPORATION & AFFILIATES. All rights reserved.
# SPDX-License-Identifier: Apache-2.0

FROM docker.io/library/rust:1.95-slim-bookworm AS build
WORKDIR /src
COPY . .
ARG VERSION=0.0.0-dev
ENV CONTENT_GUARD_VERSION=${VERSION}
RUN cargo build --locked --release --bin content-guard

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /src/target/release/content-guard /usr/local/bin/content-guard
EXPOSE 50051
ENTRYPOINT ["/usr/local/bin/content-guard"]
CMD ["--bind", "0.0.0.0:50051"]
