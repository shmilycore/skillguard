# skillguard

<p align="center"><img src="assets/skillguard-256.png" width="96" alt="skillguard 图标"></p>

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

## 支持的技能形态

| 形态 | 审计方式 |
|------|----------|
| **SKILL.md 技能包**（`SKILL.md` 目录 + 脚本/资源） | 全量审计：结构 + 安全 + 一致性 |
| **独立可执行技能**（`.exe` `.dll` `.com` `.scr` `.jar`、原生 ELF / Mach-O 二进制、无扩展名 Linux 运行器） | 通过内置 strings（ASCII + UTF-16LE）做安全审计 |
| **独立脚本技能**（`.ps1` `.bat` `.cmd` `.sh` `.bash` `.py` `.js` `.rb` `.lua` 等） | 安全审计，保留真实行号 |

所有形态都覆盖安全检查：硬编码密钥/令牌、危险命令（`chmod 777`、`rm -rf /`、管道执行、反弹 shell）和提示注入模式。结构规则（frontmatter 质量）只针对 SKILL.md 技能包——可执行文件不会因为缺少 SKILL.md 被扣分。**技能包内部的二进制文件同样做 strings 扫描**（单文件上限 10 MB）。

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

**下载即用，什么都不用装** —— 不需要 Python、不需要 Rust、不需要 pip，每个平台一个独立可执行文件。

