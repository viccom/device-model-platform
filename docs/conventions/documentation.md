# 文档管理规范（device-model-platform）

> **状态**：有效（沿用 rs-iot 文档宪法；本仓差异与校验项以本文为准）

## 1. 沿用什么

六类分域（guides / reference / conventions / decisions / designs / ops）、日期前缀命名、头部状态块与实施块、`docs/README.md` 唯一索引、相对链接、归档即 `git rm`——全部沿用 rs-iot 仓库 `docs/conventions/documentation.md` 的纪律，不复制其全文。

## 2. 本仓差异

- 规模小，暂不设 `ops/`、`guides/`、`reference/`；需要时按同一规范补建并登记索引。
- **跨仓引用用文字不用链接**：引用 rs-iot 或其它兄弟仓库时写「rs-iot 仓库 `docs/...`」，不写相对路径链接（兄弟仓在 GitHub 上不存在，链接必死）。
- 校验脚本是本仓的精简实现（`scripts/check_docs.py`），规则与 rs-iot 同源但去掉其历史特例。

## 3. 状态块

designs / decisions 用完整块：

```markdown
> **状态**：implemented / partially-implemented / accepted / in-review / draft / superseded（+ 一句话说明）
> **日期**：YYYY-MM-DD
> **实施**：YYYY-MM-DD `commit` 说明；未实施写"未开始"
> **代码**：落地代码位置
> **测试**：测试位置
> **遗留**：未实施部分；全部实施写"无"
```

活文档（conventions 等）用简块：`> **状态**：有效`。

| 状态 | 含义 | 实施块要求 |
|---|---|---|
| `draft` | 起草/讨论中 | 实施写"未开始" |
| `in-review` | 待评审 | 同上 |
| `accepted` | 定稿待实施 | 同上 + 遗留写"全部（…）" |
| `partially-implemented` | 部分落地 | 必填实施/代码 + 遗留列明未实施部分 |
| `implemented` | 已全部落地 | 必填实施/代码；遗留写"无" |
| `superseded` | 被取代 | 必填 `> **取代者**：` 指针 |

## 4. 索引义务

`docs/README.md` 是唯一索引：每篇 designs / decisions 文档必须有**独立索引行**（表格行以文件名链接单元格开头），且状态标记与头部一致。

## 5. 校验

`just docs`（= `python3 scripts/check_docs.py`）校验：状态块、实施块、索引登记与状态对齐、相对链接、反引号内代码路径存在性（计划稿标注「计划新增 / 拟建」豁免）。

