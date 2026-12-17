---
title: API reference
description: A realistic reference page showing consistent structure, tables and code samples.
---

The example API lets you list and publish documentation pages.

## Authentication

All requests use a bearer token.

```bash
curl -H "Authorization: Bearer $TOKEN" \
  "https://api.example.com/v1/projects"
```

```typescript
const response = await fetch("https://api.example.com/v1/projects", {
  headers: { Authorization: `Bearer ${token}` },
});
if (!response.ok) throw new Error(`HTTP ${response.status}`);
```

## Publish a page

:::tabs
:::tab title="cURL"
```bash
curl -X POST "https://api.example.com/v1/pages" \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"title":"Getting started","slug":"getting-started"}'
```
:::
:::tab title="JSON"
```json
{
  "title": "Getting started",
  "slug": "getting-started",
  "draft": false
}
```
:::
:::

## Responses

| Status | Meaning |
|---:|---|
| `201` | Page created |
| `401` | Missing or invalid token |
| `422` | Validation failed; inspect `errors[]` |

:::note title="Consistency"
Error responses share one envelope:
`{ "error": { "code": "invalid_request", "message": "..." } }`.
:::

## Rates and limits

- 120 requests per minute per token
- 10 MiB maximum request size
- Pagination uses opaque cursors; never construct them yourself
