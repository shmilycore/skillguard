# 更新日志

本项目所有 notable changes 都会记录在本文件中。

格式基于 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，
并遵循 [语义化版本](https://semver.org/lang/zh-CN/)。

每个发布包（二进制资产）的文件名都带版本号，
例如 `skillguard-2.0.20.2.Beta-x86_64-windows.exe`；历史发布已回溯改名。

> English version: **[CHANGELOG.md](CHANGELOG.md)**

## [Unreleased]

## [2.0.20.0] - 2026-12-31

2.0.20 版本线的首个正式版 —— 把下面三个 Beta（2.0.20.1.Beta – 2.0.20.3.Beta）合并为一个稳定版本。

### 亮点

- **原生 GUI 窗口。** 双击打开中性不透明的界面：侧边栏导航、红绿灯判定卡、可展开的问题列表、浅色 / 深色主题、内置 MiSans 字体与全界面过渡动画；Windows / macOS / Linux 共用同一套 egui 代码。
- **远程扫描**：`skillguard scan github:owner/repo`；每条问题都带白话结论与解释；`skillguard trust` / `check` 指纹防变卦。
- **eframe / egui 0.38.1** —— macOS 在当前 stable Rust 下恢复可编译（objc2 阻塞已消失）。
- **安全修复** —— 封堵符号链接逃逸，修复 `split_lines_py` 在 emoji / 中文内容上的崩溃。

完整细节见下方各 Beta 条目。

## [2.0.20.3.Beta] - 2026-12-19（预发布）

### 变更

- **GUI 整体重写为中性不透明界面。** 原生窗口保留系统标题栏（最小化 / 最大化 / 关闭为系统原生按钮），在 Windows 11 上带圆角与系统投影；窗口不再透明，层次只靠表面阶梯与发丝线，桌面不透过窗口。界面只有一个石墨中性色阶、三个文字角色和一个强调蓝（只用于开关、焦点环和最差技能的评分条）；每个技能的红绿灯判定卡是全屏唯一的高饱和元素，问题清单的严重程度用压低的语义色。侧边栏含扫描报告 / 高风险 / 低风险 / 统计 / 历史，另有「参考」分区（规则库 / 设置）。报告页 = 判定卡（红绿灯 + 一句结论 + 评分，下方每个技能一行迷你三灯）+ 分段筛选 + 单一列表卡（行间细线），问题行可展开查看白话解释、代码片段、修复建议与规则编号；搜索框、排序菜单（按严重性 / 文件 / 规则）与导出 HTML 报告在顶栏。统计页 = 四张纯数字小卡 + 严重程度分布细条 + 技能评分细条；历史页每行带迷你三灯与一键重扫；规则库列出 16 条内置规则；设置页三行（外观主题 / 只检查安全问题 / 关于）。扫描页改为左文右「示例报告」预览的分栏，空状态左对齐。图标统一 18 px、1.5 线宽、跟随文字角色。内嵌字体为 MiSans（常规体 / 粗体，原样嵌入，约 16 MB），系统中日韩字体仅作生僻字兜底。界面重设计按 unslop 流程（CC BY 4.0，Damir Sokolovsky / @heydamir）进行。
- Windows 上启动 GUI 时不再有终端黑窗垫在窗口后面：启动即脱离控制台。
- **界面全面加入过渡动画。** 所有状态变化现在都用同一条缓动曲线（`cubic-bezier(0.22, 1, 0.36, 1)`）和三档时长来解释：窗口启动时整体淡入一次；每个页面的各块淡入并上移几个像素，逐块错开（最多六档）；新结果或切换筛选 / 排序后列表重新入场，「加载更多」新增的行排在已有行之后入场；问题行详情在行内展开，下方各行顺势下移；侧栏选中态是一枚在导航行之间滑动的胶囊；筛选与主题分段控件的选中胶囊滑动；排序菜单淡入并上移、箭头随开合翻转；按钮、行、菜单选项、开关与搜索框的悬停 / 按下 / 焦点状态淡入淡出，按下的控件略微收缩；浅色与深色主题交叉淡变；判定卡的信号灯与评分、侧栏计数、统计页数字会过渡到新值，统计条从零生长；提示条淡入淡出。没有任何循环或弹跳。`SKILLGUARD_GUI_SLOWMO=<倍数>` 可把所有时长拉长，便于逐帧检查过渡。
- **GUI 框架升级到 eframe / egui 0.38.1**（原 0.27.2），winit 随之到 0.30。渲染器仍用 `glow`（0.38 的默认渲染器已改成 `wgpu`，因此关闭默认特性并显式启用 `glow`），最低 Rust 版本为 1.95。界面不变：egui 自 0.27 之后新增的滚动区边缘淡出、惯性滑动与悬停淡入都已关闭，过渡仍是上面那一条曲线与三档时长；文字改由新的排版后端绘制，字形与发丝线略微更锐利。

### 修复

- **标题栏白底白字。** 透明窗口加模糊桌面时标题栏也被系统当成透明，标题文字与最小化 / 最大化 / 关闭按钮的颜色由系统主题决定，浅色背景下几乎看不见。现在窗口不透明，标题栏底色与文字颜色跟随界面主题（浅色 `#fafafa` / `#171717`，深色 `#141514` / `#ededed`），两种主题下标题与按钮都清晰。
- 滚动区域按页面高度而不是光标位置计算：输入框等控件移动光标后，扫描页会多出一条滚动条。
- 列表行的说明文字按实际画出的代码列宽度省略，不再与右侧的文件位置重叠。
- 没有扫描到任何技能时不再给出「可以安装」的判定，改为「没有找到技能」说明。
- **排序菜单被页面内容盖住。** 菜单挂在顶栏下方，却在滚动区域之前绘制，页面滚动后卡片会画在菜单上面，只露出上下两道边。现在菜单最后绘制，浮在页面之上。
- 排序按钮的文字与箭头作为一组居中（两侧留白相同），按钮宽度固定为最长标签的宽度（切换排序方式时顶栏不再左右跳动），菜单选项文字与按钮文字左对齐。
- 本地时间换算的 `days_from_civil` 只在 Windows 读取系统时钟时用到，在 Linux 与 macOS 上是死代码，`cargo clippy -- -D warnings`（CI 的 lint 任务跑在 Ubuntu 上）会因此失败。现在该函数只在 Windows 编译，Linux x86_64 与 ARM64 目标的 lint 均通过。
- **侧栏选中胶囊滑动时闪出第二枚白胶囊。** 所有半透明颜色都用 `Color32::from_rgba_unmultiplied` 构造，它在线性光空间预乘，而绘制器在伽马编码值上混合——于是浅色填充在半透明时比填充色和底色都亮。浅色主题下，导航行的悬停底色淡入淡出会变成纯白，看上去就像被点击的行上凭空多出一枚胶囊、指针刚离开的行上还留着一枚。`with_alpha` 现在在伽马空间预乘，`faded` 按预乘色整体缩放，所有淡入淡出都是普通混合。
- **进入扫描页时侧栏胶囊会飞回第一行。** 没有选中行时胶囊的位置目标退回第一行，于是它一边淡出一边滑回去，下次选中时又从第一行滑进来。现在它在隐藏期间停在原处，重新出现时直接落在被选中的行上。
- 悬停等开关状态的退场曲线改为入场曲线的镜像：原来把缓动斜坡反向读取，悬停底色会先滞留再突然消失。
- **macOS 构建在当前 stable Rust 下不再编译失败。** `eframe 0.27` 经 `winit`、`glutin`、`accesskit_macos` 间接引入的 `objc2 0.4.1` 与 `objc2 0.3.0-beta.3.patch-leaks.3` 被 rustc 1.100 拒绝（`Ivar` 的 `Iterator` 转发 impl 报 `E0277`）。这两个版本被 `eframe 0.27` 钉死、无法单独升级，所以改为升级框架本身：eframe / egui 0.38.1 带来 `objc2 0.5.3` 与 `0.6.5`，在 rustc 1.100 下可编译。`vendor/` 下的修补副本与 `[patch.crates-io]` 已删除。`aarch64-apple-darwin` 与 `x86_64-apple-darwin` 的 `cargo check`、`cargo clippy -- -D warnings` 均通过。

## [2.0.20.2.Beta] - 2026-12-16（预发布）

### 变更

- **双击现在打开原生 GUI 窗口**（Windows / macOS / Linux ——同一套 egui 代码，不经过终端）：拖入文件夹/文件或粘贴 `github:owner/repo`、"只查安全"开关（默认开启）、后台线程扫描，然后是红绿灯判定卡片（评分 + 等级）、白话问题解释、一键"打开 HTML 报告"和"信任此技能"。Windows 发布版为窗口子系统（无黑框控制台闪现）；CLI 命令通过 `AttachConsole` 保持终端行为。
- **暖纸杂志风重设计，支持浅色/深色主题。** 浅色模式为默认：纸白背景、发丝级边框、衬线显示标题（内置 Noto Serif SC 子集）、克制的深琥珀点缀、柔和卡片阴影；深色模式为暖黑对应版本，可在页眉切换。所有字体以 GB2312 一级子集嵌入（UI 用 Noto Sans SC + 标题用 Noto Serif SC，约 3.2 MB，SIL OFL 1.1），系统中日韩字体仅作生僻字兜底——每台机器排版一致，不再"字体抽奖"。

## [2.0.20.1.Beta] - 2026-12-15（预发布）

面向个人用户的 beta——该标签以 GitHub **pre-release** 发布，不影响 `latest` 下载链接。

### 修复

- **符号链接逃逸（安全）。** 扫描恶意仓库时可能跟随文件符号链接、读取仓库之外的本地文件——例如包内的 `docs.md -> ~/.ssh/id_rsa` 或符号链接的 `SKILL.md`——把内容泄漏进报告。包内文件收集、独立技能发现和 `SKILL.md` 读取现在一律拒绝跟随符号链接（目录原本就安全）。这对远程扫描（`scan github:owner/repo`）影响最大——被审计的代码树不是你自己的。
- **`split_lines_py` 在 emoji / 中日韩内容上不再崩溃。** 它把裸 `0x85` 字节当作 NEL 换行符匹配，但在 UTF-8 中 `0x85` 几乎总是多字节字符的延续字节（例如 ✅ U+2705 = `E2 9C 85`）——在那里切片会以 "byte index N is not a char boundary" 崩溃。U+0085 现在按真实两字节形式 `C2 85` 匹配，与 U+2028/9 一致。此前任何含 ✅ 的 README 或脚本都足以让扫描崩溃（`skillguard scan github:anthropics/skills` 就是真实受害者）。

### 新增

- **远程仓库扫描。** `skillguard scan github:owner/repo` 或 `scan --url https://...`（`report` 同理）：仓库浅克隆到临时目录、扫描后删除——不再需要"你自己先 clone 下来"。需要 `git`；本地扫描保持零依赖。报告显示 URL 而不是用完即弃的克隆路径。
- **红绿灯判定 + 白话解释。** 每份报告开头都有一句非工程师也能照做的结论：绿色"没发现可疑，可以安装"、黄色"有 N 个可疑点，看看第 X 条"、红色"发现密钥 / 注入，不要安装"。每条问题现在都带白话解释（JSON 新字段 `plain`）——例如"这个技能里硬编码了某人的 API 密钥"。文本、Markdown、JSON 和 HTML 报告横幅均有渲染。
- **`--focus security|quality|all`。** `scan` 仍报告一切（CI 行为不变），但 `report` 和双击流程默认 `security`——质量/一致性小问题（SGR/CON）不再淹没个人用户的信号。
- **`skillguard trust <path>` / `skillguard check`。** 安装技能后立即记录指纹（内容哈希 + 已有的安全问题）；`check` 只在技能被修改**且**修改引入了新的安全问题时警告——个人安装的轻量供应链绊线。存储位于 `~/.skillguard/trust.json`（可用 `SKILLGUARD_TRUST_STORE` 覆盖）。

## [2.0.10.0] - 2026-12-13

### 修复

- **扫描器不再审计自己。** 正在运行的 skillguard 可执行文件（以及字节完全相同的改名副本）在发现阶段被跳过——其二进制内嵌了全部规则模式，此前产生过荒谬的自检报告（"越狱标记"命中越狱检测器本身）。
- 二进制字符串扫描剔除正则/模式源码运行（`(?i)`、`\s`、`[^`…）和超长可打印文本（仅仅*提及*危险命令的文档），消除安全工具和规则引擎类技能的误报，同时保留 512 字符以内的真实命令串。
- 交互模式提示不再建议"扫描 skillguard 所在文件夹"（这会诱导扫描下载目录）；空扫描消息现在同时说明两种技能形态。
- 交互模式接受拖入的技能**文件**（`.exe`/脚本）以及文件夹——扫描器本来就支持单文件目标。
- Windows 图标在深色任务栏上不再出现白色光晕 / 破损白弧：生成图稿的边缘高光描边用泛洪填充擦除，透明边缘向图标的藏青色去镶边。

### 新增

- **独立技能类型。** SKILL.md 包之外的可执行文件（`.exe` `.dll` `.com` `.scr` `.jar`、原生 ELF / Mach-O、无扩展名的 Linux 运行器）和脚本（`.ps1` `.bat` `.cmd` `.sh` `.py` `.js` `.rb` `.lua` …）现在会被发现并作为技能审计——仅安全规则（结构规则仍是包专属）。二进制通过内置字符串提取扫描（ASCII + UTF-16LE，10 MB 上限）；文本脚本保留真实行号。包内二进制同样做字符串扫描。JSON 报告新增 `kind` 字段（`package` / `standalone`）。
- **双击体验。** 无参数启动 `skillguard.exe` 现在打开交互式扫描：拖入文件夹（或回车用当前目录），浏览器自动打开 HTML 报告——不需要任何终端知识，窗口也不会一闪而过。新的 `skillguard report <path>` 命令可编程地做同样的事（`--no-open`、`--compare`）。
- **应用图标与版本元数据**嵌入 Windows exe（资源管理器/任务栏显示真正的图标；包含 FileDescription / ProductName / 版本信息）。`build.rs` 无需注册表访问即可定位 Windows SDK 中的 `rc.exe`。
- **独立发布二进制。** GitHub Releases 现在提供下载即用的可执行文件（Windows x64 / Linux x64+ARM64 / macOS Intel+ARM64），Windows 为 CRT 静态链接、Linux 为 musl 静态，附 `.sha256` 校验和。`Release binaries` 工作流在每次发布时自动构建并挂载。README 安装路径现在是"下载即用——什么都不用装"；从源码构建仅是贡献者脚注。
- `--format html`：面向非开发者的自包含编辑风格 HTML 报告——评分卡（等级环 + 每技能徽章 + 严重度条）、带修复建议的问题列表，以及**趋势对比**章节（`--compare <previous-report.json>` 与早期 `--format json` 报告对比评分和问题数）。离线友好：内联 CSS、字体带本地回退、无 JavaScript。

## [2.0.3.0] - 2026-12-10

### 修复

- `.skillguard.toml` 中的 `fail_on = "none"` 曾被以自相矛盾的错误拒绝，尽管 `--fail-on none` 一直可用。配置现在接受它并关闭门禁。
- `--fail-on info`（以及配置中的 `fail_on = "info"`）现在被一致接受；此前 CLI 门禁拒绝 `info` 而配置解析器却允许。
- 自定义规则 id 现在严格校验（字母、数字、`_`、`-`）并在 `rules --format json` 中转义，封堵畸形 JSON 注入。
- 目录发现不再下降穿过符号链接目录（与 `os.walk(followlinks=False)` 一致），并以已访问目录防护打破 NTFS junction / 硬链接循环——消除循环树上的潜在无限递归。

## [2.0.2.0] - 2026-12-10

### 新增

- **外部规则插件。** 把 TOML 文件放进 `.skillguard/rules/` 即可添加项目专属检查（`id` / `title` / `description` / `remediation` / `severity` / `pattern`，可选 `suffixes`），无需重新编译。自定义规则与内置规则走同一条流水线（报告、评分、baseline 指纹）。与内置冲突的 id 在加载时拒绝。
- **`.skillguard.toml` 项目配置。** `fail_on`、`baseline`、`ignore_rules`、`exclude`（与 `--exclude` 合并）和 `[severity]` 覆盖（同样影响评分和门禁）。从扫描目标向上逐级发现；`--config` / `--no-config` 可覆盖。
- **存量问题的 baseline 文件。** `--update-baseline` 记录当前每条问题的指纹；`--baseline`（或配置中 `baseline =`）使 CI 门禁只对**不在** baseline 中的问题失败。指纹哈希 `rule_id + file + message + snippet`——刻意不含行号，问题上方的编辑不会让 baseline 失效。基线内问题仍会报告，标记 `[baselined]`。
- CLI：`--ignore-rule <id>`、`--config`、`--no-config`、`--baseline`、`--update-baseline`；`rules` 新增 `--path` 以列出自定义规则。
- JSON 报告：每条问题带 `"baselined"`，总计新增 `"new"` 与 `"baselined"` 计数。

## [2.0.0.0] - 2026-12-09

### 变更

- **用 Rust 重写。** 工具现在是单一静态二进制，**零运行时依赖**——不需要 Python、不需要 pip、不需要装任何东西。行为与 v1.0.1.0 参考实现逐行对齐（由 Python 测试套件移植的 53 个用例 + 逐 fixture 的 text / JSON / Markdown 报告 diff 验证）。
- 依赖仅在编译期（`regex`、`encoding_rs`）；发布构建启用 LTO 并剥离符号。
- CI 从 Python 矩阵迁移到 Rust 矩阵（ubuntu / windows / macos）。

### 修复

- 文本报告：`CRITICAL` 级问题曾与规则 id 粘连（`CRITICALSEC001`），因为严重度列填充宽度错误。该列现在为 9 字符（`CRITICAL SEC001`）。
- Windows 上的报告不再泄漏 `\\?\` 原样路径前缀。

### 移除

- Python 包（`skillguard/`）、`pyproject.toml` 和 Python 测试套件（由 `tests/port_parity.rs` 取代）。内置 frontmatter 解析器现在是唯一解析器；PyYAML 扩展不复存在。

## [1.0.1.0] - 2026-12-06

### 修复

- 内置（无 PyYAML）frontmatter 解析器会静默接受畸形的行内集合（如 `foo: [unclosed`），而 PyYAML 路径会报错。两条路径现在都抛出 `FrontmatterError`。此问题只在未安装 PyYAML 的 CI 上暴露。
- CI：将 Python 3.9 矩阵单元固定到 `ubuntu-22.04`。Python 3.9 到达 EOL 后，`ubuntu-latest`（Ubuntu 26.04）不再附带 Python 3.9 构建。

## [1.0.0.0] - 2026-12-06

### 新增

- `skillguard` 首个公开版本——Agent Skills（`SKILL.md` 技能包）的本地安全与质量审计器。
- **结构规则** `SGR001`–`SGR006`：缺失清单、frontmatter 合法性、必填字段、描述质量、名称/目录对齐、空洞正文。
- **安全规则** `SEC001`–`SEC007`：凭据泄漏（AWS / GitHub / Slack / OpenAI 风格 / Stripe / JWT / 私钥 / 数据库 URL / 通用赋值）、提交的 `.env` 文件、危险 shell 命令、未固定版本的远程安装、提示注入模式、隐藏与双向文本控制字符、拉丁+西里尔/希腊同形字欺骗。
- **一致性规则** `CON001`–`CON003`：`allowed-tools` 与实际用法、只读承诺与破坏性行为、多域范围越界。
- 确定性 0–100 评分、`A`–`F` 等级、按严重度扣分。
- CLI：`skillguard scan`（text / JSON / Markdown 报告、`--fail-on`、`--exclude`、`--output`）、`skillguard rules`、`skillguard version`。
- CI 友好的退出码（`0` 干净，`1` 有问题，`2` 用法错误）。
- 零运行时依赖；可选 `skillguard[yaml]` 扩展提供 PyYAML。
- 无 PyYAML 环境的内置兜底 frontmatter 解析器。
- 所有报告格式中的密钥脱敏。
- 占位符感知的凭据检测与测试路径降级，减少误报。
- 67 个单元测试覆盖解析器、各规则族、评分、渲染和 CLI。

[2.0.20.0]: https://github.com/shmilycore/skillguard/releases/tag/v2.0.20.0
[2.0.20.3.Beta]: https://github.com/shmilycore/skillguard/releases/tag/v2.0.20.3.Beta
[2.0.20.2.Beta]: https://github.com/shmilycore/skillguard/releases/tag/v2.0.20.2.Beta
[2.0.20.1.Beta]: https://github.com/shmilycore/skillguard/releases/tag/v2.0.20.1.Beta
[2.0.10.0]: https://github.com/shmilycore/skillguard/releases/tag/v2.0.10.0
[2.0.3.0]: https://github.com/shmilycore/skillguard/releases/tag/v2.0.3.0
[2.0.2.0]: https://github.com/shmilycore/skillguard/releases/tag/v2.0.2.0
[2.0.0.0]: https://github.com/shmilycore/skillguard/releases/tag/v2.0.0.0
[1.0.1.0]: https://github.com/shmilycore/skillguard/releases/tag/v1.0.1.0
[1.0.0.0]: https://github.com/shmilycore/skillguard/releases/tag/v1.0.0.0
