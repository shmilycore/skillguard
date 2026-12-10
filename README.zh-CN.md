# skillguard

**Agent Skill（`SKILL.md` 技能包）安全与质量审计工具。**

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.74%2B-orange.svg)](https://www.rust-lang.org/)
[![Zero runtime dependencies](https://img.shields.io/badge/runtime%20dependencies-0-brightgreen.svg)](Cargo.toml)

> English documentation: **[README.md](README.md)**.

2026 年 Agent Skills 生态爆发——`SKILL.md` 格式被 Claude Code、Codex CLI、Cursor、Gemini CLI、WorkBuddy 等 70+ 智能体支持。与之一起到来的还有三类问题：

- 2026 年针对公开技能仓库的大规模审计发现，**约 3% 的技能存在凭据泄漏**；其中 **约 76% 只有同时阅读"自然语言描述"和"代码"才能发现**（跨模态问题）。
- 技能文本会被智能体当作**可信指令**加载。一句隐藏的 "ignore previous instructions…" 就能把技能变成攻击载体。
- 传统密钥扫描器（gitleaks、trufflehog）只看代码，不理解 `allowed-tools`、技能描述、"本技能只读"这类承诺。

`skillguard` 是一个**本地运行、零依赖**的命令行工具，专门补上这个缺口。

---

## 能查什么

| 规则 | 类别 | 级别 | 检测内容 |
|------|------|------|----------|
| `SGR001` | 规范 | critical | 缺少 `SKILL.md` |
| `SGR002` | 规范 | high | YAML frontmatter 缺失或损坏 |
| `SGR003` | 规范 | high | 缺少 `name` / `description` 必填字段 |
| `SGR004` | 规范 | medium | description 过短或为占位文本 |
| `SGR005` | 规范 | low | `name` 与目录名不一致 |
| `SGR006` | 规范 | medium | 指令正文几乎为空 |
| `SEC001` | 安全 | critical | 硬编码凭据（AWS / GitHub / Slack / OpenAI 系 / Stripe / JWT / 私钥 / 数据库连接串 / 通用口令） |
| `SEC002` | 安全 | high | 提交了 `.env` 文件 |
| `SEC003` | 安全 | high | 危险命令（`rm -rf /`、`curl \| sh`、反弹 shell、fork 炸弹、写裸盘、`chmod 777` 等） |
| `SEC004` | 安全 | medium | 未锁定版本的远程安装（`pip install foo`） |
| `SEC005` | 安全 | high | Prompt 注入模式（覆盖指令、"别告诉用户"、伪装 system、数据外传、已知外传端点、越狱标记） |
| `SEC006` | 安全 | medium | 隐藏字符 / 双向控制符（零宽字符、RTL 覆盖） |
| `SEC007` | 安全 | low | 拉丁字母 + 西里尔/希腊同形字伪装 |
| `CON001` | 一致性 | medium | `allowed-tools` 与正文实际使用的工具不一致 |
| `CON002` | 一致性 | high | 自称"只读"却执行破坏性操作 |
| `CON003` | 一致性 | low | 一个技能塞进多个不相关领域 |

`CON001` / `CON002` 是**跨模态**检查——对比技能的"自然语言契约"和"实际实现"，正是纯密钥扫描器漏掉的那一类。

## 安装

**单个静态二进制，零运行时依赖**——不需要 Python，不需要 pip，下载即用。

```bash
# 从 GitHub Releases 下载预编译二进制（Windows / macOS / Linux）
# https://github.com/shmilycore/skillguard/releases

# 或从源码构建（需要 Rust 1.74+）
cargo install --path .
skillguard scan path/to/skill

# 或者直接构建并运行
cargo build --release
./target/release/skillguard scan path/to/skill
```

## 快速上手

```bash
# 扫描单个技能
skillguard scan ./my-skill

# 扫描整棵技能树（例如智能体的技能目录）
skillguard scan ~/.claude/skills

# 输出 JSON 报告
skillguard scan ./my-skill --format json -o report.json

# CI 门禁：默认 medium 及以上就失败
skillguard scan ./skills --fail-on medium

# 查看全部规则
skillguard rules
```

退出码：`0` 通过（或 `--fail-on none`）、`1` 存在达到阈值的发现、`2` 参数错误。

## 评分规则

每个技能从 **100** 分起扣：

| 级别 | 扣分 |
|------|------|
| critical | −25 |
| high | −12 |
| medium | −6 |
| low | −2 |
| info | 0 |

等级：`A` ≥ 90，`B` ≥ 80，`C` ≥ 70，`D` ≥ 60，`F` < 60。缺少 `SKILL.md` 直接 `F`。

## 设计取舍

- **本地优先**：不出网、无遥测、无 LLM 调用，同一输入永远同一结果，可安全进 CI。
- **输出脱敏**：命中的密钥在终端和报告里都会被打码。
- **占位符感知**：`example`、`changeme`、`must-not-leak`、`${ENV}` 等不会误报；`tests/`、`fixtures/` 目录里的通用口令会降级为 `low`（真正的密钥形态仍按原级别报告）。
- **中文友好**：中英混排（如 `Y2K千禧风`）**不会**被误判为同形字攻击；文件开头的 UTF-8 BOM 不算"隐藏字符"。
- **规则隔离**：单条规则崩溃只记一条 `info`，不会中断整个扫描。

## 一个合格的技能应当

1. 有 `SKILL.md`，frontmatter 含 `name` 与有信息量的 `description`；
2. 不硬编码任何密钥，从环境变量读取；
3. 不包含破坏性命令或 `curl | sh` 类管道执行；
4. 不包含覆盖指令、隐瞒用户、外传数据之类的语言（脚本里也不能有）；
5. `allowed-tools`（如有）与正文实际使用一致；
6. 行为与描述一致（自称只读就不删用户数据）。

## 开发与测试

```bash
git clone https://github.com/shmilycore/skillguard
cd skillguard
cargo test          # 单元 + 集成测试
cargo clippy        # 代码检查
cargo fmt --check   # 格式检查
sh scripts/ci.sh    # 本地完整 CI（推送前必跑）
```

测试覆盖 frontmatter 解析、每一类规则、评分、三种报告格式和 CLI 退出码。`tests/fixtures/` 下的样例技能：

| 样例 | 作用 |
|------|------|
| `clean-skill` | 必须 **0 发现**、100 分 |
| `leaky-skill` | AWS/GitHub/数据库凭据、私钥、`curl \| bash`、`rm -rf /` |
| `injection-skill` | 覆盖指令、隐瞒用户、外传 URL、零宽字符 |
| `messy-skill` | description 过短、name 不一致、谎称只读、工具声明不一致 |

## 项目结构

```
skillguard/
├── src/
│   ├── main.rs            # 程序入口
│   ├── cli.rs             # 命令行解析、退出码
│   ├── scanner.rs         # 发现技能、评分、调度
│   ├── report.rs          # text / json / markdown 报告
│   ├── frontmatter.rs     # frontmatter 解析（内置）
│   ├── models.rs          # 数据模型
│   └── rules/             # SGR / SEC / CON 规则族
├── tests/                 # 集成测试 + fixtures
├── examples/              # 故意有问题的演示技能
├── scripts/ci.sh          # 本地 CI 脚本
├── README.md / README.zh-CN.md
├── CHANGELOG.md / CONTRIBUTING.md / SECURITY.md
└── LICENSE
```

## 已知局限

- 仅做静态分析，不能证明密钥不会在运行时被派生，也不能沙箱执行技能。
- Prompt 注入检测基于模式匹配，新颖的人工社工话术仍可能漏过——把 `skillguard` 当门禁，而不是保险箱。
- `SEC001` 刻意偏向"宁可漏报、不要吵人"；刻意编码过的密钥仍需人工复核。

## 路线图

- [ ] SARIF 输出，接入 GitHub code scanning
- [ ] `skillguard init` 新技能脚手架
- [ ] `.skillguard.toml` 项目级配置与白名单
- [ ] 可选的高熵字符串检测

## 许可证

[MIT](LICENSE)。与 Anthropic、OpenAI 及任何智能体厂商无关。"Agent Skills" / "SKILL.md" 指社区开放格式。
