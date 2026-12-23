# device-model-platform 本地质量门禁（背压优先：CI 不可达时的真实拦截层）
# 沿用 rs-iot 的纪律：cargo 一律 -j 2（本机内存约束），改文档必跑 docs。

set shell := ["bash", "-c"]

default:
    @just check

[group('quality')]
check: fmt docs lint test
    @echo "✅ device-model-platform 本地门禁全过"

[group('quality')]
fmt:
    cargo fmt --all --check

# 文档宪法：状态块/实施块/索引/链接/代码路径（docs/conventions/documentation.md）
[group('quality')]
docs:
    python3 scripts/check_docs.py

[group('quality')]
lint:
    cargo clippy -j 2 --workspace --all-targets -- -D warnings

[group('quality')]
test:
    cargo test -j 2 --workspace

# PostgreSQL 可选集成测试（默认门禁只跑 SQLite）。要求 DMP_TEST_PG_URL 指向专用测试库。
[group('quality')]
test-pg:
    @test -n "$$DMP_TEST_PG_URL" || { echo "DMP_TEST_PG_URL is not set"; exit 1; }
    cargo test -j 2 --test pg_smoke -- --ignored --test-threads=1

# 管理前端（Vue 3 + Vite）：先执行 `pnpm --dir frontend install --frozen-lockfile`。
[group('frontend')]
frontend-check:
    pnpm --dir frontend lint
    pnpm --dir frontend typecheck
    pnpm --dir frontend test
    pnpm --dir frontend build

[group('frontend')]
frontend-e2e:
    pnpm --dir frontend e2e

