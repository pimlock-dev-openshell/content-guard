# Content guard

Supervisor middleware that redacts or denies configured terms in HTTP request and response bodies and in WebSocket text messages. It implements OpenShell's HTTP hooks, so it needs a gateway and supervisors from OpenShell 0.1.9 or later. Older gateways refuse its registration at startup.

## Run it

Use the image tag that matches your gateway's minor line. For OpenShell 0.1.x:

```shell
docker run -d -p 50051:50051 ghcr.io/pimlock-dev-openshell/content-guard:0.1
```

Each [release](https://github.com/pimlock-dev-openshell/content-guard/releases) lists its image digest and the OpenShell release its compatibility check passed against.

The service serves plaintext gRPC on port 50051.

## Register it

Add [deploy/registration.toml](deploy/registration.toml) to the gateway configuration with `grpc_endpoint` set to the service's address. The gateway and sandbox supervisors must both reach that address. Restart the gateway; it calls the service's `Describe` at startup and refuses to start if the handshake fails.

The sample registration sets `allow_insecure_transport`, so OpenShell sends no caller credential. Use it only on a trusted network.

## Attach it in a policy

[deploy/policy.yaml](deploy/policy.yaml) attaches the guard to one host by its registration name. Its `config` block takes:

| Field | Meaning |
| --- | --- |
| `mode` | `redact` replaces matches; `deny` blocks the message with reason `content_match`. |
| `terms` | Strings to match. |
| `replacement` | Text that replaces each match in `redact` mode. |

## Remove it

Detach it from policies, remove the registration, restart the gateway, then stop the service.

## Develop

```shell
make check
```

Clone [workflows](https://github.com/pimlock-dev-openshell/workflows) next to this repository to run the compatibility check, which needs Docker:

```shell
../workflows/actions/compat/compat.sh
```

The compatibility check redacts and denies terms through a local test upstream in a sandbox. See [test/compat.sh](test/compat.sh).

This line tests the DCO check and will not merge.
