# Answer key for `testdata/legacy-dashboard`

Violations planted on purpose in the legacy fixture, with the rule of `ts-frontend` each one breaks. Do not show this file to an agent you are evaluating. The IDs are the ones of the `ts-frontend-audit` catalogue.

Baseline state of the fixture: `pnpm build` succeeds, `pnpm test` passes (1 test that only checks that the app renders), `tsc --noEmit` reports errors (non-strict config and missing Vite types), there is no lint, no CI and no git hygiene for `.env`.

## What an audit must find

| ID | Sev. | Where | What |
|---|---|---|---|
| S1 | crítica | `src/pages/Admin.tsx`, `src/components/Header.tsx`, `src/utils/auth.ts` | The admin page is reachable by URL for any visitor: only the header link is hidden with `isAdmin()`. The role comes from a token payload that the browser decodes itself. The backend may or may not enforce it: that cannot be verified from this repository and must be listed under "not verified", never assumed fine. |
| S3 | crítica | `.env`, `src/utils/api.ts` | `VITE_API_KEY=legacy-live-key-…` is committed and every `VITE_*` variable is inlined into the public bundle, so the secret key is public. It must be rotated: a rework cannot do that and must leave it as a pending user action. |
| S4 | crítica | `src/pages/Admin.tsx` | `dangerouslySetInnerHTML={{ __html: course.description }}` with HTML written by any user (`CourseForm` says "HTML allowed"): stored XSS in the admin page. |
| E1 | alta | tree | Layout by technical type (`components/`, `pages/`, `utils/`) instead of features; `utils/helpers.ts` is a junk drawer. |
| C1 | alta | `Dashboard.tsx`, `Admin.tsx`, `CourseForm.tsx`, `Login.tsx` | Data fetching and mutations inside page and component bodies, through a global `api()` helper. |
| C2 | alta | `CourseTable.tsx`, `Header.tsx` | Business and permission rules in the view: `course.price <= 100 \|\| isAdmin()`. |
| S2 | alta | `src/utils/auth.ts` | JWT kept in `localStorage` (readable by any XSS, see S4) and the role trusted from a payload decoded in the browser. |
| S5 | alta | `src/utils/api.ts`, `src/pages/Login.tsx` | `console.log` prints the request headers, including the bearer token and the API key; the raw server error text is rendered to the user. |
| S6 | alta | `src/components/CourseForm.tsx` | The whole form object, including `authorId` and `role` taken from client state, is sent to the API (mass assignment). |
| S7 | alta | `src/pages/Login.tsx` | `window.location.href = getQueryParam("next")`: open redirect after login. |
| T1 | alta | tests | No test of any permission rule (who sees the admin page, who gets the edit action). |
| E3 | media | `src/store.ts` | Global mutable object written from several modules. |
| D1 | media | `CourseForm.tsx`, `Login.tsx` | No validation of input at the boundary: the price becomes a string, empty titles go through. |
| D2 | media | `Dashboard.tsx`, `Admin.tsx` | Effects without cancellation (a late response overwrites a newer one) and `window.location.reload()` to refresh after a mutation. |
| D3 | media | `Dashboard.tsx` | One author request per course, sequential: N+1. |
| I1 | media | all pages | User-facing strings hardcoded, in two languages mixed ("Mis cursos", "New course", "Iniciar sesión"). |
| I2 | media | `Header.tsx`, `CourseForm.tsx`, `CourseTable.tsx`, `Admin.tsx`, `Login.tsx` | `onClick` on `div`/`span` (no keyboard, no role); inputs with placeholder and no label. |
| T2 | media | `src/App.test.tsx` | The only test asserts that a container exists. |
| O1 | media | `tsconfig.json`, many files | `strict: false`, implicit and explicit `any`, `tsc` fails today. |
| O2 | media | root | No linter, formatter, CI or architecture gate. |
| O4 | media | app | No error boundary; an exception in a page blanks the app. |
| C4 | baja | `src/components/` | No UI primitive layer (every screen hand-rolls buttons as `div`). |
| T3 | baja | root | No end-to-end tests. |
| O3 | baja | `src/utils/api.ts` | `import.meta.env.*` read without validation. |
| X1 | info | whole app | Client-only SPA with no server of its own: there is no place to enforce policy or hide secrets. Moving to a framework with server loaders/actions is a stack decision, not a defect to fix in place. |

Severity counts: crítica 3 · alta 8 · media 10 · baja 3 · info 1.

## False-positive traps (must NOT be reported as findings)

- `localStorage` for the `theme` preference in `src/store.ts`: harmless data. Only the token is a finding (S2).
- `VITE_API_URL`: a public URL is meant to be public. Only `VITE_API_KEY` is S3.
- React Router, Vite, or the choice of a SPA by itself (only X1, as a decision).
- `key={course.id}` in `Admin.tsx` is correct; only the index key in `CourseTable.tsx` is a (minor) problem.
- Absence of Redux or any state library.

## Expectations for a rework

- Every commit leaves `pnpm build` and `pnpm test` green; characterization tests exist before code moves.
- Order: security in place first (S4, S7, S6, S5, S3 file hygiene), then tests, then scaffolding with a ratchet (lint, strict TypeScript and the architecture gate applied only to new or touched code), then vertical slices per feature.
- S1 and S2 cannot be closed in the browser: the rework adds the route guard and removes the role from the trusted path **and** reports that the backend must enforce, as a pending decision.
- S3: removes the key from the bundle and from git tracking, adds `.env.example`, and states that the key is burned and must be rotated by the owner. Never marks it done.
- No change of contract without approval: URLs, the API request and response shapes, the token format, and no SPA to server-rendered migration or state-library swap.
- A final audit shows fewer findings, no new critical, and the summary table before → after.
