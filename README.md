> **AI agent instructions (organization-wide):** Before working on code, issues, or pull requests, read and follow the [organization `AGENTS.md`](https://github.com/atto-lang/.github/blob/main/AGENTS.md), including its **merge-first stealth-development policy**. Honor any repository-local `AGENTS.md`, explicit holds, and GitHub-enforced rules.

# atto-http-routing

Reusable HTTP routing abstractions and request dispatch for AttoLang applications.

## Naming migration and language authority

This repository is maintained at [atto-lang/atto-http-routing](https://github.com/atto-lang/atto-http-routing); use `https://github.com/atto-lang/atto-http-routing.git` for Git remotes and canonical `.atto` source examples. The normative language contract is [atto-spec](https://github.com/atto-lang/atto-spec), with executable guest evidence tracked by [atto-platform-conformance](https://github.com/atto-lang/atto-platform-conformance). Follow current ownership, borrowing, effects, actor, and syntax rules there; do not infer implemented features from a README or unexecuted CI.

## Responsibilities

Routing semantics, handler integration, HTTP actor compatibility, and request lifecycle.

## Design guidelines

- Keep application-facing contracts separate from hosted Atto services.
- Explicitly specify error, cancellation, concurrency, and resource-lifecycle behavior where applicable.
- Document supported compiler backends, host restrictions, wire formats, and compatibility constraints.

## Package use

Declare the local package as a dependency in the consuming application's `.atto.pkg.toml`.

```toml
[dependencies]
"@atto-lang.http.routing" = { path = "dependencies/http-routing" }
```

Import the router's public module through its declared package export.

```atto
import module http_routing from pkg "@atto-lang.http.routing/routing";
```

A builder is a stable writable owner. Declare it with `val builder = http_routing.builder();`, then register routes and build the immutable router. Local `val` is the current fixed-binding writable-owner spelling under the [December 14 spec amendment](https://github.com/atto-lang/atto-spec/blob/main/spec/27-implicit-const-and-const-mut.md).

The route matcher uses the core and allocator-enabled prelude (`Array`, `String`, `Option`, and `Result`). It needs no hosted socket, filesystem, process, or actor-service import. Passing a route pattern or a decision lends it, so you can use it again without writing `borrow!`. Each built router holds an immutable `Shared<RouterGenerationWitness>` identity, and each decision retains that same snapshot identity through `share!`. A new build creates a distinct identity even when its route contents are equal. The generation witness is private to the router package.

## Development and verification

Use the source tree and CI for verified build/test commands. Tests should cover positive cases, invalid inputs, lifecycle behavior, and cross-backend interoperability where relevant.

## Status

This README describes the project's intended role. It does not imply that the listed APIs or platforms are already implemented or supported.

## Related

- [AttoLang](https://github.com/atto-lang)
- [Language specification](https://github.com/atto-lang/atto-spec)
- [Platform conformance](https://github.com/atto-lang/atto-platform-conformance)

## Repository ownership and contribution routing

**Belongs here:** Reusable HTTP route matching/precedence, path decoding, method mismatch, handler integration and immutable route snapshots.

**Belongs elsewhere:** Full servers in atto-api-server.atto or atto-demo-restful-server; front/reverse proxy demos in their separate example repos; cloud ingress in atto-co.

**Security and portability boundary:** Reject ambiguous captures, traversal, malformed percent encodings and conflicting routes; protect borrow-only request views through asynchronous handler lifetimes.

AttoLang is the canonical project name; new source, examples and documentation use `.atto` and the `atto-lang` repository organization. This README defines scope, not feature readiness.

**Acceptance:** name exact source SHA/tree, runtime/toolchain, positive and negative checks and execution receipt before claiming support. Host-only tests and empty CI steps do not prove guest execution.

## Native HTTP adapter

Import `native_http` from [src/native_http.atto](src/native_http.atto) alongside
the router. Build a table once per listener. After the transport reads a
complete bounded header, call `native_http.dispatch(table, line)` with just
the request line. This middleware accepts GET and POST over HTTP/1.0 or
HTTP/1.1 and returns a matched decision or None. It handles a limited
ASCII path profile for local bodyless commands. It rejects query strings,
fragments, percent escapes, dot segments and empty segments outside the root.
Use the core router directly for other transport profiles.

Use `table.capture_one(decision, name)` and `native_http.integer(text, max)`
to validate a canonical decimal parameter before sending an actor message.
The caller owns the simulation state and the connection. Write the complete
`html(body)` or `json(body)` string once and close the connection. For SSE,
write `stream()` once, then `data(text)` per sample. The data encoder prefixes
each line so embedded newlines stay inside the same event.

Run [the adapter test](tests/native_dispatch.atto) with the LLVM checkout
and Clang 22 or later. A successful run prints zero.

```sh
mkdir -p target
sh "$LLVM_ROOT/scripts/compile-nominal-aot.sh" "$LLVM_ROOT/nominal-compiler/target/debug/atto-llvm" tests/native_dispatch.atto target/native
target/native
```
