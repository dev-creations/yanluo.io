const DEFAULT_SESSION_PATH = "/api/auth/get-session";

const COMMON_CSRF_INPUT_NAMES = [
  "_csrf_token",
  "authenticity_token",
  "csrfmiddlewaretoken",
  "_token",
  "csrf_token",
  "__requestverificationtoken",
  "_csrf",
  "csrf",
  "xsrf_token",
];

const COMMON_CSRF_META_NAMES = [
  "csrf-token",
  "_csrf",
  "csrf_token",
  "xsrf-token",
];

function decodeHtmlEntities(str) {
  return String(str || "")
    .replace(/&amp;/g, "&")
    .replace(/&quot;/g, '"')
    .replace(/&#39;|&#x27;/gi, "'")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">");
}

function parseHtmlAttributes(tag) {
  const attrs = {};
  const re = /([a-zA-Z_:][a-zA-Z0-9_.:-]*)\s*(?:=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>`]+)))?/g;
  // Skip opening `<tagName`
  const firstSpace = tag.search(/\s/);
  if (firstSpace < 0) return attrs;
  const body = tag.slice(firstSpace + 1);
  let match;
  while ((match = re.exec(body)) !== null) {
    const key = match[1].toLowerCase();
    const rawVal = match[2] ?? match[3] ?? match[4] ?? "";
    attrs[key] = decodeHtmlEntities(rawVal);
  }
  return attrs;
}

function getSetCookieHeaders(headers) {
  if (!headers) return [];
  if (typeof headers.getSetCookie === "function") {
    return headers.getSetCookie();
  }
  const raw = headers.get("set-cookie");
  return raw ? [raw] : [];
}

/**
 * Merges `Set-Cookie` headers into a cookie jar `Map<name, value>`.
 * Handles cookie deletions (`Max-Age=0` / expired dates) cleanly.
 * Returns the number of cookie mutations applied.
 */
export function mergeSetCookies(jar, headers) {
  const setCookies = getSetCookieHeaders(headers);
  let mutations = 0;
  for (const sc of setCookies) {
    const parts = String(sc || "").split(";").map((s) => s.trim()).filter(Boolean);
    if (parts.length === 0) continue;
    const eq = parts[0].indexOf("=");
    if (eq <= 0) continue;
    const name = parts[0].slice(0, eq).trim();
    const value = parts[0].slice(eq + 1).trim();
    if (!name) continue;

    let deleted = false;
    for (const attr of parts.slice(1)) {
      const low = attr.toLowerCase();
      if (low.startsWith("max-age=")) {
        const secs = Number.parseInt(low.slice("max-age=".length), 10);
        if (Number.isFinite(secs) && secs <= 0) deleted = true;
      } else if (low.startsWith("expires=")) {
        const dt = Date.parse(attr.slice("expires=".length));
        if (Number.isFinite(dt) && dt <= Date.now()) deleted = true;
      }
    }

    if (deleted || value === "") {
      jar.delete(name);
    } else {
      jar.set(name, value);
    }
    mutations += 1;
  }
  return mutations;
}

export function formatCookieJar(jar) {
  const pairs = [];
  for (const [k, v] of jar.entries()) {
    pairs.push(`${k}=${v}`);
  }
  return pairs.join("; ");
}

/**
 * Extracts a CSRF token generically from a cookie jar (double-submit pattern),
 * hidden HTML `<input>` elements, or `<meta>` tags.
 */
export function extractCsrfToken(html, jar, authConfig = {}) {
  const cookieName = String(authConfig?.csrf_cookie_name || "").trim();
  if (cookieName && jar instanceof Map) {
    for (const [k, v] of jar.entries()) {
      if (k.toLowerCase() === cookieName.toLowerCase() && v) {
        let decoded = v;
        try {
          decoded = decodeURIComponent(v);
        } catch {}
        return {
          token: decoded,
          fieldName: String(authConfig?.csrf_field || "").trim() || null,
          source: `cookie:${k}`,
        };
      }
    }
  }

  const text = String(html || "");
  const configuredField = String(authConfig?.csrf_field || "").trim();
  const configuredMeta = String(authConfig?.csrf_meta_name || "").trim();

  // 1. Inspect <input ...> elements (attribute-order independent)
  const inputTags = text.match(/<input\b[^>]*>/gi) || [];
  let fallbackInputMatch = null;
  for (const tag of inputTags) {
    const attrs = parseHtmlAttributes(tag);
    const name = String(attrs.name || "").trim();
    const value = String(attrs.value || "").trim();
    if (!name || !value) continue;

    if (configuredField) {
      if (name === configuredField || name.toLowerCase() === configuredField.toLowerCase()) {
        return { token: value, fieldName: name, source: `input:${name}` };
      }
    } else if (!fallbackInputMatch && COMMON_CSRF_INPUT_NAMES.includes(name.toLowerCase())) {
      fallbackInputMatch = { token: value, fieldName: name, source: `input:${name}` };
    }
  }
  if (fallbackInputMatch) return fallbackInputMatch;

  // 2. Inspect <meta ...> elements
  const metaTags = text.match(/<meta\b[^>]*>/gi) || [];
  let fallbackMetaMatch = null;
  for (const tag of metaTags) {
    const attrs = parseHtmlAttributes(tag);
    const name = String(attrs.name || "").trim();
    const content = String(attrs.content || "").trim();
    if (!name || !content) continue;

    if (configuredMeta) {
      if (name === configuredMeta || name.toLowerCase() === configuredMeta.toLowerCase()) {
        return { token: content, fieldName: configuredField || null, source: `meta:${name}` };
      }
    } else if (!fallbackMetaMatch && COMMON_CSRF_META_NAMES.includes(name.toLowerCase())) {
      fallbackMetaMatch = { token: content, fieldName: configuredField || null, source: `meta:${name}` };
    }
  }
  if (fallbackMetaMatch) return fallbackMetaMatch;

  return { token: null, fieldName: configuredField || null, source: null };
}

function normalizePath(rawPath) {
  const s = String(rawPath || "/").trim();
  const withoutQuery = s.split("?")[0].split("#")[0];
  const withSlash = withoutQuery.startsWith("/") ? withoutQuery : `/${withoutQuery}`;
  return withSlash.length > 1 ? withSlash.replace(/\/+$/, "") : "/";
}

function resolveSameOriginUrl(baseUrl, locationHeader) {
  try {
    const base = new URL(baseUrl);
    const target = new URL(locationHeader, base);
    if (target.origin !== base.origin) return null;
    return target;
  } catch {
    return null;
  }
}

async function fetchWithCookieJar(startUrl, jar, baseUrl, maxRedirects = 5) {
  let currentUrl = startUrl;
  let lastRes = null;
  for (let hop = 0; hop <= maxRedirects; hop++) {
    const headers = {
      accept: "text/html,application/xhtml+xml,application/json;q=0.9,*/*;q=0.8",
      origin: baseUrl,
    };
    const cookieHeader = formatCookieJar(jar);
    if (cookieHeader) headers.cookie = cookieHeader;

    lastRes = await fetch(currentUrl, {
      method: "GET",
      redirect: "manual",
      signal: AbortSignal.timeout(15000),
      headers,
    });
    mergeSetCookies(jar, lastRes.headers);

    if (lastRes.status >= 300 && lastRes.status < 400) {
      const loc = lastRes.headers.get("location");
      const next = loc ? resolveSameOriginUrl(currentUrl, loc) : null;
      if (!next) break;
      currentUrl = next.toString();
      continue;
    }
    break;
  }
  return { res: lastRes, finalUrl: currentUrl };
}

export const formCsrfLoginPlugin = {
  id: "form-csrf-login",
  name: "HTML Form + CSRF Cookie Login",
  description:
    "Generic HTML form session login (`GET form_path` → extract CSRF token & cookies → `POST sign_in_path` as `application/x-www-form-urlencoded` → capture session cookies). Works with Phoenix, Rails, Django, Laravel, Symfony, Spring, etc.",
  credentialMode: "email_password",

  async login({ baseUrl, authConfig, credentials }) {
    const cleanBase = String(baseUrl || authConfig?.base_url || "http://localhost:3000").replace(/\/+$/, "");
    const signInPath = String(authConfig?.sign_in_path || "/login").trim() || "/login";
    const formPath = String(authConfig?.form_path || signInPath).trim() || signInPath;
    const sessionPath = String(authConfig?.session_path ?? "").trim();
    const isDefaultSessionPath = sessionPath === DEFAULT_SESSION_PATH;

    const emailField = String(authConfig?.email_field || "email").trim() || "email";
    const passwordField = String(authConfig?.password_field || "password").trim() || "password";
    const csrfHeaderName = String(authConfig?.csrf_header_name || "").trim();
    const csrfRequired = authConfig?.csrf_required !== false;

    const email = String(credentials?.email || "").trim();
    const password = String(credentials?.password || "");
    if (!email || !password) {
      return { ok: false, error: "Email and password are required for form-csrf-login." };
    }

    const formUrl = `${cleanBase}${formPath.startsWith("/") ? formPath : `/${formPath}`}`;
    const postUrl = `${cleanBase}${signInPath.startsWith("/") ? signInPath : `/${signInPath}`}`;
    const loginPaths = new Set([normalizePath(formPath), normalizePath(signInPath)]);
    const jar = new Map();

    try {
      // Step 1: GET login form to obtain initial cookies and CSRF token
      const { res: formRes, finalUrl: resolvedFormUrl } = await fetchWithCookieJar(formUrl, jar, cleanBase, 5);
      if (!formRes || !formRes.ok) {
        return {
          ok: false,
          status: formRes?.status,
          error: `Failed to load login form at ${formUrl} (HTTP ${formRes?.status ?? "unknown"}).`,
        };
      }
      const formHtml = await formRes.text();
      const csrf = extractCsrfToken(formHtml, jar, authConfig);
      if (!csrf.token && csrfRequired) {
        const hintField = authConfig?.csrf_field ? `field "${authConfig.csrf_field}"` : "standard hidden CSRF input";
        const hintMeta = authConfig?.csrf_meta_name ? ` or <meta name="${authConfig.csrf_meta_name}">` : "";
        return {
          ok: false,
          error: `Could not extract CSRF token from ${resolvedFormUrl} (looked for ${hintField}${hintMeta}). Configure csrf_field / csrf_meta_name / csrf_cookie_name or set csrf_required: false.`,
        };
      }

      // Step 2: POST credentials as application/x-www-form-urlencoded with initial cookies & CSRF token
      const params = new URLSearchParams();
      if (authConfig?.extra_fields && typeof authConfig.extra_fields === "object") {
        for (const [k, v] of Object.entries(authConfig.extra_fields)) {
          if (k) params.set(k, String(v ?? ""));
        }
      }
      params.set(emailField, email);
      params.set(passwordField, password);
      if (csrf.token) {
        const postFieldName = String(authConfig?.csrf_field || csrf.fieldName || "").trim();
        if (postFieldName) {
          params.set(postFieldName, csrf.token);
        } else if (!csrfHeaderName) {
          params.set("_csrf_token", csrf.token);
        }
      }

      const postHeaders = {
        "content-type": "application/x-www-form-urlencoded",
        accept: "text/html,application/xhtml+xml,application/json;q=0.9,*/*;q=0.8",
        origin: cleanBase,
        referer: resolvedFormUrl,
      };
      const initCookies = formatCookieJar(jar);
      if (initCookies) postHeaders.cookie = initCookies;
      if (csrfHeaderName && csrf.token) {
        postHeaders[csrfHeaderName] = csrf.token;
      }

      const postRes = await fetch(postUrl, {
        method: "POST",
        redirect: "manual",
        signal: AbortSignal.timeout(15000),
        headers: postHeaders,
        body: params.toString(),
      });
      const postText = await postRes.text();
      const postCookieMutations = mergeSetCookies(jar, postRes.headers);

      if (postRes.status >= 400) {
        let errDetail = `Form login failed at ${postUrl} (HTTP ${postRes.status}).`;
        try {
          const parsed = JSON.parse(postText);
          if (typeof parsed?.error === "string") errDetail = parsed.error;
          else if (typeof parsed?.message === "string") errDetail = parsed.message;
        } catch {}
        return { ok: false, status: postRes.status, error: errDetail };
      }

      let bouncedToLogin = false;
      let redirectLocation = null;
      if (postRes.status >= 300 && postRes.status < 400) {
        redirectLocation = postRes.headers.get("location");
        const target = redirectLocation ? resolveSameOriginUrl(postUrl, redirectLocation) : null;
        if (target && loginPaths.has(normalizePath(target.pathname))) {
          bouncedToLogin = true;
        } else if (target) {
          // Follow up to 3 post-login redirects to capture any chained Set-Cookie headers
          await fetchWithCookieJar(target.toString(), jar, cleanBase, 3);
        }
      }

      // Step 3: Optional session verification via session_path
      let user = { email, name: "", appRole: "" };
      let sessionVerified = false;
      if (sessionPath) {
        const sessUrl = `${cleanBase}${sessionPath.startsWith("/") ? sessionPath : `/${sessionPath}`}`;
        const sessHeaders = { origin: cleanBase };
        const curCookie = formatCookieJar(jar);
        if (curCookie) sessHeaders.cookie = curCookie;
        try {
          const sessRes = await fetch(sessUrl, {
            method: "GET",
            redirect: "manual",
            signal: AbortSignal.timeout(15000),
            headers: sessHeaders,
          });
          mergeSetCookies(jar, sessRes.headers);
          if (sessRes.ok) {
            sessionVerified = true;
            try {
              const ct = String(sessRes.headers.get("content-type") || "").toLowerCase();
              if (ct.includes("application/json")) {
                const sessJson = await sessRes.json();
                if (sessJson?.user) {
                  user = {
                    email: sessJson.user.email || email,
                    name: sessJson.user.name || "",
                    appRole: sessJson.user.appRole || sessJson.user.role || "",
                  };
                }
              }
            } catch {}
          } else if (sessRes.status === 401 || sessRes.status === 403) {
            return {
              ok: false,
              status: sessRes.status,
              error: `Form login session rejected at ${sessionPath} (HTTP ${sessRes.status}). Verify credentials and form field names.`,
            };
          } else if (sessRes.status >= 300 && sessRes.status < 400) {
            const loc = sessRes.headers.get("location") || "";
            const target = loc ? resolveSameOriginUrl(sessUrl, loc) : null;
            if (target && loginPaths.has(normalizePath(target.pathname))) {
              return {
                ok: false,
                status: sessRes.status,
                error: `Form login session at ${sessionPath} redirected back to ${target.pathname} (not authenticated).`,
              };
            }
          } else if (sessRes.status === 404 && !isDefaultSessionPath) {
            return {
              ok: false,
              status: 404,
              error: `Configured session_path "${sessionPath}" returned HTTP 404.`,
            };
          }
        } catch {}
      }

      if (!sessionVerified) {
        if (bouncedToLogin) {
          return {
            ok: false,
            status: postRes.status,
            error: `Form login redirected back to ${redirectLocation || formPath}; verify credentials, email_field, and password_field.`,
          };
        }
        if (jar.size === 0 || postCookieMutations === 0) {
          return {
            ok: false,
            status: postRes.status,
            error:
              "Form login POST succeeded without setting a session cookie. Verify sign_in_path, credentials, or set session_path.",
          };
        }
      }

      const finalCookie = formatCookieJar(jar);
      if (!finalCookie) {
        return { ok: false, error: "Form login completed without any session cookies." };
      }

      return {
        ok: true,
        plugin: "form-csrf-login",
        cookie: finalCookie,
        headers: { cookie: finalCookie },
        user,
      };
    } catch (err) {
      return {
        ok: false,
        unreachable: true,
        error: `Backend at ${cleanBase} is unreachable (${err?.cause?.code || err?.message || String(err)}).`,
      };
    }
  },
};
