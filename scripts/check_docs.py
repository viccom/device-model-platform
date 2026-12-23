#!/usr/bin/env python3
"""文档体系校验（沿用 rs-iot 的文档宪法，本仓精简实现）。

规则见 docs/conventions/documentation.md。校验项：
1. docs/ 全部文档（索引除外）必有头部状态块；designs/decisions 状态词受控；
2. implemented/partially-implemented 必填实施+代码；partially 必列遗留；
3. 六域文档必须在 docs/README.md 有独立索引行；designs/decisions 状态标记对齐；
4. 相对链接目标存在；
5. 反引号内 src|tests|crates 路径真实存在（计划稿标注「计划新增/拟建」豁免）。
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOCS = ROOT / "docs"

STATUSES = (
    "implemented",
    "partially-implemented",
    "accepted",
    "in-review",
    "draft",
    "superseded",
)
STATUS_MARK = {
    "implemented": "已实施",
    "partially-implemented": "部分实施",
    "accepted": "待实施",
    "in-review": "评审中",
    "draft": "讨论中",
    "superseded": "已被取代",
}
INDEXED_DIRS = ("designs", "decisions", "guides", "reference", "ops")

STATUS_RE = re.compile(r"^> ?\*\*状态\*\*[：:]\s*(.+?)\s*$", re.M)
LINK_RE = re.compile(r"\[[^\]]*\]\(([^)]+)\)")
CODE_PATH_RE = re.compile(r"`((?:src|tests|crates)/[^`\s]+)`")

errors: list[str] = []


def err(message: str) -> None:
    errors.append(message)


def iter_docs():
    for path in sorted(DOCS.rglob("*.md")):
        if path == DOCS / "README.md":
            continue
        yield path


def check_status_block(path: Path, text: str) -> str | None:
    rel = path.relative_to(ROOT).as_posix()
    match = STATUS_RE.search(text)
    if not match:
        err(f"{rel}: 缺少头部状态块（`> **状态**：…`）")
        return None
    state = match.group(1)
    if path.parent in (DOCS / "designs", DOCS / "decisions"):
        head = next((s for s in STATUSES if state.startswith(s)), None)
        if head is None:
            err(f"{rel}: 状态 '{state}' 不在受控集合 {STATUSES}")
            return None
        return head
    return state


def check_impl_block(path: Path, text: str, state: str) -> None:
    rel = path.relative_to(ROOT).as_posix()
    if state not in ("implemented", "partially-implemented"):
        return
    if "**实施**" not in text:
        err(f"{rel}: 状态 {state} 必填 `**实施**` 字段")
    if "**代码**" not in text:
        err(f"{rel}: 状态 {state} 必填 `**代码**` 字段")
    if state == "partially-implemented" and "**遗留**" not in text:
        err(f"{rel}: 部分实施必列 **遗留**")


def check_index(path: Path, state: str) -> None:
    rel = path.relative_to(ROOT).as_posix()
    if path.parent.name not in INDEXED_DIRS:
        return
    index = (DOCS / "README.md").read_text(encoding="utf-8")
    key = f"]({path.parent.name}/{path.name})"
    row = next(
        (
            line
            for line in index.splitlines()
            if line.lstrip().startswith(("| [", "- [")) and key in line
        ),
        None,
    )
    if row is None:
        err(f"{rel}: 未在 docs/README.md 的独立索引行登记")
        return
    mark = STATUS_MARK.get(state)
    if mark and mark not in row:
        err(f"{rel}: 索引状态与头部 '{state}' 不一致（应含『{mark}』）")


def check_links(path: Path, text: str) -> None:
    rel = path.relative_to(ROOT).as_posix()
    for target in LINK_RE.findall(text):
        if target.startswith(("http://", "https://", "#", "mailto:")):
            continue
        clean = target.split("#", 1)[0]
        if not clean:
            continue
        if not (path.parent / clean).resolve().exists():
            err(f"{rel}: 相对链接目标不存在 `{target}`")


def check_code_paths(path: Path, text: str) -> None:
    rel = path.relative_to(ROOT).as_posix()
    for match in CODE_PATH_RE.finditer(text):
        raw = match.group(1).rstrip(".,;:，。；：")
        line_start = text.rfind("\n", 0, match.start()) + 1
        line_end = text.find("\n", match.end())
        line = text[line_start : line_end if line_end != -1 else len(text)]
        if re.search(r"已删除|已退役|已移除|计划新增|拟建|拟新增|candidate", line):
            continue
        if not (ROOT / raw).exists():
            err(f"{rel}: 引用不存在的代码路径 `{raw}`")


def main() -> int:
    for path in iter_docs():
        text = path.read_text(encoding="utf-8")
        state = check_status_block(path, text)
        if state is None:
            continue
        check_impl_block(path, text, state)
        check_index(path, state)
        check_links(path, text)
        check_code_paths(path, text)
    if errors:
        print("docs check: FAILED")
        for message in errors:
            print(f"  - {message}")
        return 1
    count = sum(1 for _ in DOCS.rglob("*.md"))
    print(f"docs check: OK（{count} 个 md，状态块/实施块/索引/链接/代码路径全部通过）")
    return 0


if __name__ == "__main__":
    sys.exit(main())

