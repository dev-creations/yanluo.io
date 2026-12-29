# API Testing (`@http` & Live HTTP Driver)

Yanluo verifies your HTTP APIs at two levels:

1. **Static Contract & Route Drift Checking (`yanluo check`):** Cross-checks every `@http` contract against discovered routes and exported HTTP methods across all 6 backend ecosystems (`YANLUO011` / `YANLUO012`).
2. **Live HTTP Execution (`yanluo verify --driver http`):** Sends real HTTP/1.1 requests via the native Rust HTTP driver (`yanluo-driver-http`) and verifies status codes, response latency (`within`), required JSON fields, and body substrings — attributing failures strictly to `BACKEND_DEFECT`.

---

## 1. Zero-Annotation Discovery

Even before writing a single `@http` comment, `yanluo discover` scans your router files and maps every API endpoint, HTTP method, path parameter (`[id]`, `{id}`, `:id`, `<id>`), and auth middleware boundary:

```bash
yanluo discover ./my-api
```

Example output:
```text
Discovered API Routes (3):
  - /api/health [GET]
  - /api/tasks [GET,POST]
  - /api/tasks/{id} [DELETE]
```

---

## 2. Writing `@http` Contracts

Place `@http` directly above or inside your handler using your language's native comment syntax:

```text
@http <METHOD> <PATH> [within <DURATION>]
  <case_name>: status <CODE> [, body { ... } | form { ... }] [, fields { a, b }] [, contains "..."]
```

### Syntax Reference

| Clause | Required | Description | Example |
|---|---|---|---|
| `<METHOD>` | Yes | `GET`, `POST`, `PUT`, `PATCH`, `DELETE` | `POST` |
| `<PATH>` | Yes | Relative URL path (supports path params) | `/api/tasks` |
| `within <DURATION>` | No | Latency SLA (`ms` or `s`) | `within 500ms`, `within 2s` |
| `status <CODE>` | Yes | Exact expected HTTP status code | `status 201`, `status 400`, `status 401` |
| `body { ... }` | No | JSON request body (`Content-Type: application/json`) | `body { "title": "Ship docs" }` |
| `form { ... }` | No | Form-encoded request body (`application/x-www-form-urlencoded`) | `form { email: "a@b.com" }` |
| `fields { ... }` | No | Top-level JSON keys that **must** exist in the response | `fields { id, title }` |
| `contains "..."` | No | Substring that must appear in the response body | `contains "ok"` |

### Multiple Cases in One Contract

Test happy paths, validation errors, and unauthorized access together:

```rust
/// @http POST /api/tasks within 2s
///   created:      status 201, body { "title": "Write docs" }, fields { id, title }
///   empty_title:  status 400, body { "title": "" }, fields { error }, contains "required"
pub async fn create_task(Json(payload): Json<CreateTaskInput>) -> impl IntoResponse { ... }
```

In Python (either `#` comments or docstrings):
```python
@app.get("/api/health")
async def health():
    """
    @http GET /api/health within 1s
      ok: status 200, fields { status }, contains "ok"
    """
    return {"status": "ok"}
```

In Go:
```go
// @http GET /api/health within 1s
//   ok: status 200, fields { status }, contains "ok"
func HandleHealth(w http.ResponseWriter, r *http.Request) { ... }
```

---

## 3. Running API Tests

### Static Route & Method Drift Check (No Server Required)

```bash
yanluo check ./my-api
```

If an `@http` contract points to a deleted route or an unsupported HTTP verb (for example `@http PUT /api/health` when only `GET` exists), `yanluo check` immediately fails with `YANLUO011`:
- Missing route -> `SPEC_DEFECT`
- Route exists, method missing -> `BACKEND_DEFECT`

### Live HTTP Verification

Start your backend server (Express, Laravel, Phoenix, FastAPI, Axum, Go, or Next.js), then run:

```bash
yanluo verify ./my-api --driver http --base-url http://localhost:8080
```

For machine-readable CI output:
```bash
yanluo verify ./my-api --driver http --base-url http://localhost:8080 \
  --ci --junit yanluo-api-junit.xml --json-report yanluo-api.json
```

---

## 4. `live_http` vs `in_process` Mode

In `yanluo.config.json`, the `http-api` engine supports two modes:

