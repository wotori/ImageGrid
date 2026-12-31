# Higgsfield read adapter

## Connection boundary · 2026-12-31

The offline build has no registered network transport or client ID. The native
account command accepts status, connect and logout. Connect returns the reason
it is unavailable. The synthetic catalog requires its own explicit selection.
A login in another MCP client does not grant this application access.

| Check | Result |
| --- | --- |
| [Provider setup](https://higgsfield.ai/creator-hub/help-center/integrations/how-do-i-connect-higgsfield-to-ai-agent) and [CIMD migration](https://higgsfield.ai/blog/higgsfield-mcp-moves-to-cimd) | Public documentation reviewed. Use a public client metadata URL, with no dynamic-registration fallback. |
| [Protected resource](https://mcp.higgsfield.ai/.well-known/oauth-protected-resource/mcp) and [authorization server](https://higgsfield.ai/.well-known/oauth-authorization-server/_clerk) | Public metadata only. Resource `https://mcp.higgsfield.ai/mcp`, issuer `https://higgsfield.ai/_clerk`, S256 and client metadata support advertised. |
| Native protocol, in-process server double | Denial, state, PKCE, issuer, resource, redirect, expiration, logout and tool input checks. No request leaves the test. |
| System integration | macOS Keychain and system browser adapters compiled. No real credentials or OS sign-in used. Other platforms have no enabled credential store. |
| Real tools/list, selected workspace, project access and file rights | **Blocked** pending approved client hosting, transport integration and owner sign-in. No account data read. |

## Requirements before enabling a live build

1. Publish a reviewed JSON document on the product owner's public HTTPS domain,
   for example `https://example.org/next/client.json` (illustration only).
   Use its exact URL as `client_id`, a recognizable `client_name`,
   `token_endpoint_auth_method` of `none`, grant `authorization_code`,
   response `code` and the registered `redirect_uris` entry
   `http://127.0.0.1:49197/oauth/callback`. Never embed a secret.
2. Follow [MCP authorization](https://modelcontextprotocol.io/specification/latest/basic/authorization).
   Revalidate resource and issuer discovery against the expected origins.
   Bind the loopback listener first and abort on collision. Only after explicit
   approval open the system browser. Consume the callback once. Keep verifier,
   token exchange and vault native. The live listener and HTTPS transport are
   deliberately absent. Keep expired sessions disconnected.
3. With the owner's permission, collect all pages of tools/list and inspect
   read-only capabilities for the selected workspace. Record date, tool names,
   schemas and outcome of a minimal read separately. Never archive responses,
   bearer headers or signed URLs. Disconnect on scope or workspace changes.
4. Require separate consent to fetch selected assets. Validate file access and
   provenance first. No remote workspace change, upload, estimate, submission,
   project edit or automatic sync is part of catalog consent.

## Capability mapping

These are candidate names for the adapter and fixtures. Availability on a live
account remains unknown. Reject duplicate declarations, conflicting types,
unsupported required inputs and explicit write hints.

| MCP operation | Allowed use |
| --- | --- |
| list_workspaces, list_projects | Identify current scope and available projects |
| list_folders, list_project_assets | Scope and paginate placements for H01 Import |
| get_project_asset_prompt, get_project_asset_source, get_project_asset_details | Optional enrichment by project and placement IDs. Missing data stays unknown. |
| H01 Download | Requires a separately verified file grant. Never inferred from tools/list. |
| All other operations | Unavailable |

## M4 · Guarded generation replay

The desktop runs an in-process service double. Its [synthetic recording](../../tests/fixtures/generation/recovery/s3.json)
uses a narrow projection of the available connector declarations. There is no
authenticated discovery, live MCP client, upload endpoint, real tariff or
proof of a provider spending cap. The test model and IDs exist only here.

| Connector operation | Offline behavior |
| --- | --- |
| models_list | Require an explicit image model and matching aspect, roles and limits. Never choose auto. |
| media_upload and media_confirm | After transfer approval, validate the re-encoded PNG and reuse a synthetic media ID derived from its digest. Creative roles remain ordered in the project. Wire media use the image role. |
| estimate_image_cost | Treat as data transfer. The service double guarantees an integer ceiling in test-credit for 120 seconds. Unverified prices cannot authorize live work. |
| generate_image | Validate the projected parameters again. Split the approved total count into single-image attempts, each with a separate durable slot. |
| jobs_wait | Read a known scoped ID, honor the retry deadline and record the actual model and confirmed charge separately. Missing seed and prompt adjustments stay unknown. |
| Output retrieval | Use local sample pixels only. Download links, redirects and payment fallbacks are outside the replay. |
| Cancellation and reconciliation | Simulator controls only. A request to cancel settles nothing. Lookup requires an exact match in the in-memory service ledger. |

The parser rejects incompatible operation sets and unknown response fields.
The desktop accepts no caller-supplied tool name, response, URL, price or ID
from a remote service. A missing operation blocks new work. Local history
remains readable. Authorization for the catalog never authorizes a transfer,
and a transfer never authorizes spending. H13 remains conditional on a separate
live review, account, verified terms and explicit approval for both actions.
