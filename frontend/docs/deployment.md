# Deployment

```bash
docker build -t hypertube-frontend .
docker run -p 8080:80 hypertube-frontend     # needs a reachable service named `backend` for /api
```

Multi-stage [Dockerfile](../Dockerfile): Node builds the bundle (only the public `VITE_API_BASE_URL` is baked in; **no secrets**
in `VITE_*` variables — they are visible in the browser), nginx serves `dist/`.

## nginx ([nginx.conf](../nginx.conf) + [security-headers.conf](../security-headers.conf))
- `/api/` → `http://backend:3000/` (adjust to the real service/port), `proxy_buffering off` for video streaming.
- `/assets/` (hashed files): cached for a year, immutable; a missing asset is a 404 (never the SPA shell).
- `/`: SPA fallback; `index.html` is never cached so deploys apply immediately.
- `client_max_body_size 3m` (picture uploads are 2 MB), `server_tokens off`, gzip.

## Security headers
Strict **Content-Security-Policy**: `default-src 'self'`, `script-src 'self'`, `style-src 'self'`,
`img-src 'self' data: blob:`, `media-src 'self' blob:`, `connect-src 'self'`, `object-src 'none'`, `base-uri 'self'`,
`form-action 'self'`, `frame-ancestors 'none'`. Plus `nosniff`, `X-Frame-Options`, referrer + permissions policies, COOP/CORP.
- If you add an external image host, analytics, fonts, or a CDN, allow it **explicitly** in the CSP.
- nginx does **not** inherit `add_header` into a location that sets its own: every location includes the snippet explicitly.
- **HSTS is not set here**: enable it where TLS terminates (`Strict-Transport-Security: max-age=63072000; includeSubDomains`).
- The Vite dev server is not covered by the CSP (hot reload needs inline scripts).

## Status
The nginx files have **never been validated** (the Docker daemon was not running when they were written). Before relying on
them: build the image, run it next to the backend, and check the response headers and the browser console (CSP violations).
`style-src 'self'` is reasoned (React sets inline styles through the CSSOM, which CSP allows) but untested in a real browser.
