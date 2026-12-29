import test from "node:test";
import assert from "node:assert/strict";
import http from "node:http";

import {
  extractCsrfToken,
  formatCookieJar,
  formCsrfLoginPlugin,
  mergeSetCookies,
} from "./form-csrf-login.mjs";
import { getAuthPlugin, listAuthPlugins, resolveAccountAuth } from "./registry.mjs";

function startServer(handler) {
  return new Promise((resolve) => {
    const server = http.createServer(handler);
    server.listen(0, "127.0.0.1", () => {
      const addr = server.address();
      resolve({
        server,
        baseUrl: `http://127.0.0.1:${addr.port}`,
        close: () => new Promise((r) => server.close(r)),
      });
    });
  });
}

function readBody(req) {
  return new Promise((resolve) => {
    let data = "";
    req.on("data", (chunk) => {
      data += chunk;
    });
    req.on("end", () => resolve(data));
  });
}

test("extractCsrfToken handles hidden inputs (any attr order), meta tags, entities, and cookies", () => {
  const htmlInput = `<form><input value="tok&amp;123" type="hidden" name="_csrf_token" /></form>`;
  const r1 = extractCsrfToken(htmlInput, new Map(), {});
  assert.equal(r1.token, "tok&123");
  assert.equal(r1.fieldName, "_csrf_token");

  const htmlMeta = `<head><meta content="meta-tok-99" name="csrf-token"></head>`;
  const r2 = extractCsrfToken(htmlMeta, new Map(), { csrf_meta_name: "csrf-token" });
  assert.equal(r2.token, "meta-tok-99");
  assert.equal(r2.source, "meta:csrf-token");

  const htmlRails = `<input name="authenticity_token" value="rails-tok" />`;
  const r3 = extractCsrfToken(htmlRails, new Map(), {});
  assert.equal(r3.token, "rails-tok");
  assert.equal(r3.fieldName, "authenticity_token");

  const jar = new Map([["XSRF-TOKEN", "abc%2Bdef%3D"]]);
  const r4 = extractCsrfToken("<html></html>", jar, { csrf_cookie_name: "XSRF-TOKEN" });
  assert.equal(r4.token, "abc+def=");
  assert.equal(r4.source, "cookie:XSRF-TOKEN");
});

test("mergeSetCookies merges updates and deletes expired/Max-Age=0 cookies", () => {
  const jar = new Map();
  const h1 = new Headers();
  h1.append("set-cookie", "_app_sess=init123; Path=/; HttpOnly");
  h1.append("set-cookie", "flash=hi; Path=/");
  assert.equal(mergeSetCookies(jar, h1), 2);
  assert.equal(formatCookieJar(jar), "_app_sess=init123; flash=hi");

  const h2 = new Headers();
  h2.append("set-cookie", "_app_sess=authed456; Path=/; HttpOnly");
  h2.append("set-cookie", "flash=gone; Max-Age=0; Path=/");
  assert.equal(mergeSetCookies(jar, h2), 2);
  assert.equal(formatCookieJar(jar), "_app_sess=authed456");
});

test("form-csrf-login performs GET -> CSRF extract -> urlencoded POST -> session verification", async () => {
  const expectedCsrf = "csrf_signed_token_xyz";
  const srv = await startServer(async (req, res) => {
    const cookie = req.headers.cookie || "";
    if (req.method === "GET" && req.url === "/users/log_in") {
      res.writeHead(200, {
        "content-type": "text/html; charset=utf-8",
        "set-cookie": "_demo_key=pre_session_1; Path=/; HttpOnly",
      });
      res.end(
        `<!doctype html><html><head><meta name="csrf-token" content="${expectedCsrf}"></head>` +
          `<body><form method="post" action="/users/log_in">` +
          `<input type="hidden" name="_csrf_token" value="${expectedCsrf}">` +
          `<input name="user[email]" /><input name="user[password]" />` +
          `</form></body></html>`
      );
      return;
    }

    if (req.method === "POST" && req.url === "/users/log_in") {
      const raw = await readBody(req);
      const form = new URLSearchParams(raw);
      const hasInitCookie = cookie.includes("_demo_key=pre_session_1");
      const validCsrf = form.get("_csrf_token") === expectedCsrf;
      if (!hasInitCookie || !validCsrf) {
        res.writeHead(403, { "content-type": "text/plain" });
        res.end("Invalid CSRF token");
        return;
      }
      if (
        form.get("user[email]") === "ada@example.com" &&
        form.get("user[password]") === "secret123" &&
        form.get("user[remember_me]") === "true"
      ) {
        res.writeHead(302, {
          location: "/dashboard",
          "set-cookie": "_demo_key=authed_session_99; Path=/; HttpOnly",
        });
        res.end();
        return;
      }
      // Invalid password bounces back to login form
      res.writeHead(302, {
        location: "/users/log_in",
        "set-cookie": "_demo_key=pre_session_1; Path=/; HttpOnly",
      });
      res.end();
      return;
    }

    if (req.method === "GET" && (req.url === "/dashboard" || req.url === "/users/settings")) {
      if (cookie.includes("_demo_key=authed_session_99")) {
        res.writeHead(200, { "content-type": "text/html" });
        res.end("<h1>Protected</h1>");
      } else {
        res.writeHead(302, { location: "/users/log_in" });
        res.end();
      }
      return;
    }

    res.writeHead(404);
    res.end("not found");
  });

  try {
    const authConfig = {
      plugin: "form-csrf-login",
      form_path: "/users/log_in",
      sign_in_path: "/users/log_in",
      session_path: "/users/settings",
      email_field: "user[email]",
      password_field: "user[password]",
      csrf_field: "_csrf_token",
      extra_fields: { "user[remember_me]": "true" },
    };

    // 1. Valid credentials succeed and return rotated session cookie
    const ok = await formCsrfLoginPlugin.login({
      baseUrl: srv.baseUrl,
      authConfig,
      credentials: { email: "ada@example.com", password: "secret123" },
    });
    assert.equal(ok.ok, true);
    assert.equal(ok.plugin, "form-csrf-login");
    assert.equal(ok.cookie, "_demo_key=authed_session_99");
    assert.equal(ok.headers.cookie, "_demo_key=authed_session_99");

    // 2. Wrong password fails cleanly (caught by redirect-to-login & session_path rejection)
    const bad = await formCsrfLoginPlugin.login({
      baseUrl: srv.baseUrl,
      authConfig,
      credentials: { email: "ada@example.com", password: "wrong" },
    });
    assert.equal(bad.ok, false);
    assert.match(bad.error, /redirected back|rejected/i);

    // 3. Uncustomized default `/api/auth/get-session` 404 does not falsely fail valid form login
    const defaultSessOk = await formCsrfLoginPlugin.login({
      baseUrl: srv.baseUrl,
      authConfig: { ...authConfig, session_path: "/api/auth/get-session" },
      credentials: { email: "ada@example.com", password: "secret123" },
    });
    assert.equal(defaultSessOk.ok, true);
  } finally {
    await srv.close();
  }
});

