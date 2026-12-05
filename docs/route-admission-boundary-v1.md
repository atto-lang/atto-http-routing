# HTTP route admission and dispatch (draft)

Router owns route matching and handler binding; server owns sockets, connection/stream quotas and overload responses. Do not introduce a second HTTP server. Coordinate with [Java bounded HTTP handler #642](https://github.com/atto-lang/atto-source.java/pull/642), [native HTTP context #549](https://github.com/atto-lang/atto-source.llvm/pull/549) and existing [HTTP benchmark negative paths #6](https://github.com/atto-lang/atto-restful-server-perf-benchmarks/issues/6).

Build immutable route snapshots off the request hot path and publish atomically. A request retains one snapshot until completion; no route mutation mid-dispatch. Distinguish 404, 405 (including Allow), invalid path and admission rejection; route decoding once using current canonical routing rules. Release request ownership exactly once on disconnect, failure or normal response. Never cache tenant-specific credentials or request bodies in a shared route snapshot.

Acceptance: stable dispatch during snapshot swap; deterministic route precedence and encoded-path handling using existing rules; overload before handler invocation; cancelled request releases snapshot; HTTP/2 stream concurrency does not imply connection concurrency. Compare allocation/copy counts and p99 on equivalent routes. This is a proposed acceptance extension, not a changed routing implementation.