| Mode | Supported Runtimes | How It Runs |
|---|---|---|
| `"live_http"` | **All platforms** (Node.js, PHP, Elixir, Python, Rust, Go, Next.js) | Sends real HTTP requests to `base_url` via `yanluo-driver-http`. |
| `"in_process"` | Next.js App Router (`app/api/**/route.ts`) | Imports and invokes exported `GET`/`POST` handlers directly inside the Code-UI sandbox without starting a dev server. |

```json
{
  "schema_version": 2,
  "plugins": {
    "engines": [
      {
        "id": "http-api",
        "name": "HTTP / API Engine",
        "kind": "http-api",
        "enabled": true,
        "mode": "live_http",
        "base_url": "http://localhost:8080"
      }
    ]
  }
}
```

---

## 5. Authentication & Accounts

To test protected endpoints and authenticated browser stories without hardcoding secrets, configure `plugins.auth` and `accounts` in `yanluo.config.json` and store credentials in `.env`.

### Supported Auth Plugins

| Plugin ID | Credential Mode | How It Works |
|---|---|---|
| `"cookie-login"` | `email_env` + `password_env` | Sends JSON `POST` (`{ email, password }`) to `sign_in_path`, captures `Set-Cookie`, and optionally checks `session_path`. |
| `"form-csrf-login"` | `email_env` + `password_env` | Generic HTML-form + CSRF session login: `GET form_path` → extracts CSRF token (hidden `<input>`, `<meta>`, or double-submit cookie) + initial cookies → submits `application/x-www-form-urlencoded` `POST` to `sign_in_path` → captures rotated session cookies and verifies `session_path`. |
| `"bearer-token"` | `token_env` | Sends `Authorization: Bearer <token>` (or custom `header_name`) from `.env`. |
| `"custom-cookie"` | `token_env` | Sends a pre-formatted `Cookie` (or custom `header_name`) header from `.env`. |
| `"none"` | `none` | Disables authentication. |

### Mixing Multiple Auth Strategies (Per-Account `auth_plugin`)

Set a default provider in `plugins.auth` and override `auth_plugin` (and optionally `header_name`) on individual entries in `accounts[]` — combined with `include_routes` / `exclude_routes` so web accounts authenticate via cookies while API accounts use bearer tokens in the same project:

```json
{
  "plugins": {
    "auth": {
      "plugin": "form-csrf-login",
      "enabled": true,
      "base_url": "http://localhost:4000",
      "form_path": "/login",
      "sign_in_path": "/login",
      "session_path": "/dashboard",
      "email_field": "email",
      "password_field": "password",
      "csrf_field": "_csrf_token"
    }
  },
  "accounts": [
    { "id": "guest", "label": "Guest", "role": "guest", "auth": "none" },
    {
      "id": "user",
      "label": "Web User",
      "role": "user",
      "auth": "env",
      "email_env": "YANLUO_USER_EMAIL",
      "password_env": "YANLUO_USER_PASSWORD",
      "exclude_routes": ["/api/v1/*"]
    },
    {
      "id": "api_user",
      "label": "API Token User",
      "role": "user",
      "auth": "token_env",
      "auth_plugin": "bearer-token",
      "token_env": "YANLUO_API_TOKEN",
      "include_routes": ["/api/v1/*"]
    }
  ]
}
```

### `form-csrf-login` Options Reference

All fields under `plugins.auth` are framework-agnostic and optional (sensible defaults apply):

| Field | Default | Purpose |
|---|---|---|
| `form_path` | `sign_in_path` | `GET` route that renders the HTML login form and sets the initial CSRF/session cookie. |
| `sign_in_path` | `"/login"` | `POST` route that receives the `application/x-www-form-urlencoded` submission. |
| `session_path` | `"/api/auth/get-session"` | Protected route fetched with the resulting cookie to confirm login succeeded (e.g. `"/dashboard"` or `"/users/settings"`). Set `""` to skip. |
| `email_field` | `"email"` | Form field name for the email/username (e.g. `"user[email]"` or `"username"`). |
| `password_field` | `"password"` | Form field name for the password (e.g. `"user[password]"`). |
| `csrf_field` | auto-detected | Hidden `<input name="...">` field name (auto-detects `_csrf_token`, `authenticity_token`, `csrfmiddlewaretoken`, `_token`, `csrf_token`, `__RequestVerificationToken`, `_csrf`). |
| `csrf_meta_name` | auto-detected | `<meta name="...">` fallback (auto-detects `csrf-token`, `_csrf`, `csrf_token`, `xsrf-token`). |
| `csrf_cookie_name` | — | Cookie name for double-submit CSRF patterns (e.g. `"csrftoken"`, `"XSRF-TOKEN"`). |
| `csrf_header_name` | — | Optional HTTP header to send the CSRF token on `POST` (e.g. `"x-csrf-token"`, `"x-xsrf-token"`). |
| `csrf_required` | `true` | Fail fast if no CSRF token can be extracted. Set `false` for non-CSRF HTML forms. |
| `extra_fields` | `{}` | Static extra form fields merged into the `POST` body (e.g. `{"user[remember_me]": "true"}`). |