1. 从 [GitHub Releases](https://github.com/shmilycore/skillguard/releases/latest) 下载对应平台的文件：

   | 平台 | 文件 |
   |------|------|
   | Windows x64 | `skillguard-2.0.20.3.Beta-x86_64-windows.exe` |
   | Linux x64 / ARM64 | `skillguard-2.0.20.3.Beta-x86_64-linux` / `skillguard-2.0.20.3.Beta-aarch64-linux` |
   | macOS Intel / ARM64 | `skillguard-2.0.20.3.Beta-x86_64-macos` / `skillguard-2.0.20.3.Beta-aarch64-macos` |

   包名统一带版本号（如 `skillguard-2.0.2.0-…`），按需把版本号换成你要的版本。

2. 直接运行：

   ```powershell
   # Windows（PowerShell）—— 下载并扫描，一步到位
   iwr https://github.com/shmilycore/skillguard/releases/download/v2.0.20.3.Beta/skillguard-2.0.20.3.Beta-x86_64-windows.exe -OutFile skillguard.exe
   .\skillguard.exe scan path\to\skill
   ```

   ```bash
   # Linux / macOS
   curl -fsSL -o skillguard https://github.com/shmilycore/skillguard/releases/download/v2.0.20.3.Beta/skillguard-2.0.20.3.Beta-x86_64-linux
   chmod +x skillguard
   ./skillguard scan path/to/skill
   ```

或者直接**双击 `skillguard.exe`**（Windows / macOS / Linux）：打开原生应用窗口（中性不透明界面：侧边栏 + 红绿灯判定卡 + 可展开的问题列表，支持浅色 / 深色模式，内置 MiSans 字体）——拖入文件夹或技能文件（或粘贴 `github:owner/repo` 地址），点「开始扫描」，逐条查看问题，并可导出可离线打开的 HTML 报告。全程不碰终端。

<details>
<summary>Windows 弹出 SmartScreen 警告？</summary>

二进制尚未做代码签名，首次运行时 Microsoft Defender SmartScreen 可能提示
"Windows 已保护你的电脑"。点 **更多信息 → 仍要运行** 即可；或先解除下载标记：

```powershell
Unblock-File .\skillguard.exe
```

这是针对未签名程序的信誉提示，不代表文件有问题。彻底消除需要代码签名
（如 Azure Trusted Signing），但签名证书是持续性开销，零成本发行承担不起
——见下方路线图条目。

</details>

每个 Release 都附带 `.sha256` 校验文件。

<details>
<summary>从源码构建（贡献者；需要 Rust 1.74+）</summary>

```bash
cargo install --path .
skillguard scan path/to/skill
```

</details>

## 快速上手

```bash
# 扫描单个技能
skillguard scan ./my-skill

# 扫描整棵技能树（例如智能体的技能目录）
skillguard scan ~/.claude/skills

# 扫描远程仓库——浅克隆、扫描、即走（需要 git）
skillguard scan github:owner/repo
skillguard scan --url https://github.com/owner/repo

# 双击同款：生成带红绿灯判定的 HTML 报告并在浏览器打开
skillguard report ./my-skill

# 只看安全问题（隐藏 SGR005 这类质量规范噪音）
skillguard scan ./my-skill --focus security

# 装完记录指纹，之后随手体检"防变卦"
skillguard trust ./my-skill
skillguard check          # 只有"被改动过且出现新安全告警"才提醒

# 输出 JSON 报告
skillguard scan ./my-skill --format json -o report.json

# CI 门禁：默认 medium 及以上就失败
skillguard scan ./skills --fail-on medium

# 查看全部规则
skillguard rules
```

退出码：`0` 通过（或 `--fail-on none`）、`1` 存在达到阈值的发现、`2` 参数错误。
`skillguard check` 在"已信任技能被改动且引入新安全告警"时退出码为 `1`。

### 红绿灯判定与白话解释

每份报告顶部先给一句人话结论，不用懂安全术语：

| 判定 | 含义 |
|------|------|
| 🟢 没发现明显问题，可以安装 | 干净 |
| 🟡 有 N 个可疑点，建议看一眼第 X 条 | 有疑点但不危险 |
| 🔴 发现密钥/注入语句/危险命令，不建议安装 | 别装 |

每条问题还配一句白话解释（JSON 里是 `plain` 字段）：

```
CRITICAL SEC001  hard-coded AWS access key id …
        └ 人话: 这里写死了密钥或访问令牌——别人拿到这个文件就能直接用你的账号
```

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

## 落地 CI（存量项目必备）

三个能力让 `skillguard` 可以直接在**已有问题的老项目**上开门槛：

### baseline 基线——只拦新增问题

```bash
# 1. 把今天已存在的问题记进基线（退出码 0）
skillguard scan ./skills --update-baseline --baseline .skillguard-baseline.json

# 2. 提交基线文件，CI 里正常开门禁
skillguard scan ./skills --baseline .skillguard-baseline.json --fail-on medium
```

基线里的问题会照常展示并标注 `[baselined]`，但**不触发**退出码；只有新增问题
会 fail。指纹 = `rule_id + 文件 + 消息 + 代码片段` 的哈希（**刻意不含行号**，
在上方插入代码不会让基线失效）。

### `.skillguard.toml`——按项目覆盖策略

从扫描目标向上自动发现（`--config` 指定路径，`--no-config` 关闭）：

```toml
fail_on = "high"                                  # CLI --fail-on 优先
baseline = ".skillguard-baseline.json"            # 自动启用基线
ignore_rules = ["SGR005", "CON003"]               # 本项目忽略的规则
exclude = ["vendor/**", "docs/**"]                # 与 --exclude 合并

[severity]                                        # 按规则覆盖严重级
SEC003 = "critical"
SGR004 = "low"
```

严重级覆盖同时影响评分、扣分和 `--fail-on` 门禁——升到 `critical` 即拦截，
降到 `low` 即仅提示。

### 自定义规则——不改 Rust 代码即可扩展

往 `.skillguard/rules/` 丢一个 TOML：

```toml
# .skillguard/rules/org-policy.toml
[[rule]]
id = "CUS001"                     # 不得与 SGR/SEC/CON 内置 ID 冲突
title = "Banned flag"
description = "the --no-check flag disables safety checks"
remediation = "Drop --no-check from the command line."
severity = "high"                 # info|low|medium|high|critical（默认 medium）
pattern = "--no-check\\b"          # 任意 regex 语法
suffixes = [".sh", ".py", ".md"]   # 可选：只扫这些后缀（默认全部文本文件）
```

自定义规则与内置规则走完全相同的管道——同样的报告、评分和基线指纹。
`skillguard rules --path .` 可以把它们和内置规则一起列出来。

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

- [x] `.skillguard.toml` 项目级配置与白名单
- [x] 外部规则插件（`.skillguard/rules/*.toml`）
- [x] baseline 基线文件（`--update-baseline`）
- [x] 下载即用的 Release 二进制 + 双击 HTML 报告
- [x] 远程仓库扫描（`scan github:owner/repo` / `--url`）
- [x] 红绿灯判定 + 白话解释
- [x] `--focus security`（个人使用默认隐藏质量类规则）
- [x] `skillguard trust` / `check` 防变卦体检
- [ ] ~~代码签名（消除 Windows SmartScreen 警告）~~ —— 已搁置：签名证书是持续性开销，零成本发行承担不起
- [ ] SARIF 输出，接入 GitHub code scanning
- [ ] `skillguard init` 新技能脚手架
- [ ] 可选的高熵字符串检测

## 许可证

[MIT](LICENSE)。与 Anthropic、OpenAI 及任何智能体厂商无关。"Agent Skills" / "SKILL.md" 指社区开放格式。

## 致谢

- 界面字体：MiSans（常规体 / 粗体，小米）——原样嵌入，依《MiSans 字体知识产权许可协议》授权，见 [assets/fonts/LICENSE.txt](assets/fonts/LICENSE.txt)。
- 开放的 Agent Skills / `SKILL.md` 规范及其众多实现。
- 2026 年关于 LLM 智能体技能凭据泄漏的研究，促成了跨模态检查。
