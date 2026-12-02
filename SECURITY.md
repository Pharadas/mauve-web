# Security Policy (`mauve-web`)

## Reporting a Vulnerability

Please report security issues (XSS, CSRF bypasses, WebAssembly memory safety bugs, or origin/cookie issues) privately via GitHub Security Advisories on this repository rather than opening a public issue.

## Security Design

- All HTML rendering escapes untrusted world names, player names, MOTDs, and logs before DOM insertion.
- Authentication cookies (`mauve_session`, `mauve_owned_worlds`) are `HttpOnly` and `SameSite=Lax`, paired with `X-Mauve-Csrf` headers on mutating admin API requests.
- Fonts (`Caveat`, `Patrick Hand`) are self-hosted in `web/fonts/` with zero external tracking scripts. (Cloudflare Turnstile is only loaded when explicitly enabled by the server operator via `MAUVE_TURNSTILE_SITE_KEY`.)