### Framework Presets (Generic `form-csrf-login` Examples)

| Framework | `form_path` / `sign_in_path` | `email_field` | `password_field` | `csrf_field` | `session_path` |
|---|---|---|---|---|---|
| **Elixir / Phoenix (`phx.gen.auth`)** | `"/users/log_in"` (or `"/users/log-in"` in Phoenix 1.8+) | `"user[email]"` | `"user[password]"` | `"_csrf_token"` | `"/users/settings"` |
| **Ruby on Rails (`Devise`)** | `"/users/sign_in"` | `"user[email]"` | `"user[password]"` | `"authenticity_token"` | `"/dashboard"` |
| **Python / Django** | `"/accounts/login/"` | `"username"` | `"password"` | `"csrfmiddlewaretoken"` | `"/dashboard/"` |
| **PHP / Laravel (`Breeze`/`Fortify`)** | `"/login"` | `"email"` | `"password"` | `"_token"` | `"/dashboard"` |

### Setup Guide: Elixir / Phoenix (`phx.gen.auth`) with CSRF + API Bearer Token

Phoenix's standard session login (`mix phx.gen.auth`) issues an encrypted cookie (`_<app>_key`), embeds `_csrf_token` in a hidden form input (and `<meta name="csrf-token">`), expects nested form keys `user[email]` and `user[password]`, and redirects to a protected route on success (or back to the login form on failure).

1. **Configure `yanluo.config.json`** (adjust `form_path` / `sign_in_path` to `"/users/log-in"` if generated with Phoenix 1.8+):
   ```json
   {
     "schema_version": 2,
     "plugins": {
       "auth": {
         "plugin": "form-csrf-login",
         "enabled": true,
         "base_url": "http://localhost:4000",
         "form_path": "/users/log_in",
         "sign_in_path": "/users/log_in",
         "session_path": "/users/settings",
         "email_field": "user[email]",
         "password_field": "user[password]",
         "csrf_field": "_csrf_token",
         "csrf_meta_name": "csrf-token",
         "extra_fields": {
           "user[remember_me]": "true"
         }
       }
     },
     "accounts": [
       { "id": "guest", "label": "Guest", "role": "guest", "auth": "none" },
       {
         "id": "user",
         "label": "Standard User",
         "role": "user",
         "auth": "env",
         "email_env": "YANLUO_USER_EMAIL",
         "password_env": "YANLUO_USER_PASSWORD",
         "exclude_routes": ["/api/*"]
       },
       {
         "id": "api_user",
         "label": "API Token User",
         "role": "user",
         "auth": "token_env",
         "auth_plugin": "bearer-token",
         "token_env": "YANLUO_API_TOKEN",
         "include_routes": ["/api/*"]
       }
     ]
   }
   ```
2. **Add test credentials to `.env`** (never commit real passwords or tokens):
   ```dotenv
   YANLUO_USER_EMAIL=test@example.com
   YANLUO_USER_PASSWORD=super-secret-test-password
   YANLUO_API_TOKEN=your_test_bearer_token
   ```
3. **Use `@as user` on LiveView / controller `@story` blocks:** Yanluo performs `GET /users/log_in` → extracts `_csrf_token` + initial cookie → `POST /users/log_in` with `user[email]` / `user[password]` → verifies `GET /users/settings` returns `200` → injects the rotated session cookie directly into Playwright's browser context (`context.addCookies`), so both HTTP requests and LiveView WebSockets authenticate cleanly.
4. **Optional DB seeding / teardown via `hooks`:** Pair with `hooks.before_suite` / `hooks.after_suite` (or `before_story` / `after_story`, which receive `YANLUO_STORY_ID`, `YANLUO_STORY_TITLE`, `YANLUO_BASE_URL`) to seed or reset test users via `mix run`.

---

## 6. Interactive API Exploration in Workbench

Run `yanluo workbench ./my-api --port 4173` to inspect all discovered API routes, view extracted path/query/body schemas, switch between `guest` and authenticated accounts, send live requests, and view timing + response payloads side-by-side.
