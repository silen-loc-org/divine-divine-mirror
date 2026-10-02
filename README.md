# Divine

Divine is a self-hosted inference gateway. It exposes one stable HTTP API,
authenticates callers with an API key, and forwards requests to a single
upstream inference service. Clients only ever hold Divine's key and address —
never the upstream's credentials.

Divine implements the same surface that [Phemius](../phemius) consumes through
its `INFERENCE_API` setting, so Phemius (or any other client speaking this
shape) can point at Divine instead of the upstream directly.

## Endpoints

| Method | Path | Notes |
| --- | --- | --- |
| `GET` | `/up` | Health check (no auth) |
| `GET` | `/version` | Running version (no auth) |
| `POST` | `/openai/v1/chat/completions` | Forwarded to the upstream |
| `POST` | `/openai/v1/responses` | Forwarded to the upstream |
| `POST` | `/anthropic/v1/messages` | Forwarded to the upstream |
| `POST` | `/google/v1beta/models/{model}:generateContent` | Forwarded to the upstream |
| `POST` | `/google/v1beta/models/{model}:streamGenerateContent` | Forwarded to the upstream (`?alt=sse`) |

Request bodies are forwarded verbatim and the upstream response is returned
verbatim, including server-sent event streams, so streaming and non-streaming
calls behave exactly as if the client were talking to the upstream directly.

## Authentication

Every inference route requires a bearer token:

```sh
Authorization: Bearer <API_KEY>
```

`API_KEY` is read from the environment. If it is unset, Divine generates a
random 64-character key at startup and logs it. The health and version
endpoints are intentionally unauthenticated.

When a caller's key is missing or wrong, Divine answers `401` with an RFC 6750
challenge and a stable error code:

```json
{ "error": "Invalid or missing API key.", "code": "invalid_api_key" }
```

```
HTTP/1.1 401 Unauthorized
WWW-Authenticate: Bearer realm="divine", error="invalid_token"
```

This matters because upstream statuses are forwarded verbatim, so a `401` from
the upstream is otherwise indistinguishable from one Divine minted. The
`WWW-Authenticate` header and the `code` field are the reliable tells.

## Environment variables

| Variable | Default | Description |
| --- | --- | --- |
| `PORT` | `8080` (Docker: `80`) | TCP port for the HTTP server. |
| `API_KEY` | Generated and logged | Secret clients must send as `Authorization: Bearer <key>`. |
| `CONNECT_TIMEOUT_SECS` | `30` | Upstream connection timeout, in seconds. |
| `INFERENCE_API` | `https://opencode.ai/inference` | Base URL of the upstream inference service. |
| `INFERENCE_API_KEY` | Unset | Bearer token sent to the upstream. |

When `INFERENCE_API_KEY` is unset, requests are forwarded without an upstream
`Authorization` header, which is fine for an upstream that does not require its
own authentication.

## Run locally

Install the tools in `mise.toml`, then start the application:

```sh
mise install
mise run run
```

The development configuration listens on port `9090` with `API_KEY=divine-local`.
Point a client at `http://localhost:9090` and send
`Authorization: Bearer divine-local`.

## Docker

The release image runs as an unprivileged user and listens on port 80.

```sh
docker build -t divine .
docker run -d --name divine --restart unless-stopped \
  -p 9090:80 \
  -e API_KEY='replace-with-a-long-random-secret' \
  -e INFERENCE_API_KEY='...' \
  divine
```

The service is available at <http://localhost:9090>; `/up` is the health
endpoint. Keep the API and upstream keys private.

## Using it from Phemius

Point Phemius's `INFERENCE_API` at Divine and `INFERENCE_API_KEY` at Divine's
`API_KEY`:

```sh
INFERENCE_API=http://localhost:9090
INFERENCE_API_KEY=divine-local
```

Phemius sends conversation turns to `/openai/v1/chat/completions`,
`/openai/v1/responses`, `/anthropic/v1/messages`, or
`/google/v1beta/models/{model}:generateContent`. Divine authenticates the
request and forwards it to the upstream with its own key.