test("form-csrf-login supports double-submit cookie + custom header and fails when CSRF missing", async () => {
  const srv = await startServer(async (req, res) => {
    if (req.method === "GET" && req.url === "/login") {
      res.writeHead(200, {
        "content-type": "text/html",
        "set-cookie": "XSRF-TOKEN=double_submit_77; Path=/",
      });
      res.end("<html><body><form></form></body></html>");
      return;
    }
    if (req.method === "POST" && req.url === "/login") {
      const hdr = req.headers["x-xsrf-token"];
      if (hdr !== "double_submit_77") {
        res.writeHead(403);
        res.end("bad xsrf header");
        return;
      }
      res.writeHead(200, {
        "content-type": "application/json",
        "set-cookie": "sid=ok_double_submit; Path=/; HttpOnly",
      });
      res.end(JSON.stringify({ ok: true }));
      return;
    }
    if (req.method === "GET" && req.url === "/no-csrf") {
      res.writeHead(200, { "content-type": "text/html" });
      res.end("<html><body>No token here</body></html>");
      return;
    }
    res.writeHead(404);
    res.end();
  });

  try {
    const ok = await formCsrfLoginPlugin.login({
      baseUrl: srv.baseUrl,
      authConfig: {
        form_path: "/login",
        sign_in_path: "/login",
        session_path: "",
        csrf_cookie_name: "XSRF-TOKEN",
        csrf_header_name: "x-xsrf-token",
      },
      credentials: { email: "dev@example.com", password: "pw" },
    });
    assert.equal(ok.ok, true);
    assert.match(ok.cookie, /sid=ok_double_submit/);

    const missingCsrf = await formCsrfLoginPlugin.login({
      baseUrl: srv.baseUrl,
      authConfig: {
        form_path: "/no-csrf",
        sign_in_path: "/login",
        session_path: "",
      },
      credentials: { email: "dev@example.com", password: "pw" },
    });
    assert.equal(missingCsrf.ok, false);
    assert.match(missingCsrf.error, /Could not extract CSRF token/i);
  } finally {
    await srv.close();
  }
});

test("registry exposes form-csrf-login and resolveAccountAuth supports per-account overrides", () => {
  assert.ok(getAuthPlugin("form-csrf-login"));
  assert.ok(listAuthPlugins().some((p) => p.id === "form-csrf-login"));

  const baseAuth = { plugin: "form-csrf-login", sign_in_path: "/login" };
  const webAcc = { id: "user", auth: "env" };
  const apiAcc = { id: "api_user", auth: "token_env", auth_plugin: "bearer-token", header_name: "x-api-key" };

  const webResolved = resolveAccountAuth(webAcc, baseAuth);
  assert.equal(webResolved.pluginId, "form-csrf-login");
  assert.equal(webResolved.plugin?.id, "form-csrf-login");

  const apiResolved = resolveAccountAuth(apiAcc, baseAuth);
  assert.equal(apiResolved.pluginId, "bearer-token");
  assert.equal(apiResolved.plugin?.id, "bearer-token");
  assert.equal(apiResolved.authConfig.header_name, "x-api-key");
});
