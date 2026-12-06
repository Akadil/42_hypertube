# Frontend docs

| Doc | What it answers |
|---|---|
| [architecture.md](architecture.md) | How the code is organised (Feature-Sliced Design), the import rules, how to add a feature |
| [auth.md](auth.md) | How login/session/CSRF work, and the cookie contract the browser relies on |
| [backend-expectations.md](backend-expectations.md) | Everything the frontend assumes the backend does |
| [testing.md](testing.md) | How tests are written, the helpers, what is covered |
| [mock-mode.md](mock-mode.md) | Running the frontend without a backend |
| [deployment.md](deployment.md) | Docker image, nginx, CSP and security headers |
| [roadmap.md](roadmap.md) | What is done, what is next, open decisions |

The API contract itself is [../../openapi.yaml](../../openapi.yaml) (source of truth). Instructions for AI agents are in
[../AGENT.md](../AGENT.md) and [../.agent/](../.agent/).
