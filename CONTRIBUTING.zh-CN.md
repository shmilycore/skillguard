# 为 skillguard 做贡献

感谢你愿意让 Agent Skills 的发布变得更安全。

> English version: **[CONTRIBUTING.md](CONTRIBUTING.md)**

## 基本规则

- 提交贡献即表示你同意贡献内容以 [MIT 许可证](LICENSE) 授权。
- 不要提交从其他项目复制的代码，除非其许可证与 MIT 兼容且你明确说明。
- 永远不要提交真实凭据，哪怕"临时"也不行。测试 fixture 必须使用一眼可辨的假值。
- 保持工具**运行时零依赖**。编译期 crate 没问题（`regex`、`encoding_rs`），任何用户需要随二进制一起安装的东西不行。

## 开发环境

```bash
git clone https://github.com/shmilycore/skillguard
cd skillguard
cargo test          # 单元 + 集成测试
```

需要 Rust 1.74+（[rustup](https://rustup.rs/)）。

## 推送前先本地跑 CI

**推送前务必跑完整 CI 套件。** 与 GitHub Actions 执行的检查相同：

```bash
sh scripts/ci.sh
```

它会运行 `cargo fmt --check`、`cargo clippy -- -D warnings`、`cargo test`、发布构建，以及针对 fixture 的 CLI 冒烟测试。

想自动化的话，安装自带的 pre-push 钩子一次即可：

```bash
git config core.hooksPath .githooks
```

之后每次 `git push` 都会先跑 `scripts/ci.sh`，任何失败都会拒绝推送。紧急情况可以用 `git push --no-verify` 绕过，但请不要这样做。

## 添加规则

1. 选对 `src/rules/` 下的模块：
   - `structure.rs` —— 技能打包 / `SKILL.md` 形态
   - `secrets.rs` —— 凭据泄漏
   - `dangerous.rs` —— 危险命令
   - `injection.rs` —— 提示注入与混淆
   - `consistency.rs` —— 描述与实现不一致
2. 添加检查函数和 `RuleDef` 条目，包含唯一 id（`SGRxxx` / `SECxxx` / `CONxxx`）、严重度、一行 `description` 和可操作的 `remediation`。
3. 在该模块的 `rules()` 函数中注册。
4. 在 `tests/port_parity.rs` 中添加测试，最好**同时**包含正向命中和误报防护。
5. 在 `README.md` 和 `README.zh-CN.md` 的规则表中记录该规则。
6. 在 `CHANGELOG.md` **和** `CHANGELOG.zh-CN.md` 的 `## [Unreleased]` 下各加一条。

规则必须是确定性的，且不得进行网络 I/O。

## 报告误报

开 issue 时请附上：

- `skillguard` 版本（`skillguard version`）
- 能复现该问题的最小代码片段（先脱敏任何真实密钥！）
- 你认为它是误报的理由

## 拉取请求

- 保持 PR 聚焦：能做的话，一个 PR 只含一条规则、一个修复或一处文档变更。
- **推送前所有 CI 检查必须通过**：`sh scripts/ci.sh`。
- **每次推送都要检查描述文件。** 任何变更后，逐一过一遍 `README.md`、`README.zh-CN.md`、`CHANGELOG.md`、`CHANGELOG.zh-CN.md`、`CONTRIBUTING.md`、`CONTRIBUTING.zh-CN.md`、`SECURITY.md`、`SECURITY.zh-CN.md` 和仓库 About 描述，把受影响的内容（版本号、用法、功能清单、示例输出）更新到位。绝不留下过时内容。
- 新行为需要新测试。
- 遵循现有代码风格（`cargo fmt`、无 clippy 警告、不引入新的运行时依赖）。

## 发布检查单（维护者）

1. **逐一测试每个文件。** 把上次发布以来动过的每个文件（代码、文档、配置、资源）过一遍，确认正确且最新——没有未经验证的文件可以发布。然后跑完整套件（`sh scripts/ci.sh`，全部测试绿）。
2. 更新 `CHANGELOG.md` 和 `CHANGELOG.zh-CN.md`，提升 `Cargo.toml` 的 `version`；重新检查上面列出的每一份描述文件。
3. 确保 CI 在矩阵内所有平台全绿。
4. 打 tag `vX.Y.Z` 并发布 GitHub Release（`Release binaries` 工作流会自动挂载独立可执行文件）。
